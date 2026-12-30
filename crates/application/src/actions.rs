//! What an agent or a person can change on a board.
//!
//! The act itself is decided in the `operations` crate. Here the board is read for it,
//! and what was decided is saved and written down in the journal. What follows from it
//! is in `aftermath`.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use cwk_adapters::machine_settings;
use cwk_adapters::settings::{self, Settings};
use cwk_adapters::store::Store;
use cwk_adapters::{evidence, random, role_offers, roles, room_file, store, worktrees};
use cwk_domain::actor::Actor;
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::change::Change;
use cwk_domain::contract::{Contract, ContractRef};
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::handoff::Handover;
use cwk_domain::names::{
    BranchName, ProposalId, ResourceId, RoleName, TaskId, TaskPrefix,
};
use cwk_domain::proposal::{Proposal, Resolution};
use cwk_domain::question::{Audience, MergeRequest};
use cwk_domain::role::RoleMap;
use cwk_domain::role_offer::RoleInstallation;
use cwk_domain::stage::{Priority, TaskKind};
use cwk_domain::task::{HaltKind, Step, Task};
use cwk_domain::task_change::TaskEdit;
use cwk_operations::{
    Situation, delivery, planning, proposal, question, resource, review, role, running,
    stop,
};

use crate::aftermath::{Aftermath, follow_up_failed};
use crate::bookkeeping;
use crate::library::Library;
use crate::session_hook::InstructionWriter;
use crate::task_starter::TaskStarter;
use crate::{ATTEMPTS, branch_work, handover_files, merge_request, resources};

/// A new task as a planner describes it, before it has an ID.
pub struct TaskDraft {
    pub role: RoleName,
    pub kind: TaskKind,
    pub priority: Priority,
    pub branch: Option<BranchName>,
    pub parent: Option<TaskId>,
    pub provides: Vec<Contract>,
    pub requires: Vec<ContractRef>,
    pub resources: Vec<ResourceId>,
}

/// What gives a new task its name: the prefix of the project, and four
/// random characters.
struct NewId {
    prefix: TaskPrefix,
    ending: String,
}

impl TaskDraft {
    /// Return the task with an ID and the time of now.
    fn into_task(self, title: &str, brief: &str, id: &NewId) -> Task {
        let since_1970 = SystemTime::now().duration_since(UNIX_EPOCH);
        let added =
            since_1970.ok().and_then(|time| i64::try_from(time.as_millis()).ok());
        Task {
            kind: self.kind,
            priority: self.priority,
            branch: self.branch,
            parent: self.parent,
            provides: self.provides,
            requires: self.requires,
            resources: self.resources,
            brief: brief.to_string(),
            added,
            ..Task::new(id.prefix.with_ending(&id.ending), self.role, title)
        }
    }
}

/// The acts of one agent or person on one board.
pub struct Actions {
    pub root: PathBuf,
    pub actor: Actor,
    /// The terminal that an agent types in, or `None` for a person.
    pub typed_at: Option<String>,
}

impl Actions {
    /// Put a new task on the board.
    pub fn create_task(
        &self,
        draft: TaskDraft,
        title: &str,
        brief: &str,
    ) -> Result<Change> {
        let settings = self.settings_for(&draft)?;
        let id = new_id(&settings)?;
        self.perform(|situation| {
            let check = self.check_role(&draft.role, situation.roles);
            let task = draft.into_task(title, brief, &id);
            planning::new(task, settings.base()?, check, situation)
        })
    }

    /// Change what a task asks for, or what it needs, before an agent begins it.
    pub fn edit_task(&self, id: &TaskId, edit: TaskEdit) -> Result<Change> {
        // No agent is started meanwhile: it would be told what is not wanted any more.
        let _lock = worktrees::project_of(&self.root)?.lock()?;
        self.perform(|situation| planning::edit(id, edit, situation))
    }

    /// Set how soon a task is wanted.
    pub fn set_priority(&self, id: &TaskId, priority: Priority) -> Result<Change> {
        self.perform(|situation| planning::prioritise(id, priority, situation))
    }

    /// Give a task up.
    pub fn abandon(&self, id: &TaskId, reason: &str) -> Result<Change> {
        self.perform(|situation| planning::abandon(id, reason, situation))
    }

