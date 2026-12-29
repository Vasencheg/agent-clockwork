//! Run the motor: one for each board, one round after another.
//!
//! When rounds run is decided here. What a round does is in `round.rs`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use cwk_adapters::motor::{self, MotorLock};
use cwk_adapters::role_setups::RoleSetups;
use cwk_adapters::settings::{self, Settings};
use cwk_adapters::{delivery_log, launcher, roles, room_file, store};
use cwk_domain::actor::Actor;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::motor::MotorStatus;
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::told_calls::PreviousCalls;

pub use cwk_adapters::motor::{log, running, time_of_day};

use crate::bookkeeping;
use crate::library::Library;
use crate::live_state::LiveState;
use crate::notifier::{self, Deliveries, MessageWriter, Notifier};
use crate::round::{Round, RoundReport};

/// The motor of one board, for the person or agent that starts or stops it.
pub struct Motor<'a> {
    pub root: &'a Path,
    pub actor: &'a Actor,
    pub writer: &'a dyn MessageWriter,
}

impl Motor<'_> {
    /// Run one round, unless a motor is running.
    pub fn run_once(&self, slots: u64) -> Result<RoundReport> {
        self.check_may_run()?;
        self.check_roles()?;
        match MotorLock::take(self.root, &MotorStatus::SingleRound)? {
            None => Err(already_running()),
            Some(_lock) => self.round().run(slots),
        }
    }

    /// Run one round after another until the motor is stopped or interrupted. `report`
    /// gets what each round did, or why it could not run.
    pub fn run(
        &self,
        slots: u64,
        is_interrupted: &AtomicBool,
        report: &mut dyn FnMut(Result<RoundReport>),
    ) -> Result<()> {
        let begun = self.begin(slots);
        let (lock, mut interval) = begun.inspect_err(|failure| {
            motor::record_failed_start(self.root, failure);
        })?;
        let mut previous = PreviousCalls::default();
        let (mut failures_in_row, mut is_person_told) = (0, false);
        loop {
            let mut failure = match self.run_round(slots, &mut previous) {
                Ok(done) => {
                    let failed_step = done.failed_steps.first().cloned();
                    report(Ok(done));
                    failed_step
                }
                Err(failure) => {
                    report(Err(failure.clone()));
                    Some(failure)
                }
            };
            match settings::interval(self.root) {
                Ok(seconds) => interval = seconds,
                Err(fault) if failure.is_none() => {
                    report(Err(fault.clone()));
                    failure = Some(fault);
                }
                // The round did not succeed for that reason either.
                Err(_) => {}
            }
            if let Some(failure) = failure {
                failures_in_row += 1;
                // One failure may pass by itself.
                if failures_in_row > 1 && !is_person_told {
                    let result =
                        notifier::report_failure(self.root, self.writer, &failure);
                    is_person_told = result.is_ok();
                    if let Err(failure) = result {
                        report(Err(failure));
                    }
                }
            } else {
                (failures_in_row, is_person_told) = (0, false);
            }
            if !lock.wait(Duration::from_secs(interval), is_interrupted) {
                break;
            }
        }
        if lock.is_intact() {
            let because = "stopped on request".to_string();
            bookkeeping::write_down(
                self.root,
                &[Event::MotorStopped { because }],
                None,
            )?;
        }
        Ok(())
    }

    /// Take the lock of the board, and return it with the seconds between two rounds.
    fn begin(&self, slots: u64) -> Result<(MotorLock, u64)> {
        // Before the host is asked, which can take long: the terminal may close
        // meanwhile.
        motor::leave_terminal();
        self.check_may_run()?;
        let interval = self.check_settings()?;
        self.check_roles()?;
        self.check_host()?;
        let since = motor::local_time();
        let status = MotorStatus::Running { since, slots, interval };
        let Some(lock) = MotorLock::take(self.root, &status)? else {
            return Err(already_running());
        };
        bookkeeping::write_down(
            self.root,
            &[Event::MotorStarted { slots, interval }],
            None,
        )?;
        Ok((lock, interval))
    }

    /// Start a motor in the background. It runs when this returns.
    pub fn start(&self, slots: u64) -> Result<()> {
        self.check_may_run()?;
        if running(self.root).is_some() {
            return Err(already_running());
        }
        // A fault in the settings is said here and not only in the log.
        self.check_settings()?;
        self.check_roles()?;
        self.check_host()?;
        let root = self.root.canonicalize().unwrap_or(self.root.to_path_buf());
        let mut words = vec!["--board".to_string(), root.display().to_string()];
        if let Actor::Agent(role) = self.actor {
            words.extend(["--as".to_string(), role.to_string()]);
        }
        let command = ["motor", "start", "--foreground", "--slots"];
        words.extend(command.map(ToString::to_string));
        words.push(slots.to_string());
        motor::start_in_background(&root, &words)
    }

    /// Ask the motor to stop. Return whether it did, or is still in its round. The
    /// agents go on.
    pub fn stop(&self) -> Result<bool> {
        self.check_may_run()?;
        if running(self.root).is_none() {
            return fail("no motor is running on this board.");
        }
        motor::stop(self.root)
    }

    /// Run a round, and tell those who have to act.
    fn run_round(
        &self,
        slots: u64,
        previous: &mut PreviousCalls,
    ) -> Result<RoundReport> {
        // The role that started the motor may have lost its right meanwhile.
        self.check_may_run()?;
        let mut report = self.round().run(slots)?;
        let calls = self.tell_calls(&report, previous);
        let deliveries = report.result_of(calls);
        report.announced = deliveries.announced;
        report.failures.extend(deliveries.failures);
        report.failed_steps.extend(deliveries.failed_steps);
        Ok(report)
    }

    /// Tell those who have to act after what a round did.
    fn tell_calls(
        &self,
        report: &RoundReport,
        previous: &mut PreviousCalls,
    ) -> Result<Deliveries> {
        let mut failed_starts = report.failed_starts();
        if !report.has_tried_starts {
            // What could not be started before still cannot, as far as is known.
            for (task, failure) in delivery_log::failed_starts(self.root) {
                failed_starts.entry(task).or_insert(failure);
            }
        }
        delivery_log::save_failed_starts(self.root, &failed_starts)?;
        let settings = Settings::read(self.root)?;
        let board = store::board(self.root)?;
        let proposals = store::proposals(self.root)?;
        let notifier = Notifier {
            root: self.root,
            host: settings.host,
            writer: self.writer,
            live: &LiveState::read(self.root, &board, &settings, &proposals)?,
            board: &board,
            proposals: &proposals,
        };
        notifier.deliver(notifier.due(previous))
    }

    fn round(&self) -> Round<'_> {
        Round { root: self.root, actor: self.actor, writer: self.writer }
    }

    fn check_may_run(&self) -> Result<()> {
        self.actor.check_may_plan(&roles::read(self.root)?)
    }

    /// Refuse a motor whose settings are wrong, those of the agents too. Return the
    /// seconds between two rounds.
    fn check_settings(&self) -> Result<u64> {
        settings::notice_command(self.root)?;
        settings::read_checked(self.root)?.base()?;
        RoleSetups::read(self.root)?;
        settings::interval(self.root)
    }

    /// Refuse a motor that would start agents in a role that cannot work, or is not there
    /// any more. All of these roles are named at once.
    fn check_roles(&self) -> Result<()> {
        let needed = self.needed_roles()?;
        let faults = Library { root: self.root }.faults_of(needed.keys());
        if faults.is_empty() {
            return Ok(());
        }
        let sentences: Vec<String> = faults
            .iter()
            .map(|(name, fault)| format!("{fault} It is needed for {}.", needed[name]))
            .collect();
        fail(format!("the motor was not started: {}", sentences.join(" ")))
    }

    /// Return what the roles that agents are started in name and was not found. It may
    /// exist all the same.
    pub fn role_warnings(&self) -> Result<Vec<String>> {
        let needed = self.needed_roles()?;
        let mut roles = roles::read(self.root)?;
        roles.retain(|name, _| needed.contains_key(name));
        let checks = Library { root: self.root }.check_roles(roles.values())?;
        Ok(checks.into_iter().flat_map(|check| check.warnings).collect())
    }

    /// Return the roles that agents are started in, each with what it is needed for: the
    /// tasks that are not accepted yet, and the room.
    fn needed_roles(&self) -> Result<BTreeMap<RoleName, String>> {
        // A task that cannot be read is said on the board, and does not stop the motor.
        let (board, _) = store::readable_board(self.root)?;
        let mut needed = BTreeMap::new();
        for (role, tasks) in board.roles_in_use() {
            let tasks: Vec<String> = tasks.iter().map(TaskId::to_string).collect();
            needed.insert(role, tasks.join(", "));
        }
        if let Some(room) = room_file::read(self.root)? {
            let work = needed.entry(room.role).or_insert_with(String::new);
            let separator = if work.is_empty() { "" } else { ", " };
            work.push_str(&format!("{separator}the room"));
        }
        Ok(needed)
    }

    /// Refuse a motor whose agents could not work. A host with a server of its own
    /// starts it for this question.
    fn check_host(&self) -> Result<()> {
        let host = Settings::read(self.root)?.host;
        launcher::check_host(host)?;
        launcher::check_engine(host)
    }
}

fn already_running() -> Failure {
    Failure::new("a motor is already running on this board.").with(Remedy::ShowMotor)
}
