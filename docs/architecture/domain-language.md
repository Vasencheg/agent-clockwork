[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Architecture

# The domain language

One word for one thing. The word is the same in the code, in a message, in a skill and on the board. If you need a word that is not here, the program does not have that thing yet.

**Agent Clockwork** is the name of the product, and `cwk` its command. A person who does not type at that moment reads the full name: in a notice on the desktop, in the first line of the help, in the licence.

## The words

### Work

| Word | What it is | What it is not |
| :--- | :--- | :--- |
| **task** | One piece of work that one role promises to do | A step, or one attempt |
| **title** | What a task is called, in one line | Its ID |
| **brief** | What the agent on a task is told to do. When work comes back, the reason is added at the end | A record of what happened: that is the journal |
| **goal** | A task with other tasks beneath it. Nothing declares it: the first task beneath makes it one. It has stages like any task, but it takes no slot and no resource | A type that is chosen |
| **leaf** | A task with nothing beneath it. Agents work on leaves only | |
| **stage** | How far the author is: `new`, `in-progress`, `fixed`, `closed`, `abandoned` | Whether the task can start, or was stopped |
| **priority** | How soon a person or a planner wants the task: `urgent`, `high`, `normal`, `low` | Something the engine works out |
| **hand over** | To say that a task is finished, with its report and what it promised. The stage becomes `fixed` | Acceptance |
| **report** | What the author did and how they checked it, written at the handover | |
| **accept** | To agree that finished work is what was wanted. The stage becomes `closed` | |
| **send back** | To return finished work with a reason. A leaf becomes `new` and a goal `in-progress`, and what was delivered counts no more | A new task |
| **abandon** | To give a task up for good, with a reason | A stop, which waits for a decision |
| **checkpoint** | A commit that is recorded on a task, with a line that says what was done | A handover |
| **evidence** | A file kept with a task: a log, a trace, a capture | A contract |
| **proposal** | Work that a role suggests and that no one owes yet. It becomes a task, or it is rejected with a reason | A task, or a question |

### What a task gives and needs

| Word | What it is | What it is not |
| :--- | :--- | :--- |
| **contract** | One named result that a task promises, with its type | |
| **gives** | The contracts that a task promises. In a task file: `provides` | |
| **needs** | The contracts that a task waits for, each with the task that promises it. In a task file: `requires` | A list of tasks |
| **delivered** | A contract that has a value, and says where the value came from | |
| **provenance** | Where a value came from: from code, with its commit; by hand; or from outside | |
| **verdict** | The result of a check or a review: `pass` or `fail` | |

### What holds work up

| Word | What it is | What it is not |
| :--- | :--- | :--- |
| **waiting** | A task needs something that is not delivered yet, or a check that it needs has failed | A stage |
| **stranded** | A task waits for something that will never come, because the work that promised it was abandoned | |
| **stopped** | The work was halted, with a kind and a reason: `escalation` needs a decision, `environment` means that the machine fails | A stage, or waiting |
| **out of date** | A task was built on something that has changed since | |
| **question** | What a task wants to know, and from whom: a role or the person. A task has one at a time | A stage |
| **call** | Someone has to act, or the work does not go on. It goes to a planner, to the room or to the person | A question: that is one reason for a call |

### Who does it

| Word | What it is | What it is not |
| :--- | :--- | :--- |
| **role** | What an agent is there for: its skills, its documents, what it may do with git, and whether it plans | The agent |
| **to install a role** | To copy a role from a folder or a repository onto the board. Only the person does it, and from then on it is a role of that board. What is found there is a `RoleOffer` | To name a place where roles are read from |
| **planner** | A role that decides what work there is, or an agent in such a role | |
| **agent** | One running program in one role, on one task or in the room | |
| **person** | The user of the program. No role binds them | |
| **actor** | Who does something: an agent in its role, or a person | |
| **room** | The terminal where the person and a planner talk. A board has one, and it belongs to one role | A record of the talk: what was decided is kept in tasks and notes |
| **note** | What a role has to know for its later tasks: it found it out, or a planner or the person wrote it down for it. All notes of a role are its **knowledge** | |

### What work takes

| Word | What it is | What it is not |
| :--- | :--- | :--- |
| **slot** | The place that one running agent takes. There is a limit for a motor and one for the machine | A resource |
| **resource** | Something there is only a few of, such as a bench or a licence. It is declared with its number | |
| **takes** | The resources that a task has while it is worked on | |
| **machine** | The computer, and what all projects on it share | |
| **claim** | What a task holds on the machine, written down for the other projects | |
| **branch** | The git branch of a task. A task without one has the branch of the task above | |
| **main branch** | The branch that work starts from and is merged into. In the code and in the settings: `base` | |
| **folder** | Where agents work: one that all share, or one for each branch. In git it is a worktree | The project folder, which is the person's |

### The program

| Word | What it is | What it is not |
| :--- | :--- | :--- |
| **engine** | The whole program | |
| **board** | All tasks of a project, and the folder that keeps them | A database |
| **motor** | The loop that starts work. A board has one at most | The engine |
| **round** | One pass of the motor over the board | |
| **journal** | What happened on a board, in the order in which it happened | |
| **host** | What runs the agents: `hc`, or plain processes | The machine |
| **skill** | A text that tells an agent how to do one thing. A **flow** is the skill that gives the order of the work | |
| **document** | A text with exact rules that a role opens when it needs them. A board can add its own. Only skills and documents of the engine have names that begin with `cwk-` | |

### Words we do not use

- `port`: it is a contract
- `blocked-by`: a task names the contracts that it needs, not other tasks
- `blocked`: it is stopped or it waits, and different people can help
- `subtask`, `epic`, `story`, `card`: it is a task
- `container`: it is a goal
- `done`: `fixed` is handed over and `closed` is accepted
- `receipt`: it is a report
- `need-interaction`: it is a task with a question
- `worker`, `specialist`: it is an agent
- `motor`: not for the whole engine

---

## The types

All names below are in `crates/domain/src/`, unless another crate is named.

### Kept things

A `Board` is all tasks of a project together. It is read anew for each command, and a question about more than one task is asked of it.

Each of these is saved as a whole. What is inside changes together or not at all.

| Type | Identity | What it holds |
| :--- | :--- | :--- |
| `Task` | its ID | Stage, contracts, question, stop, checkpoints. Nothing changes a contract or a question except through its task |
| `Proposal` | its ID | The suggestion, who made it and on which task, and what became of it |
| `Resource` | its ID | How many there are, and how to reach it. Not who holds it |
| `Room` | its ID | Its role, and its last conversation |
| `Role` | its name | Read from a file. The engine copies such a file when a role is installed, and never changes one. A `RoleSource` says whose it is: the board's or the engine's. That of the board counts where both have the name. A `RoleCheck` says what is wrong with the file |

A `Change` says which tasks, proposals and resources are new, and the `Store` in the adapters saves them together. The room has a file of its own.

### Values

A value has no identity. To change it is to replace it.

| Type | What it is |
| :--- | :--- |
| `TaskId`, `ProposalId`, `ResourceId`, `RoomId`, `RoleName`, `ContractName`, `BranchName`, `SkillName`, `DocumentName`, `PromptName`, `TopicName`, `ModelName`, `TaskPrefix` | Names. Each has a type, so that none can stand in the place of another |
| `Contract`, `ContractType`, `Scalar` | One promise and its type: `string`, `int`, `bool`, `file`, `dir`, `url`, `json`, `verdict`, or a list of one of them except `verdict`. There is none for "anything": it would promise nothing |
| `ContractRef` | A contract of a certain task: `doo-1a2b.driver` |
| `Delivery`, `Provenance` | A value that was delivered, and where it came from. From code there is always a commit |
| `Handover` | What is said at the handover |
| `BuiltOn` | What a task was given when it was worked on. This is how one that is out of date is found |
| `Stage`, `Priority`, `TaskKind` | Closed lists of words. The kind is for the reader, and no rule asks for it |
| `Halt`, `HaltKind` | Why the work is stopped |
| `Question`, `Answer`, `Audience` | What is asked, of whom, and what was answered |
| `MergeRequest`, `Merge` | What the person agrees to: one commit of a branch, into the main one. And a merge that a command is about to make |
| `Step` | A checkpoint: what was done, and its commit |
| `Conversation`, `Session` | Where an agent can go on, and how it is started there |
| `Provider`, `Effort`, `Setup` | Which agent program a role gets, with which model, and how hard it thinks |
| `GitAction` | What a role needs permission for: `commit`, `push`, `pull`, `merge`, `rebase`, `reset`, `stash`, `branch -d`, `branch -D` |
| `Actor` | An agent in its role, or a person |
| `Note`, `Document` | A text that a role has written, and one of the engine or of a board that roles open |
| `Claim`, `ExternalUsage` | What a task holds on the machine, and what all others there hold |
| `Failure`, `Remedy` | What is wrong, and what can be done about it. All errors of the engine have this type |
| `Event` | What happened |

### Answers

Each of them is worked out when it is asked for and changes nothing.

| Question | Asked of the board | Answer |
| :--- | :--- | :--- |
| Can this task start? | `readiness` | `Readiness`: stopped, asked, unpromised, stranded, waiting or ready |
| How does it stand? | `status` | `TaskStatus`: the one most pressing thing |
| Does its branch hold it up? | `files_from_other_branches` | `BranchBlocker`, made in `BranchChecker` of the application crate, which asks git |
| Which tasks start now? | | `StartPlan`, made from `StartConditions`, with a `ResourceWait` or a `WorktreeWait` for what does not |
| Who comes first? | `queue_of` | `QueueEntry`: a task, and the one whose place it has |
| In which order is it shown? | `in_work_order` | The tasks, each after those it needs |
| Who has a resource, and what is free? | `holders`, `free_capacity` | `Holder`, and a number |
| Can this be handed over or accepted? | `unproduced_contracts`, `acceptance_blocker`, `failed_checks` | `UnproducedContracts`, `UnacceptedProducers`, and `Acceptance` from the operations crate |
| Which paused tasks keep their slot? | `paused` | `PausedTask` with a `HoldReason` |
| Who has to act? | `pending` of `CallSources` | `Call` with a `CallReason` and a `Recipient` |
| Which calls are new? | | `ToldCalls` and `PreviousCalls`: each is told once, after it was true for two rounds |
| Where can a branch be worked on? | | `WorktreePool` gives a `WorktreePlace`; an `OccupiedWorktree` names the tasks that keep it |
| How is a folder now? | | `FolderState`: its branch, and what is not committed |
| How is an agent now? | | `AgentStatus`, with a `BlockReason` where it stands at a dialog |
| What is shown of old work? | | `BoardFilter` asks, `Archive` answers |
| What does a setting say? | | `CurrentSetting`, and the `SettingSource` where it was set |

`AgentStatus` has a word of its own for each way of not knowing: `NotStarted`, `Unreported`, `Untracked` and `Unreachable`. A silent agent is never taken for one that works.

## Stored or computed

What an actor decided is stored. What follows from the board is computed each time, because a stored copy goes out of date.

| Stored | Computed |
| :--- | :--- |
| Stage, stop, question, priority | Whether a task waits, is stranded or is ready |
| Contracts and what was delivered | Whether something is out of date |
| The parent of a task | Whether a task is a goal, and what is beneath it |
| The branch, where it is named | The branch of all tasks beneath |
| How many of a resource there are | Who holds it, and how many are free |
| Who created a task, and how often it has asked the person | |
| What a task was given when it began | |
| The commit of a checkpoint | |
| Proposals, notes, and the room | |
| Which starts failed | |
| The conversation, how often an agent was lost, how often work came back | |
| Which calls were told | Which calls there are |
| | Whether an agent is alive: the host is asked |

One thing is stored that could be computed: a `Claim`. Another project cannot see from the files of a board whether an agent there still works. So each board writes down what its tasks hold, and each round of its motor replaces it.

## What is always true

**In a task**

- `fixed` comes only after `in-progress`, and `closed` only after `fixed`.
- No role accepts its own work, also not with a goal above it.
- What is `fixed` has delivered all that it promised, and has a report.
- A delivered value says where it came from.
- Work that is sent back delivers nothing any more, and a yes to its merge does not count any more. All of it changes in one write.
- Nothing is handed over while a changed file is not committed.
- The person is asked at most twice on one task. After that a planner is asked, and where there is none the question is refused.
- A question is asked only on work that is not finished, and nothing is handed over while its question has no answer.
- A stop does not change the stage. A question does not either. When the stop is lifted or the question answered, a task in progress goes back to `new`, and a goal stays as it is.
- A name of a contract is there once in a task.
- What a task asks for changes only before an agent has begun it.

**Between tasks**

- A goal begins with the first task that is begun beneath it.
- A goal is not handed over while work beneath it, at any depth, is unfinished or out of date, or a proposal there is open. If a check there failed, it needs a reason.
- Nothing is accepted that is out of date, or built on work that is not accepted.
- No task has the main branch as its own.
- What a goal promises is delivered by the work beneath it.
- Work that was given up delivers nothing, also if it had been handed over.
- Accepting a goal accepts each finished task beneath it, one by one and by the same rules.
- A failed check stops what needs it, until a planner or the person accepts it with a reason.
- After three returns, or three lost agents, the next one stops the task for the person.

**In the knowledge**

- An agent reads and writes the notes of its own role. A planner may do both for every role.
- A note belongs to a role that exists when it is written.

**On the machine**

- Only a task that is worked on takes a slot, a resource or a folder. A paused task gives its slot back when its agent rests and its files are committed. It keeps its resources.
- One agent works in a folder at a time.
- No agent on a task is started in the project folder. Only the room opens there.
- Nothing gets into the main branch without a yes of the person to that very commit, as far as the hooks of the agent programs can see it.

## Events

An event says what has happened. It is written to the journal after the change was saved. If it is lost, the board is still right.

| About | Events |
| :--- | :--- |
| Contracts | `ContractDelivered`, `ContractWithdrawn` |
| Tasks | `TaskMoved`, `TaskHalted`, `TaskLifted`, `TaskEdited`, `PriorityChanged`, `StepTaken`, `EvidenceKept` |
| Questions | `QuestionAsked`, `QuestionAnswered` |
| Proposals | `ProposalFiled`, `ProposalResolved` |
| Agents | `AgentStarted`, `AgentCarriedOn`, `AgentLeftRunning`, `AgentNotTold`, `RoomEntered` |
| The motor | `MotorStarted`, `MotorStopped`, `CallTold` |
| Branches and folders | `BranchNamed`, `BranchDeleted`, `NewFilesTaken`, `FolderRemoved`, `FolderNotRemoved` |
| The rest | `NoteWritten`, `RoleInstalled`, `ResourceDeclared`, `ResourceUndeclared`, `FollowUpFailed` |

`AgentStarted` also says with which version of the engine and of each skill the agent began. A skill can change while a board is worked on, and this is the only place that tells.

## Outside of the domain

The domain reads no file, asks no git, knows no clock and starts nothing. The layers above do that and give it the values. So each rule can be tested with a few lines.

- **Programs of others.** The words of `hc` for its panes and sessions stay in one adapter. So do the options of `claude`, `agy` and `opencode`.
- **Agents.** The domain knows the role of a task and its stage. It does not know a process.
- **Starting.** The domain says what may start. The application crate starts it.

## The crates

What each crate holds and may use: [What calls what](what-calls-what.md#2-the-layers).

The compiler keeps these directions. `cwk-cli` cannot use the adapters, so no command can write to a board past the rules.

A module is named after its subject and holds all about it. Where the application crate needs a text from above, it asks through a trait: `InstructionWriter` and `MessageWriter`.