    /// Name the branch of a task, on the board and in git.
    pub fn name_branch(&self, id: &TaskId, branch: &BranchName) -> Result<Change> {
        let settings = settings::read_checked(&self.root)?;
        let project = worktrees::project_of(&self.root)?;
        // Nothing switches a folder meanwhile.
        let _lock = project.lock()?;
        branch_work::check_name(branch, &settings)?;
        let name = |situation: &Situation| planning::name_branch(id, branch, situation);
        let (store, _) = self.decide(|_, situation| name(situation))?;
        let (board, task) = (&store.board, store.board.find(id)?);
        branch_work::apply_name(&project, task, branch, board, &settings)?;
        // Git has the new name by now, so the board has to get it too.
        self.perform_repeatedly(name)
    }

    /// Return the command that opens the terminal of the agent on a task. None is
    /// started for it.
    pub fn terminal_of(&self, id: &TaskId) -> Result<Vec<String>> {
        if let Actor::Agent(_) = self.actor {
            return fail(
                "only a person may open an agent's terminal. Ask your planner or the \
                 person on your task.",
            );
        }
        let agent = store::board(&self.root)?.find(id)?.id.to_string();
        let host = Settings::read(&self.root)?.host;
        match host.status_of(&agent, &self.root) {
            AgentStatus::NotStarted | AgentStatus::Exited { .. } => {
                let because = format!(
                    "no agent is running on {id}, so there is no terminal to open."
                );
                return Err(Failure::new(because).with(Remedy::ShowTask(id.clone())));
            }
            AgentStatus::Unreachable { because } => return fail(because),
            _ => {}
        }
        host.attach_command(&agent).ok_or_else(|| {
            Failure::new(format!(
                "agents have no terminal here: they run in {}. The host is chosen in \
                 settings.",
                host.as_text()
            ))
        })
    }

    /// Start an agent on a task.
    pub fn start(&self, id: &TaskId, writer: &dyn InstructionWriter) -> Result<Change> {
        TaskStarter { root: &self.root, actor: &self.actor }.start(id, writer)
    }

    /// Commit what was done so far, and record the commit on the task.
    pub fn checkpoint(
        &self,
        id: &TaskId,
        message: &str,
        files: &[&str],
    ) -> Result<Change> {
        let settings = settings::read_checked(&self.root)?;
        settings.base()?;
        let record = |commit: &str, situation: &Situation| {
            let step =
                Step { message: message.to_string(), commit: commit.to_string() };
            running::record_step(id, step, self.role_in_room()?.as_ref(), situation)
        };
        // A role that may not record it does not commit either.
        self.decide(|_, situation| record("not made yet", situation))?;
        let commit = branch_work::commit(&self.root, &settings, id, message, files)
            .map_err(|failure| {
                Failure::new(format!("nothing was committed: {failure}"))
            })?;
        // The commit is there, so the command cannot simply be typed again.
        self.perform_repeatedly(|situation| record(&commit, situation)).map_err(
            |failure| {
                Failure::new(format!(
                    "commit {commit} was made and not recorded on {id}. Name it in your \
                     report. {failure}"
                ))
            },
        )
    }

    /// Hand a finished task over with what it promised.
    pub fn hand_off(&self, id: &TaskId, handover: &Handover) -> Result<Change> {
        let settings = Settings::read(&self.root)?;
        let files =
            handover_files::read(&self.root, &settings, id, &handover.deliveries)?;
        self.perform(|situation| {
            let room = self.role_in_room()?;
            delivery::hand_off(id, handover, &files, room.as_ref(), situation)
        })
    }

    /// Send finished work back.
    pub fn send_back(&self, id: &TaskId, reason: &str) -> Result<Change> {
        self.perform(|situation| review::send_back(id, reason, situation))
    }

    /// Accept finished work and all beneath it, `despite` a check that failed.
    pub fn accept(&self, id: &TaskId, report: &str, despite: &str) -> Result<Change> {
        self.perform(|situation| review::accept(id, report, despite, situation))
    }

    /// Ask a question on a task. Without `to`, its author is asked.
    pub fn ask(
        &self,
        id: &TaskId,
        text: &str,
        audience: Option<Audience>,
    ) -> Result<Change> {
        self.ask_about(id, text, audience, None)
    }

