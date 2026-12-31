//! Goals: tasks with other tasks beneath them. A task is a goal as soon as another one
//! names it as its parent.

use std::collections::{BTreeMap, BTreeSet};

use crate::board::{Board, MAX_DEPTH};
use crate::names::TaskId;
use crate::stage::Stage;
use crate::task::Task;

impl Board {
    /// Return the tasks directly beneath this one.
    pub fn children(&self, parent: &TaskId) -> Vec<&Task> {
        self.tasks().filter(|task| task.parent.as_ref() == Some(parent)).collect()
    }

    /// Return tasks in the order of the work: each after those whose results it or a
    /// task beneath it needs, and otherwise the one that was added first. A task that
    /// does not know when it was added is older than all that do.
    pub fn in_work_order<'a>(&'a self, mut tasks: Vec<&'a Task>) -> Vec<&'a Task> {
        tasks.sort_by_key(|task| (task.added, &task.id));
        let trees: BTreeMap<&TaskId, BTreeSet<TaskId>> =
            tasks.iter().map(|task| (&task.id, self.tree(&task.id))).collect();
        let sources_of = |tree: &BTreeSet<TaskId>| -> BTreeSet<&TaskId> {
            let members = tree.iter().filter_map(|id| self.get(id));
            members.flat_map(|member| &member.requires).map(|need| &need.task).collect()
        };
        let sources: BTreeMap<&TaskId, BTreeSet<&TaskId>> =
            trees.iter().map(|(id, tree)| (*id, sources_of(tree))).collect();
        let needs_one_of = |task: &Task, others: &[&Task]| {
            let sources = &sources[&task.id];
            let mut others = others.iter().filter(|other| other.id != task.id);
            others.any(|other| trees[&other.id].iter().any(|id| sources.contains(id)))
        };
        let mut ordered = Vec::new();
        while !tasks.is_empty() {
            // Tasks that wait for each other have no first one.
            let next = tasks.iter().position(|task| !needs_one_of(task, &tasks));
            ordered.push(tasks.remove(next.unwrap_or(0)));
        }
        ordered
    }

    /// Return whether an agent works on the task itself, and not on tasks beneath it.
    pub fn is_leaf(&self, id: &TaskId) -> bool {
        self.children(id).is_empty()
    }

    /// Return whether a task beneath this one, at any depth, is not finished.
    pub fn has_unfinished_beneath(&self, id: &TaskId) -> bool {
        !self.unfinished_beneath(id).is_empty()
    }

    /// Return the tasks beneath this one, at any depth, that are not finished. One can
    /// come back beneath a goal that was handed over.
    pub fn unfinished_beneath(&self, id: &TaskId) -> Vec<&TaskId> {
        let mut beneath = self.descendants(id);
        beneath.retain(|task| !task.stage.is_terminal());
        beneath.into_iter().map(|task| &task.id).collect()
    }

    /// Return the tasks above, the nearest first.
    pub fn ancestors(&self, id: &TaskId) -> Vec<&Task> {
        let mut ancestors = Vec::new();
        let mut next = self.get(id).and_then(|task| self.parent_of(task));
        while let Some(parent) = next {
            if ancestors.len() == MAX_DEPTH {
                break;
            }
            ancestors.push(parent);
            next = self.parent_of(parent);
        }
        ancestors
    }

    /// Return the topmost task over this one, or the task itself.
    pub fn top_of<'a>(&'a self, task: &'a Task) -> &'a Task {
        self.ancestors(&task.id).pop().unwrap_or(task)
    }

    /// Return whether a task above was abandoned.
    pub fn is_under_abandoned(&self, id: &TaskId) -> bool {
        self.ancestors(id).iter().any(|above| above.stage == Stage::Abandoned)
    }

    /// Return the abandoned task that is nearest above, `task` itself first.
    pub fn nearest_abandoned<'a>(&'a self, task: &'a Task) -> Option<&'a TaskId> {
        let above = self.ancestors(&task.id);
        let mut goals = [task].into_iter().chain(above);
        goals.find(|goal| goal.stage == Stage::Abandoned).map(|goal| &goal.id)
    }

    /// Return all tasks beneath this one, level by level.
    pub fn descendants(&self, root: &TaskId) -> Vec<&Task> {
        let mut descendants = Vec::new();
        let mut seen = BTreeSet::from([root]);
        let mut level = vec![root];
        for _ in 0..MAX_DEPTH {
            let mut next_level = Vec::new();
            for parent in level {
                for child in self.children(parent) {
                    if seen.insert(&child.id) {
                        descendants.push(child);
                        next_level.push(&child.id);
                    }
                }
            }
            level = next_level;
        }
        descendants
    }

    /// Return whether an agent has begun the task and not handed it over. A goal is
    /// never at work itself: what is beneath it is.
    pub fn is_at_work(&self, task: &Task) -> bool {
        task.stage == Stage::InProgress && self.is_leaf(&task.id)
    }

    /// Return whether the task is a goal in progress, so that it needs its planner.
    pub fn is_goal_in_progress(&self, task: &Task) -> bool {
        task.stage == Stage::InProgress && !self.is_leaf(&task.id)
    }

    /// Return whether something beneath the goal is worked on.
    pub fn is_begun(&self, goal: &TaskId) -> bool {
        self.descendants(goal).iter().any(|part| part.stage == Stage::InProgress)
    }

    /// Return the IDs of a task and of all tasks beneath it.
    pub fn tree(&self, root: &TaskId) -> BTreeSet<TaskId> {
        let beneath = self.descendants(root).into_iter().map(|task| task.id.clone());
        beneath.chain([root.clone()]).collect()
    }

    /// Return whether the task is abandoned, and all beneath it too.
    pub fn is_abandoned_tree(&self, task: &Task) -> bool {
        let beneath = self.descendants(&task.id);
        task.stage == Stage::Abandoned
            && beneath.iter().all(|member| member.stage == Stage::Abandoned)
    }

    /// Return the IDs of all tasks in the trees that hold one of `members`.
    pub fn whole_trees(&self, members: &[&Task]) -> BTreeSet<TaskId> {
        let mut shown = BTreeSet::new();
        for task in members {
            if !shown.contains(&task.id) {
                shown.append(&mut self.tree(&self.top_of(task).id));
                shown.insert(task.id.clone());
            }
        }
        shown
    }
}
