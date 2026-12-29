//! Ask a question about a task, and answer it. The task waits meanwhile.
//!
//! A question goes to a planning role or to the person. No agent answers one that was
//! asked of the person.

use cwk_domain::actor::Actor;
use cwk_domain::change::Change;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::question::{Audience, MergeRequest, Question};
use cwk_domain::task::Task;

use crate::{Situation, ready_for_pickup};

/// The longest first line of a question to the person: it is shown as a notification.
const MAX_HEADLINE_LENGTH: usize = 140;

/// How many questions the person gets about one task before a planner is asked instead.
const MAX_QUESTIONS_TO_PERSON: u64 = 2;

/// Put a question on a task. Without `to`, the author of the task is asked. `room` is
/// the role that has the planning room, and `merge` what the person is asked to agree
/// to.
pub fn ask(
    id: &TaskId,
    text: &str,
    audience: Option<Audience>,
    merge: Option<MergeRequest>,
    room: Option<&RoleName>,
    situation: &Situation,
) -> Result<Change> {
    let Situation { actor, board, .. } = situation;
    let task = board.find(id)?;
    if !task.is_done_by(actor) {
        return fail(format!(
            "{id} belongs to {role}. Only {role} or a person can ask on it.",
            role = task.role
        ));
    }
    if text.trim().is_empty() {
        return fail(format!(
            "the question on {id} is empty. Write what you need to know, with enough \
             context to answer it."
        ));
    }
    let planners = board.planners_above(task, room);
    let mut recipient = audience.unwrap_or_else(|| author_of(task));
    if reaches_person(&recipient, &planners)
        && task.questions_to_person >= MAX_QUESTIONS_TO_PERSON
        && matches!(actor, Actor::Agent(_))
        // Only the person can agree to a merge, however often it is asked.
        && merge.is_none()
    {
        recipient = planner_instead_of_person(task, &planners, situation)?;
    }
    let to_person = reaches_person(&recipient, &planners);
    let length = Question::headline(text).chars().count();
    if to_person && length > MAX_HEADLINE_LENGTH {
        return fail(format!(
            "the first line has {length} characters, and {MAX_HEADLINE_LENGTH} fit in \
             the notice for a person. Put the rest below it."
        ));
    }
    Ok(task.asked(text, recipient, merge, to_person)?.into())
}

/// Answer the question on a task. `agreed` is the decision on a merge, which needs no
/// text beside it.
pub fn answer(
    id: &TaskId,
    text: &str,
    agreed: Option<bool>,
    situation: &Situation,
) -> Result<Change> {
    let task = situation.board.find(id)?;
    if let Some(question) = &task.question {
        check_may_answer(situation.actor, &question.audience, id)?;
    }
    let text = match (text, agreed) {
        ("", Some(true)) => "Yes, merge it.",
        ("", Some(false)) => "No, do not merge it.",
        ("", None) => return fail(format!("the answer on {id} is empty.")),
        (text, _) => text,
    };
    ready_for_pickup(task.answered(text, situation.actor, agreed)?, situation.board)
}

/// Return who created the task, or the person where its own role did.
fn author_of(task: &Task) -> Audience {
    match &task.created_by {
        Some(Actor::Agent(role)) if *role != task.role => Audience::Role(role.clone()),
        _ => Audience::Person,
    }
}

/// Return whether the person gets the question: it is for them, or no planner has the
/// role that is asked.
fn reaches_person(recipient: &Audience, planners: &[RoleName]) -> bool {
    match recipient {
        Audience::Person => true,
        Audience::Role(role) => !planners.contains(role),
    }
}

/// Return the planner to ask after the person was asked often enough. One that plans
/// itself has no one else to ask.
fn planner_instead_of_person(
    task: &Task,
    planners: &[RoleName],
    situation: &Situation,
) -> Result<Audience> {
    let Situation { actor, roles, .. } = situation;
    let may_plan = |name: &&RoleName| roles.get(name).is_some_and(|role| role.plans);
    if actor.check_may_plan(roles).is_err()
        && let Some(planner) = planners.iter().find(may_plan)
    {
        return Ok(Audience::Role(planner.clone()));
    }
    fail(format!(
        "the person was already asked about {} {} times. Decide on their answers, and \
         put what is still unknown in your report.",
        task.id, task.questions_to_person
    ))
}

fn check_may_answer(actor: &Actor, audience: &Audience, id: &TaskId) -> Result<()> {
    match (actor, audience) {
        (Actor::Person(_), _) => Ok(()),
        (Actor::Agent(_), Audience::Person) => fail(format!(
            "The question on {id} was asked of the person. Only they can answer it."
        )),
        (Actor::Agent(own), Audience::Role(role)) if own != role => fail(format!(
            "The question on {id} was asked of {role}, and you are {own}."
        )),
        (Actor::Agent(_), Audience::Role(_)) => Ok(()),
    }
}