    /// Ask the person to agree to the merge of the task's branch as it is now.
    pub fn ask_to_merge(&self, id: &TaskId, text: &str) -> Result<Change> {
        let check = merge_request::check(&self.root, id)?;
        let mut text = text.to_string();
        // An empty question stays empty, so that it is refused.
        if !text.trim().is_empty() {
            for (heading, items) in [
                ("Not finished on this branch", &check.unfinished),
                ("Not in git, so not merged", &check.new_files),
            ] {
                if !items.is_empty() {
                    text.push_str(&format!("\n\n{heading}: {}", items.join(", ")));
                }
            }
        }
        self.ask_about(id, &text, Some(Audience::Person), Some(check.request))
    }

    fn ask_about(
        &self,
        id: &TaskId,
        text: &str,
        audience: Option<Audience>,
        merge: Option<MergeRequest>,
    ) -> Result<Change> {
        self.perform(|situation| {
            let room = self.role_in_room()?;
            question::ask(id, text, audience, merge, room.as_ref(), situation)
        })
    }

    /// Answer the question on a task. `agreed` is the decision on a merge.
    pub fn answer(
        &self,
        id: &TaskId,
        text: &str,
        agreed: Option<bool>,
    ) -> Result<Change> {
        self.perform(|situation| question::answer(id, text, agreed, situation))
    }

    /// Stop a task.
    pub fn halt(&self, id: &TaskId, kind: HaltKind, reason: &str) -> Result<Change> {
        self.perform(|situation| stop::halt(id, kind, reason, situation))
    }

    /// Let a stopped task go on.
    pub fn lift(&self, id: &TaskId) -> Result<Change> {
        self.perform(|situation| stop::lift(id, situation))
    }

    /// File a proposal that came up on a task, or on none.
    pub fn file_proposal(
        &self,
        title: &str,
        why: &str,
        task: Option<TaskId>,
    ) -> Result<Change> {
        let author = match &self.actor {
            Actor::Agent(role) => role.clone(),
            Actor::Person(name) => RoleName::new(name)?,
        };
        let filed = Proposal {
            id: ProposalId::new(&format!("prop-{}", random::ending()?))?,
            title: title.to_string(),
            author,
            why: why.to_string(),
            task,
            resolution: Resolution::Open,
        };
        self.perform(|situation| proposal::new(filed, situation))
    }

    /// Make a task of a proposal. `brief` is added after its reason.
    pub fn take_proposal(
        &self,
        id: &ProposalId,
        draft: TaskDraft,
        brief: &str,
    ) -> Result<Change> {
        let settings = self.settings_for(&draft)?;
        let new_id = new_id(&settings)?;
        self.perform(|situation| {
            let check = self.check_role(&draft.role, situation.roles);
            let plan = |filed: &Proposal| {
                draft.into_task(&filed.title, &filed.as_brief(brief), &new_id)
            };
            proposal::take(id, settings.base()?, check, plan, situation)
        })
    }

    /// Turn a proposal down.
    pub fn reject_proposal(&self, id: &ProposalId, reason: &str) -> Result<Change> {
        self.perform(|situation| proposal::reject(id, reason, situation))
    }

    /// Declare a resource of this board. What is `None` stays as it was.
    pub fn declare_resource(
        &self,
        id: &ResourceId,
        capacity: Option<i64>,
        description: Option<&str>,
    ) -> Result<Change> {
        self.perform(|situation| {
            resource::declare(id, capacity, description, situation)
        })
    }

    /// Take roles from a folder or a repository onto the board. `inside` names a folder in
    /// it, and `name` one role.
    pub fn install_roles(
        &self,
        source: &str,
        inside: Option<&str>,
        name: Option<&RoleName>,
        may_replace: bool,
    ) -> Result<RoleInstallation> {
        // Before a repository is fetched. What is taken is decided below.
        role::check_may_install(&self.actor)?;
        let offers = role::choose(role_offers::read(source, inside)?, name)?;
        let library = Library { root: &self.root };
        let checks = library.check_roles(offers.iter().map(|offer| &offer.role))?;
        let lock = store::lock_alone(&self.root)?;
        let roles = library.roles()?;
        let mut installation =
            role::install(offers, checks, &roles, may_replace, &self.actor)?;
        roles::save(&self.root, &installation.taken)?;
        drop(lock);
        let installed = installation
            .taken
            .iter()
            .map(|offer| Event::RoleInstalled { role: offer.role.name.clone() });
        let events: Vec<Event> = installed.collect();
        // They are installed by now, so a fault here is no refusal.
        let written =
            bookkeeping::write_down(&self.root, &events, self.typed_at.as_deref());
        let warning = |failure| format!("that was not written down: {failure}");
        installation.warnings.extend(written.err().map(warning));
        Ok(installation)
    }

