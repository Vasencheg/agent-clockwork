//! A small board with an architect, who plans, and a developer, who does not.

#![allow(dead_code)] // Not every test uses all of it.

use std::collections::BTreeSet;

use cwk_domain::actor::Actor;
use cwk_domain::board::Board;
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::proposal::ProposalMap;
use cwk_domain::resource::ResourceMap;
use cwk_domain::role::{Role, RoleMap};
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_operations::Situation;

pub fn task(id: &str, role: &str, stage: Stage) -> Task {
    let task =
        Task::new(TaskId::new(id).unwrap(), RoleName::new(role).unwrap(), "Open");
    Task { stage, ..task }
}

pub fn id(text: &str) -> TaskId {
    TaskId::new(text).unwrap()
}

/// Do something as `actor` on a board where the architect plans.
pub fn on<T>(tasks: Vec<Task>, actor: &Actor, act: impl Fn(&Situation) -> T) -> T {
    let role = |name, plans| Role {
        name: RoleName::new(name).unwrap(),
        flow: None,
        skills: BTreeSet::new(),
        documents: BTreeSet::new(),
        git_actions: BTreeSet::new(),
        plans,
        instructions: String::new(),
        prompt: None,
        description: String::new(),
    };
    let roles = [role("architect", true), role("dev", false)];
    let roles = roles.map(|role| (role.name.clone(), role));
    act(&Situation {
        actor,
        board: &Board::new(tasks),
        roles: &RoleMap::from(roles),
        proposals: &ProposalMap::new(),
        resources: &ResourceMap::new(),
    })
}

pub fn person() -> Actor {
    Actor::Person("ann".to_string())
}

pub fn agent(role: &str) -> Actor {
    Actor::Agent(RoleName::new(role).unwrap())
}
