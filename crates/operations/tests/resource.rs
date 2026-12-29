//! When a resource can be declared anew or taken back, and when the person can have it.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use cwk_domain::actor::Actor;
use cwk_domain::board::Board;
use cwk_domain::failure::Remedy;
use cwk_domain::names::{ResourceId, RoleName, TaskId};
use cwk_domain::proposal::ProposalMap;
use cwk_domain::resource::{ExternalUsage, Holder, Resource, ResourceMap};
use cwk_domain::role::RoleMap;
use cwk_domain::task::Task;
use cwk_operations::{Situation, resource};

fn bench() -> ResourceId {
    ResourceId::new("bench").unwrap()
}

fn declared(is_of_machine: bool) -> ResourceMap {
    let description = "A stand".to_string();
    let resource = Resource { id: bench(), capacity: 2, description, is_of_machine };
    ResourceMap::from([(bench(), resource)])
}

/// Return a board with one task that takes the bench.
fn board() -> Board {
    let id = TaskId::new("peb-1").unwrap();
    let task = Task::new(id, RoleName::new("dev").unwrap(), "Open");
    Board::new(vec![Task { resources: vec![bench()], ..task }])
}

/// Do something as a person on a board.
fn on<T>(board: &Board, resources: &ResourceMap, act: impl Fn(&Situation) -> T) -> T {
    act(&Situation {
        actor: &Actor::Person("ann".to_string()),
        board,
        roles: &RoleMap::new(),
        proposals: &ProposalMap::new(),
        resources,
    })
}

#[test]
fn what_is_not_given_stays_as_it_was() {
    let own = declared(false);
    let act =
        |situation: &Situation| resource::declare(&bench(), Some(3), None, situation);
    let change = on(&board(), &own, act).unwrap();
    let after = &change.resources[0];
    assert_eq!((after.capacity, after.description.as_str()), (3, "A stand"));
}

#[test]
fn a_resource_of_the_machine_is_not_changed_from_a_board() {
    let shared = declared(true);
    let act =
        |situation: &Situation| resource::declare(&bench(), Some(3), None, situation);
    let refusal = on(&board(), &shared, act).unwrap_err();
    assert!(refusal.because.starts_with("bench is shared by all projects"));
}

#[test]
fn a_resource_that_a_task_names_stays_declared() {
    let own = declared(false);
    let none = ResourceMap::new();
    let act =
        |situation: &Situation| resource::undeclare(&bench(), &own, &none, situation);
    let refusal = on(&board(), &own, act).unwrap_err();
    assert!(refusal.because.starts_with("bench is named by peb-1"));
    assert!(on(&Board::new(vec![]), &own, act).is_ok());
}

#[test]
fn an_undeclared_resource_leads_to_the_list() {
    let none = ResourceMap::new();
    let act =
        |situation: &Situation| resource::undeclare(&bench(), &none, &none, situation);
    let refusal = on(&board(), &none, act).unwrap_err();
    assert!(matches!(refusal.remedy, Some(Remedy::ListResources)));
}

/// Return that others hold the bench.
fn held_by(holders: Vec<Holder>) -> ExternalUsage {
    ExternalUsage { holders: [(bench(), holders)].into(), ..ExternalUsage::default() }
}

fn elsewhere(is_lost: bool) -> Holder {
    let project = Some("lamp".to_string());
    Holder::Task { task: TaskId::new("ab-1").unwrap(), project, is_lost }
}

/// Return how the person is answered who wants the bench.
fn hold(external_usage: &ExternalUsage) -> cwk_domain::failure::Result<()> {
    let person = Actor::Person("ann".to_string());
    let none = Board::default();
    resource::check_hold(&bench(), &person, &none, &declared(false), external_usage)
}

#[test]
fn the_person_gets_what_is_free() {
    assert!(hold(&held_by(vec![elsewhere(false)])).is_ok());
    let refusal = hold(&held_by(vec![elsewhere(false); 2])).unwrap_err();
    assert!(
        refusal
            .because
            .ends_with("Wait until the work is handed over, or abandon it there.")
    );
    assert_eq!(refusal.remedy, None);
}

#[test]
fn what_a_lost_project_holds_is_released_first() {
    let refusal = hold(&held_by(vec![elsewhere(true); 2])).unwrap_err();
    assert_eq!(refusal.remedy, Some(Remedy::ReleaseResource(bench())));
}

#[test]
fn the_person_holds_one_only() {
    let refusal = hold(&held_by(vec![Holder::Person(String::new())])).unwrap_err();
    assert_eq!(refusal.because, "you hold bench already.");
}

#[test]
fn no_agent_holds_or_releases_a_resource() {
    let agent = Actor::Agent(RoleName::new("dev").unwrap());
    let person = [Holder::Person(String::new())];
    let nothing = ExternalUsage::default();
    let none = Board::default();
    assert!(
        resource::check_hold(&bench(), &agent, &none, &declared(false), &nothing)
            .is_err()
    );
    assert!(resource::check_release(&bench(), &agent, &person).is_err());
}

#[test]
fn a_bench_of_a_task_is_not_released_by_hand() {
    let person = Actor::Person("ann".to_string());
    let release = |holders: &[Holder]| {
        resource::check_release(&bench(), &person, holders)
            .map_err(|failure| failure.because)
    };
    assert_eq!(release(&[elsewhere(true)]), Ok(()));
    assert!(release(&[elsewhere(false)]).unwrap_err().contains("not by you"));
    assert!(release(&[]).unwrap_err().contains("nothing to release"));
}
