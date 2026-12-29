//! What the projects on one machine share: slots, benches, heavy builds.
//!
//! Each board writes down what its tasks hold, and reads what the others wrote. Whether
//! an agent of another project still works cannot be seen in the files of its board. So
//! what is written counts until the task is over there, or its own motor takes it back.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use cwk_adapters::machine::{self, MachineUsage};
use cwk_adapters::machine_settings;
use cwk_adapters::{reserved_resources, store};
use cwk_domain::actor::Actor;
use cwk_domain::board::Board;
use cwk_domain::failure::Result;
use cwk_domain::names::ResourceId;
use cwk_domain::resource::{Claim, ExternalUsage, Holder};
use cwk_domain::task::Task;
use cwk_operations::resource;

use crate::resources::with_shared;

/// The machine as one board sees it.
pub struct Machine<'a> {
    pub root: &'a Path,
}

impl Machine<'_> {
    /// Return whether the projects here share anything. If not, nothing is written.
    pub fn is_shared(&self) -> Result<bool> {
        Ok(machine_settings::machine_slots()?.is_some()
            || !machine_settings::machine_resources()?.is_empty())
    }

    /// Return what the other projects and the person hold.
    pub fn external_usage(&self) -> Result<ExternalUsage> {
        let mut usage = ExternalUsage::default();
        for (name, note) in reserved_resources::read(self.root)? {
            usage.holders.insert(name, vec![Holder::Person(note)]);
        }
        if !self.is_shared()? {
            return Ok(usage);
        }
        let mut in_use = without_ended(machine::read()?);
        // The tasks of this board are counted from the board itself.
        in_use.boards.retain(|(root, _)| !self.is_own(root));
        for name in machine_settings::machine_resources()?.into_keys() {
            let holders = self.holders(&name, &in_use);
            usage.holders.insert(name, holders);
        }
        let boards = in_use.boards.iter().filter(|(root, _)| has_tasks(root));
        let taken =
            boards.flat_map(|(_, claims)| claims).filter(|claim| claim.takes_slot);
        usage.slots = taken.count().try_into().unwrap_or(u64::MAX);
        usage.slot_limit = machine_settings::machine_slots()?;
        Ok(usage)
    }

    /// Let no other project start anything as long as the returned file is open. There
    /// is none where nothing is shared.
    pub fn lock(&self) -> Result<Option<File>> {
        if self.is_shared()? { machine::lock().map(Some) } else { Ok(None) }
    }

    /// Write down what this board holds, in the place of what was there. Return that.
    pub fn replace_claims(&self, claims: Vec<Claim>) -> Result<Vec<Claim>> {
        if !self.is_shared()? {
            return Ok(Vec::new());
        }
        let mut in_use = machine::read()?;
        let before = self.claims(&in_use);
        if claims != before {
            let root = fs::canonicalize(self.root).unwrap_or(self.root.to_path_buf());
            in_use.boards.retain(|(root, _)| !self.is_own(root));
            in_use.boards.push((root, claims));
            machine::write(&in_use)?;
        }
        Ok(before)
    }

    /// Write down that a task of this board holds what it takes. Return what was
    /// written down before.
    pub fn add_claim(&self, task: &Task) -> Result<Vec<Claim>> {
        if !self.is_shared()? {
            return Ok(Vec::new());
        }
        let mut claims = self.claims(&machine::read()?);
        claims.retain(|claim| claim.task != task.id);
        claims.push(Claim {
            task: task.id.clone(),
            resources: task.resources.clone(),
            takes_slot: true,
        });
        self.replace_claims(claims)
    }

    /// Return what is written down for this board.
    pub fn claims(&self, in_use: &MachineUsage) -> Vec<Claim> {
        let own = in_use.boards.iter().find(|(root, _)| self.is_own(root));
        own.map(|(_, claims)| claims.clone()).unwrap_or_default()
    }

    /// Return whether the person holds a resource that all projects share.
    pub fn is_held_by_person(&self, name: &ResourceId) -> Result<bool> {
        Ok(machine::read()?.person.contains_key(name))
    }

    /// Take a shared resource for the person until they release it.
    pub fn hold(&self, name: &ResourceId, actor: &Actor, note: &str) -> Result<()> {
        let _lock = machine::lock()?;
        let mut in_use = machine::read()?;
        let written = self.claims(&in_use);
        // The tasks that are written down are among the holders already.
        let board = store::board(self.root)?
            .filtered(|task| !written.iter().any(|claim| claim.task == task.id));
        let holders = self.holders(name, &without_ended(in_use.clone()));
        let mut usage = ExternalUsage::default();
        usage.holders.insert(name.clone(), holders);
        let declared = with_shared(store::resources(self.root)?)?;
        resource::check_hold(name, actor, &board, &declared, &usage)?;
        in_use.person.insert(name.clone(), note.to_string());
        machine::write(&in_use)
    }

    /// Free what the person holds, or a task whose project is gone.
    pub fn release(&self, name: &ResourceId, actor: &Actor) -> Result<()> {
        let _lock = machine::lock()?;
        let mut in_use = machine::read()?;
        let holders = self.holders(name, &without_ended(in_use.clone()));
        resource::check_release(name, actor, &holders)?;
        in_use.person.remove(name);
        for (root, claims) in &mut in_use.boards {
            if !has_tasks(root) {
                claims.retain(|claim| !claim.resources.contains(name));
            }
        }
        machine::write(&in_use)
    }

    /// Return who holds that resource: the person, then the tasks.
    fn holders(&self, name: &ResourceId, in_use: &MachineUsage) -> Vec<Holder> {
        let person = in_use.person.get(name).cloned().map(Holder::Person);
        let mut holders: Vec<Holder> = person.into_iter().collect();
        for (root, claims) in &in_use.boards {
            for claim in claims.iter().filter(|claim| claim.resources.contains(name)) {
                holders.push(Holder::Task {
                    task: claim.task.clone(),
                    project: self.project_name(root, in_use),
                    is_lost: !has_tasks(root),
                });
            }
        }
        holders
    }

    /// Return the folder of another project, with its path where two have one name.
    fn project_name(&self, root: &Path, in_use: &MachineUsage) -> Option<String> {
        if self.is_own(root) {
            return None;
        }
        let own = fs::canonicalize(self.root).unwrap_or(self.root.to_path_buf());
        let others = in_use.boards.iter().map(|(root, _)| root);
        let mut roots: Vec<&PathBuf> = others.chain([&own]).collect();
        roots.sort();
        roots.dedup();
        let count =
            roots.iter().filter(|other| name_of(other) == name_of(root)).count();
        let folder = root.parent().unwrap_or(root);
        match name_of(root) {
            Some(name) if count <= 1 => Some(name.to_string_lossy().into_owned()),
            _ => Some(folder.display().to_string()),
        }
    }

    /// Return whether that path leads to this board, by whatever way.
    fn is_own(&self, root: &Path) -> bool {
        match (fs::canonicalize(root), fs::canonicalize(self.root)) {
            (Ok(root), Ok(own)) => root == own,
            _ => false,
        }
    }
}

/// Return the name of the folder that a board is in.
fn name_of(root: &Path) -> Option<&OsStr> {
    root.parent().and_then(Path::file_name)
}

/// Return whether a board is still at its place.
fn has_tasks(root: &Path) -> bool {
    root.join("tasks").is_dir()
}

/// Leave out the tasks that were handed over or closed, or are not on their board.
///
/// A new task stays: its agent may have an answer and work on, and only its own motor
/// can tell. Where a board is gone or cannot be read, all stay: an agent may work.
fn without_ended(mut in_use: MachineUsage) -> MachineUsage {
    for (root, claims) in &mut in_use.boards {
        if claims.is_empty() || !has_tasks(root) {
            continue;
        }
        if let Ok(tasks) = store::board(root) {
            claims.retain(|claim| is_open(claim, &tasks));
        }
    }
    in_use
}

fn is_open(claim: &Claim, tasks: &Board) -> bool {
    tasks.get(&claim.task).is_some_and(|task| !task.stage.is_terminal())
}
