# The Task Model

This document defines what a task is, what its fields mean, and which stage transitions
the engine allows. It applies to every role. The commands that act on tasks are covered
in the skills.

---

## 1. Structure

Tasks live in `<board>/tasks/` as markdown files, one file per task, named by `id`. The
file is the sole source of truth.

Each file has two parts: a fenced JSON header read by the engine, and markdown prose
below it (the brief) read by agents.

- `id` — unique identifier; no format is imposed.
- `title` — one-line name for the task. The ID is not a name.
- `role` — the role that owes the work. Tasks are assigned to a role, never to a person.
- `kind` — type of work: `task` (bounded work for one role), `bugfix` (something that
  worked and broke), `feature` (new capability), `review` (audit another role's work),
  `doc` (writing for people). Defaults to `task`. The engine does not branch on `kind`;
  readers use it.
- `stage` — current progress (see §2).
- `parent` — parent task ID. Only children name their parent; parents never list
  children so links cannot disagree.
- `priority` — `urgent`, `high`, `normal`, or `low`. Goals are compared first, so a
  child's priority orders work only within its own goal. Between equal goals, one
  already started goes first, then the one added earlier. A prerequisite needed by a
  higher-priority task takes that task's place in the queue.
- `branch` — git branch for this work. Set only when it differs from ancestors;
  otherwise inherited. In a git repository all work has
  one, also where no file changes.
- `provides` — contracts promised by this task: name, type, and once delivered, value
  and provenance.
- `requires` — required inputs, each naming both the producing task and the contract
  name. There is no implicit upstream search by contract name alone.
- `resources` — scarce resources needed while running (a bench, programmer, or licence).
  Active occupancy is derived from `stage` and never stored here.
- `halt` — present only while stopped; holds the halt kind and reason (see §2).
- `question` — the last question asked on this task, and its answer once there is one.
  Asking does not change `stage` or release held resources.

The prose beneath the header is the brief. It grows instead of being replaced: sending
work back appends what was wrong beneath the original request.

### A Goal Is Derived, Never Declared

There is no goal field or type. **Any task that has children is a goal.**

- No agent is started to do a goal's work: the work is in its children. Its
  planner is told when a child needs a decision or all of them are finished.
- A goal cannot be handed over while any child is still open, and cannot promise a
  contract that no child delivers.
- Contracts declared before decomposition stay on the goal as its facade for
  downstream tasks.
- Accepting a goal closes the delivered work beneath it.

---

## 2. Stage

`stage` records progress only:

- `new` — not started
- `in-progress` — under way
- `fixed` — delivered, awaiting acceptance
- `closed` — accepted
- `abandoned` — given up, with a reason

Two other facts are kept separate from `stage`:

- **halt** — stored beside `stage`. Lifting a halt lets the task resume in its existing
  conversation.
- **waiting on inputs** — computed from the board whenever queried, never stored.

### How Work Ends

`fixed`, `closed`, and `abandoned` all mean the author has finished, with two
distinctions:

- **The work exists** (`fixed` or `closed`) — satisfies waiting tasks and publishes
  contracts. An abandoned task produced nothing.
- **The author is finished** (`fixed`, `closed`, or `abandoned`) — `fixed` counts as
  finished for the author and waits only for acceptance.

Abandoning a task never releases tasks waiting on its contracts; those
tasks become stranded.

### Stage Transitions

- **Handing over (`fixed`) is reached only from `in-progress`.**
- **Accepting (`closed`) is reached only from `fixed`.**
- **Publishing moves (`fixed`, `closed`) require a report** stating what was done and
  how it was checked.
- **Reopening finished work requires a reason** and withdraws delivered contracts so
  downstream tasks see what changed.
- **Abandoning requires a reason.** Stopped tasks may be abandoned as they
  are. Tasks with unfinished children cannot be abandoned until every child is resolved
  from the bottom up. Nothing may be created or sent back under an abandoned task.
- **The brief and the required contracts can be edited** only while no agent has begun the
  task. Later its agent would work by what is no longer written there.
- **A halt requires a reason** so the reader who lifts it later knows why work stopped.

### Nothing Runs Ahead of Its Inputs

A task with undelivered required contracts cannot start. Neither can one that needs files
of another branch, until that branch is merged into the main branch. Four states explain why a task
is not ready:

- **stopped** — halted; needs a decision and lift before continuing.
- **waiting** — required contracts are not yet delivered, and will be; no action needed.
  Or a required `verdict` came to `fail`: then the planner has to send the work back, or
  accept the failure.
- **stranded** — a required contract was promised by an abandoned task; the wait will
  not end until the plan changes.
- **unpromised** — a required contract is not promised by any task on the board; fix the
  declaration.

### Slots and Scarce Resources

Running a task takes one slot, determined by machine capacity rather than by the task. A
task without a free slot waits. A goal does not run directly and occupies neither a
slot nor a scarce resource. A task that is stopped or waits for an answer gives up its
slot once its agent ended the turn and every file is committed. It keeps its resources.

When there is room for one of two ready tasks, the order under `priority` decides. A task
that lacks a scarce resource does not hold up the ones behind it.

---

## 3. Contracts

A contract is a typed fact one task produces and another relies on. `provides` lists
what a task promises; `requires` lists what it needs by producing task and contract
name.

Contracts live inside the task that promises them and are not globally unique across the
board: two tasks may each promise `artifacts` without renaming one to
`updated_artifacts`.

Every contract requires an explicit type.

### Provenance

Every delivered contract records how its value was established, using one of three
non-overlapping kinds:

- **by code** — produced by a program; names both where it was produced and the git
  commit so it can be reproduced.
- **by hand** — written or judged directly (a verdict, decision, or manual figure);
  names its source.
- **from outside** — taken from beyond the board (a vendor, datasheet, or bench); names
  its source.

Always record the honest provenance kind; never mislabel a value to satisfy the field.

### Lifecycle

1. **Design time** — the planner declares contract names and types before work starts so
   downstream tasks can depend on them.
2. **Run time** — the author establishes the values and delivers them at hand-off.
3. **One place** — delivered contracts are stored in the task header and read from there.

Reopening a returned task moves its stage and revokes its delivered contracts in one
write, so stage and deliveries never disagree.

---

## 4. The Report

Every hand-off requires a report stating what was concluded, what was done, and what was
checked. The report is kept on the task.

Keep heavy evidence — compiler errors, stack traces, console dumps — out of the report
and task body so the task stays readable for later agents.
