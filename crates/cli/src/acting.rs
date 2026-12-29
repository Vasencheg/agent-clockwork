//! Carry out the commands that change the board, for a person and for an agent. Both
//! have the same acts, and only the printing of the outcome differs.

use cwk_application::actions::Actions;
use cwk_domain::change::Change;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{BranchName, ProposalId, ResourceId};
use cwk_domain::stage::Priority;
use cwk_domain::task::HaltKind;

use crate::arguments::{self, Arguments};

/// Return the acts of the person or agent that typed the line.
pub fn actions(arguments: &Arguments) -> Result<Actions> {
    Ok(Actions {
        root: arguments.board.clone(),
        actor: arguments.actor()?,
        typed_at: arguments::own_terminal(),
    })
}

/// Carry out a command that changes something, and return what it changed.
pub fn change_board(command: &str, arguments: &Arguments) -> Result<Change> {
    let actions = actions(arguments)?;
    let text = |name| arguments.text(name).unwrap_or_default();
    match command {
        "task new" => actions.create_task(
            arguments.draft()?,
            arguments.needed("title")?,
            text("brief"),
        ),
        "task edit" => actions.edit_task(&arguments.task_id()?, arguments.edit()?),
        "task priority" => {
            let priority = Priority::from_text(arguments.needed("to")?);
            let priority = priority.unwrap_or(Priority::Normal);
            actions.set_priority(&arguments.task_id()?, priority)
        }
        "task abandon" => {
            actions.abandon(&arguments.task_id()?, arguments.needed("reason")?)
        }
        "task send-back" => {
            actions.send_back(&arguments.task_id()?, arguments.needed("reason")?)
        }
        "task accept" => {
            let report = arguments.needed("report")?;
            actions.accept(&arguments.task_id()?, report, text("despite"))
        }
        "task ask" if arguments.has("merge") => {
            actions.ask_to_merge(&arguments.task_id()?, arguments.needed("text")?)
        }
        "task ask" => {
            let question = arguments.needed("text")?;
            actions.ask(&arguments.task_id()?, question, arguments.audience()?)
        }
        "task answer" => {
            actions.answer(&arguments.task_id()?, text("text"), arguments.agreed())
        }
        "task halt" => {
            let kind = arguments.text("kind").and_then(HaltKind::from_text);
            let kind = kind.unwrap_or(HaltKind::Escalation);
            actions.halt(&arguments.task_id()?, kind, arguments.needed("reason")?)
        }
        "task lift" => actions.lift(&arguments.task_id()?),
        "proposal new" => {
            let task = arguments.task_or_own("about")?;
            actions.file_proposal(arguments.needed("title")?, text("why"), task)
        }
        "proposal take" => {
            let id = ProposalId::new(arguments.needed("id")?)?;
            actions.take_proposal(&id, arguments.draft()?, text("brief"))
        }
        "proposal reject" => {
            let id = ProposalId::new(arguments.needed("id")?)?;
            actions.reject_proposal(&id, arguments.needed("reason")?)
        }
        "resource declare" => {
            let id = ResourceId::new(arguments.needed("id")?)?;
            let description = arguments.text("description");
            actions.declare_resource(&id, arguments.capacity(), description)
        }
        "task attach" => {
            let evidence = arguments.evidence()?;
            let name = arguments.needed("name")?;
            actions.attach_evidence(&arguments.task_id()?, name, &evidence)
        }
        "task branch" => {
            let branch = BranchName::new(arguments.needed("to")?)?;
            actions.name_branch(&arguments.task_id()?, &branch)
        }
        "task checkpoint" => {
            let message = arguments.needed("message")?;
            let files = arguments.all("files");
            actions.checkpoint(&arguments.task_id()?, message, &files)
        }
        "task hand-off" => {
            actions.hand_off(&arguments.task_id()?, &arguments.handover()?)
        }
        "resource undeclare" => {
            actions.undeclare_resource(&ResourceId::new(arguments.needed("id")?)?)
        }
        _ => fail(format!("no such command: {command}")),
    }
}
