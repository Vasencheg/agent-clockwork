[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Architecture

# What calls what

A map of this repository: where a command goes, what each crate and module is asked for, and who asks it.

`domain-language.md` says what the words mean and which layer may hold them. This map says how the parts in `crates/` reach each other. A path such as `cli/src/main.rs` begins there. The layer rules are enforced by the Rust compiler through workspace crate dependencies in `Cargo.toml`.

Counts are left out on purpose. A number written in prose is a copy of something the source already knows, and the copy is what goes stale.

---

## 1. Two routes through the engine

The fork is in `crates/cli/src/main.rs`, and read-only commands are listed once as `READ_ONLY` in `crates/cli/src/main.rs` (shared with `crates/cli/src/ipc.rs`).

**Looking.** These print the same for every role, so `--as` is refused on them. `init` is among them too: it makes a board, and no role has a part in that. The notes are not: a role sees its own, and a planner names another one with `--role`.

1. `cli/src/commands.rs` declares all commands and options (clap).
2. `cli/src/typed.rs` parses the arguments and words the refusals of what was typed wrong.
3. `cli/src/main.rs` hands the command to `show.rs`, `roles.rs`, `knowledge.rs` or another module of its subject.
4. A query of `application` answers: `overview.rs`, `task_details.rs`, `task_diff.rs`, `proposals.rs`, `resources.rs`, `start_queue.rs`, `library.rs` or `agent_programs.rs`. It reads the files through `adapters/src/store.rs`.
5. `presenters/src/` makes `Text`, `Block` and `Table` of the answer.
6. `cli/src/console.rs` writes them to stdout or stderr.

**For an agent.** With `ipc` in front, `typed::line_of_agent` routes the line to `cli/src/ipc.rs`. It uses the same application queries and `cli/src/acting.rs`, and prints plain text via `presenters/src/ipc.rs`.

**Doing.** Everything that changes the board.

1. `cli/src/commands.rs` declares the command.
2. `cli/src/acting.rs` picks the act and decides nothing.
3. `application/src/actions.rs` does it, with `Actions::perform` or `Actions::perform_on`:
   1. It decides: `Store::read`, then a function of `operations`. Every rule lives there.
   2. `Store::save` checks that nobody changed the board meanwhile, and writes each file whole.
   3. `journal::append` adds the lines to the journal.
   4. `Aftermath::carry_out` ends the agents that are finished, and calls `AgentUpdates::announce` and `BranchCleaner::remove_finished`.
4. `presenters/src/change.rs` says what has changed.

The whole shape rests on one invariant: **operations write nothing**. Each function in `crates/operations/` takes a `&Situation` and returns `Result<Change>`. `Store` lives in `cwk-adapters`, which `cwk-cli` cannot import. When an act touches the world between deciding and saving — `TaskStarter` and `PlannerRestarter` starting an agent — it saves afterward and re-runs its `decide` closure if the board changed meanwhile.

---

## 2. The layers

Each layer is a Cargo crate in `Cargo.toml`. An import against this order fails to compile.

| crate | holds | depends on |
| :--- | :--- | :--- |
| `crates/domain` (`cwk-domain`) | types, rules, multi-task queries on `Board` | `sha2` only |
| `crates/operations` (`cwk-operations`) | pure board transitions returning `Result<Change>` | `cwk-domain` (`serde_json`) |
| `crates/adapters` (`cwk-adapters`) | files, git, `hc`, hooks, motor lock, `assets/` | `cwk-domain` |
| `crates/presenters` (`cwk-presenters`) | terminal and IPC formatting | `cwk-domain` |
| `crates/application` (`cwk-application`) | orchestration, queries, motor, agent lifecycle | `cwk-domain`, `cwk-operations`, `cwk-adapters` |
| `crates/cli` (`cwk-cli`, bin `cwk`) | argument parsing, streams, interactive dialogs | `cwk-domain`, `cwk-application`, `cwk-presenters` |

Where `application` needs formatted prompts or notices from the upper layer, it asks through narrow traits (`InstructionWriter` in `session_hook.rs`, `MessageWriter` in `notifier.rs`), implemented by `PromptWriter` in `cli/src/prompt_writer.rs`.

### Modules in `crates/application/src/`

| module | main types / fns | answers for |
| :--- | :--- | :--- |
| `actions.rs` | `Actions`, `TaskDraft` | mutating commands: read, decide, save, journal, aftermath |
| `bookkeeping.rs` | `write_down`, `write_down_change` | the journal, then a commit of the board on its own branch |
| `aftermath.rs` | `Aftermath` | post-save steps: stop finished agents, announce updates, clean up |
| `agent_launcher.rs` | `AgentLauncher`, `Instructions`, `FailedLaunch` | start or message an agent, then save task state |
| `agent_monitor.rs` | `live_agents`, `waiting_for_news`, `state_text` | query host status for active tasks and idle resuming tasks; say why an agent cannot be told now |
| `agent_programs.rs` | `AgentPrograms`, `setup_of` | which agent program each role uses and whether it is installed |
| `agent_updates.rs` | `AgentUpdates`, `news_text`, `changes_text` | deliver answers, lifted stops, returns and stop notices |
| `branch_checker.rs` | `BranchChecker`, `may_be_held` | check git for missing branches and unmerged required files |
| `branch_cleaner.rs` | `BranchCleaner` | remove finished worktrees and empty engine branches |
| `branch_work.rs` | `commit`, `check_name`, `apply_name` | commit checkpoints and rename branches in git |
| `command_hook.rs` | `CommandHook` | decide whether an agent may run a shell command |
| `conversation_choice.rs` | `choose_conversation` | choose whether to resume a conversation or start a new one |
| `decisions.rs` | `Decision` | load pending questions and finished tasks for `cwk answer` |
| `fault_notices.rs` | `FaultNotices` | decide when the person hears of a fault of the motor itself |
| `folder_allocator.rs` | `FolderAllocator` | prepare or switch a worktree/shared checkout for a task |
| `folders.rs` | `Folders` | read current checkout and worktree states from git |
| `handover_files.rs` | `read` | inspect uncommitted files and delivered file paths on handoff |
| `library.rs` | `Library`, `Prompt`, `unpack`, `settings_example` | roles and whether they can work, documents, notes, prompt assembly and asset unpacking |
| `live_state.rs` | `LiveState` | combine agents, room, folders, branch blockers and pending calls |
| `machine.rs` | `Machine` | cross-project shared slots, claims and machine resource holds |
| `merge_request.rs` | `MergeCheck`, `check`, `request_of` | build merge consent requests from branch state |
| `motor.rs` | `Motor` | run motor rounds, start/stop background motor |
| `new_board.rs` | `StartedBoard`, `create` | initialize a board directory and initial settings |
| `notifier.rs` | `Notifier`, `MessageWriter`, `Deliveries` | debounce, deduplicate and deliver calls to person, planners, room |
| `orphaned_agents.rs` | `end`, `end_all` | stop agent processes left running after their terminal closed |
| `overview.rs` | `Overview`, `RunningState` | read full board overview for `cwk board` |
| `planner_restarter.rs` | `PlannerRestarter`, `RestartedPlanners` | restart planners whose terminal exited when work needs them |
| `prompt_sources.rs` | `TaskSources`, `RoomSources` | collect board, role and note data for prompts |
| `proposals.rs` | `all`, `find` | read proposals for `cwk proposal list` and `show` |
| `resources.rs` | `ResourceUse`, `with_shared`, `hold`, `release` | combine board/machine resources and handle person holds |
| `room_keeper.rs` | `RoomKeeper`, `OpenRoom` | open the planning room and send messages to its agent |
| `round.rs` | `Round`, `RoundReport`, `TaskOutcomes` | execute one motor round across recovery, updates, cleanup, starts |
| `session_hook.rs` | `SessionHook`, `InstructionWriter` | record agent conversation IDs and handle `/clear` or compaction |
| `start_queue.rs` | `StartQueue`, `QueuePreview`, `tasks_keeping_slots` | compute `StartPlan` and machine claims for `motor next` and rounds |
| `task_details.rs` | `TaskDetails` | load full task details for `cwk task show` |
| `task_diff.rs` | `TaskDiff`, `BranchChanges`, `read` | show git diff for a task without switching folders |
| `task_starter.rs` | `TaskStarter` | lock machine/project, decide start, claim slot, launch agent |

### Modules in `crates/presenters/src/`

| module | answers for |
| :--- | :--- |
| `text.rs`, `block.rs`, `table.rs`, `page.rs` | styled text, blocks, tables and one screen, broken to a width |
| `theme.rs` | what each colour, mark and frame means |
| `markdown.rs` | texts that a person or an agent wrote |
| `refusal.rs` | a `Remedy` as a command for a person, or as a skill for an agent |
| `ipc.rs` | every answer to an agent, as plain text |
| `help.rs` | the help, from the commands that `cli/src/help.rs` hands over |
| `board.rs`, `calls.rs`, `task.rs`, `change.rs`, `decision.rs` | the board, what waits, one task, what a command changed, what is decided on |
| `agent.rs`, `motor.rs`, `knowledge.rs`, `proposals.rs`, `resources.rs`, `role.rs`, `settings.rs` | the views of the other subjects |

A presenter reads no file, no variable and no clock: it is handed what to draw.

### Modules in `crates/cli/src/`

| module | answers for |
| :--- | :--- |
| `main.rs`, `commands.rs`, `typed.rs`, `arguments.rs`, `help.rs` | the declared commands, and what was typed |
| `acting.rs`, `show.rs`, `roles.rs`, `knowledge.rs`, `room.rs`, `motor.rs` | one command each, or those of one subject |
| `answering.rs`, `editor.rs` | `cwk answer`, and longer texts in the editor of the person |
| `ipc.rs`, `hook.rs`, `prompt_writer.rs` | what agents and their programs read |
| `console.rs`, `screen.rs`, `interrupt.rs` | the terminal: lines, the whole screen, Ctrl+C |

`crates/operations/` and `crates/presenters/` are plain functions and data types with no mutable state between calls.

---

## 3. Commands and where they go

All commands are declared in `crates/cli/src/commands.rs`.

| subject | acts | reaches |
| :--- | :--- | :--- |
| `init` | — | `application/src/new_board.rs` |
| `board` | — | `application/src/overview.rs` (`--watch` in `cli/src/show.rs`) |
| `answer` | — | `application/src/decisions.rs` + `operations/src/question.rs`, `review.rs` |
| `room` | — | `operations/src/room.rs` + `application/src/room_keeper.rs` (`--id`: `Actions::terminal_of`) |
| `task` | `new`, `edit`, `priority`, `branch`, `abandon` | `operations/src/planning.rs` |
| `task` | `start`, `checkpoint` | `operations/src/running.rs` + `task_starter.rs` / `branch_work.rs` |
| `task` | `hand-off` | `operations/src/delivery.rs` + `operations/src/values.rs` |
| `task` | `accept`, `send-back` | `operations/src/review.rs` |
| `task` | `ask`, `answer` | `operations/src/question.rs` |
| `task` | `halt`, `lift` | `operations/src/stop.rs` |
| `task` | `attach` | `Actions::attach_evidence` -> `adapters/src/evidence.rs` |
| `task` | `show`, `diff`, `prompt` | `task_details.rs`, `task_diff.rs`, `prompt_sources.rs` (read-only) |
| `proposal` | `new`, `take`, `reject` | `operations/src/proposal.rs` |
| `proposal` | `list`, `show` | `application/src/proposals.rs` (read-only) |
| `resource` | `declare`, `undeclare`, `hold`, `release` | `operations/src/resource.rs` + `application/src/resources.rs` |
| `resource` | `list` | `application/src/resources.rs` (read-only) |
| `motor` | `start`, `stop`, `once` | `application/src/motor.rs`, `round.rs`, `operations/src/recovery.rs` |
| `motor` | `next`, `status` | `start_queue.rs`, `motor::running` (read-only) |
| `role` | `list`, `check`, `prompt` | `application/src/library.rs` (read-only) |
| `role` | `install` | `adapters/src/role_offers.rs` + `operations/src/role.rs` |
| `knowledge` | `list`, `show`, `write` | `application/src/library.rs` |
| `agent` | `list` | `application/src/agent_programs.rs` (read-only) |
| `settings` | `show`, `example` | `application/src/library.rs` (read-only) |
| `hook` | `started`, `before-command` | `application/src/session_hook.rs`, `command_hook.rs` |

---

## 4. The domain (`crates/domain/src/`)

### Aggregates

These are what `Store` and adapters save and load. Everything else is computed from them.

| module | holds |
| :--- | :--- |
| `task.rs`, `task_change.rs` | `Task`, `Halt`, `HaltKind`, `Step`, and pure state transitions returning `TaskChange`. Stage and contracts change together. |
| `proposal.rs` | `Proposal`, `Resolution`, `ProposalMap`, `open_proposals`. |
| `resource.rs` | `Resource`, `ResourceMap`, `Holder`, `Claim`, `ExternalUsage`, and `Board` capacity queries. |
| `role.rs` | `Role`, `RoleMap`, `RoleCheck`: what is wrong with its file, procedures, documents, allowed git actions, and `plans`. |
| `role_offer.rs` | `RoleOffer`, `RoleInstallation`: roles from outside, and which of them a board takes. |
| `room.rs` | `Room`, `RoomStatus`, and `Board` queries for work planned or heard in the room. |

### Core rules and types

| module | holds |
| :--- | :--- |
| `board.rs` | `Board`: map of `TaskId -> Task` and lookup (`get`, `find`, `parent_of`, `tasks`). |
| `stage.rs` | `Stage`, `TaskKind`, `Priority`, and `Stage::check_move` (valid stage transitions). |
| `failure.rs` | `Failure`, `Remedy`, `Result<T>`, `fail` — one error type for the whole engine. |
| `actor.rs` | `Actor` (`Agent(RoleName)` / `Person(String)`): `check_may_plan`, `check_may_use_git`. |
| `change.rs` | `Change`: tasks, proposals, resources, undeclared IDs, and events to save. |

### Questions to the board

Nothing here is stored. Multi-task rules are methods on `Board` or summary types, asked afresh each time.

| module | asks | asked by |
| :--- | :--- | :--- |
| `readiness.rs` | `Board::readiness` (`Readiness`) | `start_plan`, `task_status`, `call`, `running`, `delivery`, `branch_checker`, `task_details` |
| `task_status.rs` | `Board::status` (`TaskStatus`), `unfinished_trees` | `overview`, `presenters/src/board.rs`, `ipc.rs` |
| `handoff.rs` | `unproduced_contracts`, `acceptance_blocker`, `is_out_of_date`, `inputs_of` | `operations/src/delivery.rs`, `review.rs`, `running.rs`, `call`, `task_status`, `overview`, `decisions` |
| `goal.rs` | `children`, `is_leaf`, `ancestors`, `descendants`, `is_begun`, `whole_trees` | `branch`, `handoff`, `call`, `operations`, `application` |
| `branch.rs` | `branch_of`, `folder_branch`, `is_branch_finished`, `started` | `branch_checker`, `branch_cleaner`, `folder_allocator`, `folders`, `pause`, `start_plan`, `worktree`, `planning` |
| `branch_blocker.rs` | `BranchBlocker`, `RequiredFiles` | `branch_checker`, `start_queue`, `start_plan`, `call`, `running`, `presenters` |
| `room.rs` | `is_planned_in_room`, `is_heard_in_room`, `planners_above` | `operations/src/question.rs`, `running.rs`, `delivery.rs`, `call`, `start_queue`, `agent_updates` |
| `call.rs` | `CallSources::pending`, `calls_for_planner`, `stop_record`, `plan_record` | `live_state`, `planner_restarter`, `agent_updates`, `aftermath` |
| `told_calls.rs` | `ToldCalls`, `PreviousCalls` (debounce, escalation, cleanup) | `notifier`, `motor`, `live_state`, `planner_restarter`, `delivery_log` |
| `pause.rs` | `paused`, `tasks_keeping_slots`, `released_tasks`, `uncommitted_files` | `start_queue`, `task_starter`, `agent_updates`, `overview` |
| `queue_order.rs` | `Board::queue_of` (`QueueEntry`) | `start_plan`, `presenters/src/motor.rs` |
| `start_plan.rs` | `StartPlan::new`, `ResourceWait`, `WorktreeWait` | `start_queue`, `round`, `presenters/src/motor.rs` |
| `worktree.rs` | `WorktreePool`, `WorktreePlace`, `OccupiedWorktree` | `folders`, `folder_allocator`, `branch_cleaner`, `overview`, `start_plan`, `running` |
| `archive.rs` | `BoardFilter`, `Archive`, `position_in` | `overview`, `presenters/src/board.rs`, `ipc.rs`, `cli/src/arguments.rs` |
| `merge.rs` | `Branches`, `Merge` | `adapters/src/git_line.rs`, for `command_hook` |

### Small values

`names.rs` (`TaskId`, `RoleName`, `ResourceId`, `ProposalId`, `RoomId`, `BranchName`, `ContractName`, `SkillName`, `DocumentName`, `PromptName`, `ModelName`, `TopicName`, `TaskPrefix`), `event.rs`, `contract.rs`, `conversation.rs`, `question.rs`, `setup.rs`, `agent_status.rs`, `current_setting.rs`, `git_action.rs`, `note.rs`, `document.rs`, `prompt.rs`, `motor.rs`, `digest.rs`, `variables.rs`.

---

## 5. The adapters (`crates/adapters/src/`)

`application` calls them. Only a few call each other.

**The board**

- `store.rs` reads and writes the tasks, proposals and resources, through `task_file.rs`, `proposal_file.rs` and `resource_file.rs`. The first two are a JSON header with Markdown below it, from `fenced.rs`. A resource is JSON only.
- `journal.rs`: `journal.jsonl`, which only grows, and `untold_news`.
- `room_file.rs`: `room.json`. The conversation with an agent is written by `conversation_fields.rs`, here and in `task_file.rs`.
- `reserved_resources.rs`: what a person holds on a board.
- `knowledge.rs`: `knowledge/<role>/<topic>.md`.
- `evidence.rs`: `tasks/<id>/<role>/<name>`.
- `board_folder.rs` creates the folder `.agent-clockwork/`, and `ignored.rs` keeps it out of the project.
- `board_history.rs` keeps the board on a branch of its own, and `push_guard.rs` keeps it there.

**Settings**

- `settings.rs`, `folder_settings.rs`, `role_setups.rs`, `machine_settings.rs`, `settings_record.rs` and `settings_overview.rs` read through `settings_file.rs`: `settings.toml` of the machine and of the board.

**The motor and the machine**

- `machine.rs`: `in-use.json`, which all projects share, and the lock on it.
- `motor.rs`: `MotorLock`, the start in the background, the signal to stop, the path of the log.
- `delivery_log.rs`: `motor/told.json`, `motor/refused.json` and `saying.lock`.
- `recorded_failure.rs`: a failure and its remedy as JSON, for `delivery_log.rs`, `motor.rs` and `board_history.rs`.

**Agents and hosts**

- `launcher.rs` puts an agent to work, on a host.
- `host.rs`: the trait `Host`, a place where agents run. Each has one module: `host/herdr_core.rs` for the terminals of `hc`, and `host/process.rs` for tests. To add one, write its module, and name it in `ALL`.
- `providers.rs`: the trait `ProviderAdapter`, with all that an agent program has to answer for. Each program has one module: `providers/claude.rs`, `providers/agy.rs` and `providers/opencode.rs`. To add one, write its module, and name it in `Provider` and in `adapter_of`.
- `running_agents.rs` finds and ends agent programs by the marks they were started with.
- `hooks.rs` writes the hooks into the files of a project. `hook_format.rs` is how a program can keep them, and `hook_call.rs` what it sends through them.
- `notice.rs`: the notice on the desktop of the person.
- `brief_command.rs` runs a command that ends soon, such as `git`, and stops waiting after a limit.

**Git and the system**

- `git.rs`, `worktrees.rs`, `git_line.rs`, `shell.rs`, `path_kind.rs`.

**What is built in**

- `assets.rs` holds `assets/` (`include_dir!`), for `roles.rs`, `skills.rs`, `prompts.rs` and `documents.rs`. `assets/plugins/opencode` is the plugin that calls `cwk hook` in OpenCode.
- `role_offers.rs`: roles in a folder, or in a repository that is copied for it.
- `version.rs`, `random.rs`, `environment.rs`.

---

## 6. Asking the source instead of reading this

This map goes stale like any document. Re-check crate dependencies and module sizes directly from the source:

```sh
cargo tree -p cwk-cli --depth 2 --no-dedupe
rg '^use cwk_' crates/*/src/
wc -l crates/*/src/*.rs | sort -n
```
