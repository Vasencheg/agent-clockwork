//! `cwk motor`: start and stop the motor, and print what its rounds do.
//!
//! The rounds themselves are in the `application` crate. Here each becomes lines of
//! text, and a round that repeats the last one is not printed.

use std::path::Path;

use cwk_application::agent_programs;
use cwk_application::motor::{self, Motor};
use cwk_application::round::RoundReport;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::RoleName;
use cwk_presenters::{agent, calls, change, motor as motor_view, refusal, theme};

use crate::arguments::Arguments;
use crate::console::Console;
use crate::interrupt;
use crate::prompt_writer::PromptWriter;

/// Carry out one of the commands that run the motor. Return whether all went well.
pub fn run(console: &Console, command: &str, arguments: &Arguments) -> Result<bool> {
    let root = arguments.board.as_path();
    let (actor, writer) = (arguments.actor()?, PromptWriter { root });
    let motor = Motor { root, actor: &actor, writer: &writer };
    let slots = arguments.slots();
    match command {
        "motor once" => run_one_round(console, root, &motor, slots),
        "motor start" if arguments.has("foreground") => {
            print_role_warnings(console, &motor)?;
            run_in_foreground(console, &motor, slots)
        }
        "motor start" => {
            motor.start(slots)?;
            print_role_warnings(console, &motor)?;
            console.print_line(motor_view::as_status(motor::running(root).as_ref()));
            let log = motor::log(root);
            console.print_line(theme::note(&format!("log: {}", log.display())));
            Ok(true)
        }
        "motor stop" => {
            console.print_line(if motor.stop()? {
                theme::success("the motor stopped. Running agents continue.")
            } else {
                theme::warning("the motor stops after the current round.")
            });
            Ok(true)
        }
        _ => fail(format!("no such command: {command}")),
    }
}

/// Say what the roles that agents are started in name and was not found.
fn print_role_warnings(console: &Console, motor: &Motor) -> Result<()> {
    let warnings = motor.role_warnings()?;
    console.print_lines(warnings.iter().map(|text| theme::warning(text)).collect());
    Ok(())
}

/// Run one round and print what it did. Return whether something was started and
/// nothing failed.
fn run_one_round(
    console: &Console,
    root: &Path,
    motor: &Motor,
    slots: u64,
) -> Result<bool> {
    let report = motor.run_once(slots)?;
    print_role_warnings(console, motor)?;
    print_freed(console, &report);
    print_news(console, &report.news);
    let is_untold = |event: &Event| matches!(event, Event::AgentNotTold { .. });
    let is_told = !report.news.iter().any(is_untold);
    let failures = [&report.failures[..], &report.failed_steps].concat();
    for failure in &failures {
        console.refuse(failure);
    }
    if report.started.is_empty() {
        if report.news.is_empty() && failures.is_empty() {
            return fail(
                "nothing was started: nothing is ready, or no slot or resource is free. \
                 `cwk motor next` shows which.",
            );
        }
        return Ok(failures.is_empty() && is_told);
    }
    console.print_lines(motor_view::as_started(&report.started));
    let started =
        report.started.iter().filter_map(|(_, outcome)| outcome.as_ref().ok());
    let tasks = started.filter_map(|change| change.tasks.first());
    print_default_agents(console, root, tasks.map(|task| &task.role))?;
    let are_started = report.started.iter().all(|(_, outcome)| outcome.is_ok());
    Ok(are_started && failures.is_empty() && is_told)
}

/// Say which agent works for each of these roles that the settings do not name.
pub fn print_default_agents<'a>(
    console: &Console,
    root: &Path,
    roles: impl Iterator<Item = &'a RoleName>,
) -> Result<()> {
    let mut named: Vec<&RoleName> = Vec::new();
    for role in roles {
        if named.contains(&role) {
            continue;
        }
        named.push(role);
        let setup = agent_programs::setup_of(root, role)?;
        if !setup.is_from_settings {
            console.print_line(agent::as_default(role, &setup));
        }
    }
    Ok(())
}

/// Run the motor in this terminal until it is stopped, and print each round that did
/// something new.
fn run_in_foreground(console: &Console, motor: &Motor, slots: u64) -> Result<bool> {
    let is_interrupted = interrupt::stop_flag()?;
    let mut last = None;
    motor.run(slots, &is_interrupted, &mut |done| {
        if last.as_ref() != Some(&done) {
            print_round(console, &done);
            last = Some(done);
        }
    })?;
    console.print_line(theme::success("the motor stopped."));
    Ok(true)
}

fn print_round(console: &Console, done: &Result<RoundReport>) {
    let report = match done {
        Ok(report) if report.is_empty() => return,
        Ok(report) => report,
        Err(failure) => {
            console.print_line(theme::quiet(&motor::time_of_day()));
            console.refuse(failure);
            return;
        }
    };
    console.print_line(theme::quiet(&motor::time_of_day()));
    print_freed(console, report);
    console.print_lines(motor_view::as_started(&report.started));
    for call in &report.announced {
        let recipient = calls::describe_recipient(&call.recipient);
        let sentence = calls::as_sentence(call);
        console.print_line(theme::delivered(&format!("told {recipient}: {sentence}")));
    }
    print_news(console, &report.news);
    for event in &report.cleared {
        console.print_line(theme::note(&change::event_text(event)));
    }
    for failure in report.failures.iter().chain(&report.failed_steps) {
        console.refuse(failure);
    }
}

/// Print the tasks whose agent was gone when the round began.
fn print_freed(console: &Console, report: &RoundReport) {
    for (id, outcome) in &report.freed {
        match outcome {
            Err(failure) => {
                let because = format!("{id}  {}", refusal::for_person(failure));
                console.refuse(&Failure::new(because));
            }
            Ok(change) => {
                for task in change.tasks.iter().filter(|task| task.id == *id) {
                    let line = motor_view::as_lost_agent(task);
                    if task.stopped_by.is_some() {
                        console.print_aside(line);
                    } else {
                        console.print_line(line);
                    }
                }
            }
        }
    }
}

/// Print which agents were told what changed, and which could not be.
fn print_news(console: &Console, news: &[Event]) {
    for event in news {
        let (Event::AgentCarriedOn { task, .. } | Event::AgentNotTold { task, .. }) =
            event
        else {
            continue;
        };
        let line = format!("{task}  {}", change::event_text(event));
        console.print_line(theme::delivered(&line));
    }
}