    /// Take back the declaration of a resource of this board.
    pub fn undeclare_resource(&self, id: &ResourceId) -> Result<Change> {
        let shared = machine_settings::machine_resources()?;
        self.perform_on(|store, situation| {
            resource::undeclare(id, &store.resources, &shared, situation)
        })
    }

    /// Keep a text as a file with a task, under that name or one like it.
    pub fn attach_evidence(
        &self,
        id: &TaskId,
        name: &str,
        content: &[u8],
    ) -> Result<Change> {
        // The file goes first, so that the journal never names one that is not there.
        self.perform(|situation| {
            let task = running::task_for_evidence(id, situation)?;
            let name = evidence::save(&self.root, id, &task.role, name, content)?;
            let role = task.role.clone();
            let event = Event::EvidenceKept { task: id.clone(), role, name };
            Ok(Change { events: vec![event], ..Change::default() })
        })
    }

    /// Read the board, decide, and save.
    pub(crate) fn perform(
        &self,
        decide: impl FnOnce(&Situation) -> Result<Change>,
    ) -> Result<Change> {
        self.perform_on(|_, situation| decide(situation))
    }

    /// Change the board, and decide again if it was changed meanwhile. For what is
    /// done in git already.
    fn perform_repeatedly(
        &self,
        decide: impl Fn(&Situation) -> Result<Change>,
    ) -> Result<Change> {
        for _ in 0..ATTEMPTS {
            match self.perform(&decide) {
                Err(failure) if failure.is_from_changed_board() => {}
                result => return result,
            }
        }
        fail("the board kept changing.")
    }

    /// Read the board, decide, save, write down what happened, and do what follows.
    /// Once it is saved it is done: what fails then is an event of the change.
    fn perform_on(
        &self,
        act: impl FnOnce(&Store, &Situation) -> Result<Change>,
    ) -> Result<Change> {
        let settings = settings::read_checked(&self.root)?;
        let (store, mut change) = self.decide(act)?;
        store.save(&change)?;
        let written = bookkeeping::write_down_change(
            &self.root,
            &change,
            self.typed_at.as_deref(),
        );
        change.events.extend(written.err().map(follow_up_failed));
        let aftermath = Aftermath {
            root: &self.root,
            settings: &settings,
            caller: self.typed_at.as_deref(),
        };
        change.events.extend(aftermath.carry_out(&store.board, &change.tasks));
        Ok(change)
    }

    /// Read the board and decide. Nothing is saved.
    fn decide(
        &self,
        act: impl FnOnce(&Store, &Situation) -> Result<Change>,
    ) -> Result<(Store, Change)> {
        let store = Store::read(&self.root)?;
        let resources = resources::with_shared(store.resources.clone())?;
        let roles = roles::read(&self.root)?;
        let situation = Situation {
            actor: &self.actor,
            board: &store.board,
            roles: &roles,
            proposals: &store.proposals,
            resources: &resources,
        };
        let change = act(&store, &situation)?;
        Ok((store, change))
    }

    /// Return the role that has the planning room, if there is a room.
    fn role_in_room(&self) -> Result<Option<RoleName>> {
        Ok(room_file::read(&self.root)?.map(|room| room.role))
    }

    /// Return the settings, or refuse a branch that work cannot have.
    fn settings_for(&self, draft: &TaskDraft) -> Result<Settings> {
        let settings = Settings::read(&self.root)?;
        if let Some(branch) = &draft.branch {
            branch_work::check_name(branch, &settings)?;
        }
        Ok(settings)
    }

    /// Refuse a role whose file names what does not exist. Whether there is such a role
    /// is not asked here.
    fn check_role(&self, name: &RoleName, roles: &RoleMap) -> Result<()> {
        let library = Library { root: &self.root };
        roles.get(name).map_or(Ok(()), |role| library.check_role(role).map(drop))
    }
}

fn new_id(settings: &Settings) -> Result<NewId> {
    Ok(NewId { prefix: settings.prefix()?.clone(), ending: random::ending()? })
}
