[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Reference

# Commands

This page says what each command is for. To see its options, type `cwk <command> --help`.

```sh
cwk                     # all commands
cwk task new --help     # one command with its options
cwk --version
```

## Set up

- `cwk init`: Create a board in this folder. You can safely run it again, because it keeps your tasks: to restore a [deleted board](../guides/board-in-git.md), or after moving the project. Do it on your main branch: where there are no settings yet, work will start from the branch you are on. `--prefix` sets how task names begin, and `--remote` where the board can be pushed. You can change both later in the same way.
- `cwk settings show`: Show the settings in effect, and which file each one comes from.
- `cwk settings example`: Print every setting with its default.
- `cwk agent list`: Show which agent program each role uses, and which programs are missing.

## See what is going on

- `cwk board`: Show what is waiting for you, what is in progress and what is holding it up. `--watch` keeps it on the screen. `--finished`, `--abandoned` and `--all` show older work.
- `cwk task show`: Show one task in full.
- `cwk task diff`: Show what a task changed. `--files` prints only the file names.
- `cwk task prompt`: Print what an agent is told for a task.

## Decide

- `cwk answer`: Go through all open questions and finished work.
- `cwk task answer`: Answer one question. For a merge, use `--yes` or `--no`.
- `cwk task accept`: Accept finished work.
- `cwk task send-back`: Send finished work back, with a reason.

## Plan

- `cwk room`: Talk to the architect. `--id ID` opens the terminal of the agent on a task instead.
- `cwk task new`: Create a task.
- `cwk task edit`: Change the brief or the needs of a task that no agent has started.
- `cwk task priority`: Change the priority of a task.
- `cwk task branch`: Set or rename the branch of a task.
- `cwk task halt`: Pause a task, with a reason.
- `cwk task lift`: Resume a paused task.
- `cwk task abandon`: Give up a task, with a reason.

## Proposals

[Decide on proposals](../guides/decide-on-proposals.md) explains how they work.

- `cwk proposal new`: File a proposal.
- `cwk proposal list`: List the proposals.
- `cwk proposal show`: Show one proposal.
- `cwk proposal take`: Turn a proposal into a task.
- `cwk proposal reject`: Reject a proposal, with a reason.

## Run

> [!IMPORTANT]
> `cwk motor start`, `cwk motor once`, `cwk task start` and `cwk room` start real agents on your account.

- `cwk motor start`: Start the [motor](../concepts/motor.md) in the background.
- `cwk motor status`: Show whether the motor is running.
- `cwk motor stop`: Stop the motor. Agents that are working carry on.
- `cwk motor next`: Show what would start now, without starting it.
- `cwk motor once`: Run a single round by hand.
- `cwk task start`: Start a single task by hand.

## Resources

[Slots and resources](../concepts/slots-and-resources.md) explains what they are.

- `cwk resource list`: List the resources, and who is using them.
- `cwk resource declare`: Add a resource to this board.
- `cwk resource undeclare`: Remove a resource from this board.
- `cwk resource hold`: Reserve a resource for yourself.
- `cwk resource release`: Give it back.

## Roles and knowledge

- `cwk role list`: List the roles.
- `cwk role check`: Check whether a role is usable.
- `cwk role prompt`: Print what an agent in a role is told.
- `cwk role install`: [Install roles](../guides/install-roles.md) from a folder or a repository.
- `cwk knowledge list`: List the [knowledge](../concepts/knowledge.md) of the roles.
- `cwk knowledge show`: Show one note.
- `cwk knowledge write`: Write a note. Say which role it is for: `cwk knowledge write --role ROLE`.

## Mostly used by agents

- `cwk task checkpoint`: Commit a step of the work and record it on the task.
- `cwk task attach`: Store a file with the task, unchanged: a log, a trace, a capture.
- `cwk task ask`: Ask a question about the task.
- `cwk task hand-off`: Deliver what was promised, with a report.
- `cwk hook started`: Called by the agent programs, not typed by hand.
- `cwk hook before-command`: Called by the agent programs, not typed by hand.

## Rules for all commands

**Which board.** The board is `.agent-clockwork` in the current folder. If there is none, `CWK_BOARD` names it. `cwk --board PATH` overrides both.

**Which task.** You can leave out `--id` if `CWK_TASK_ID` is set, as it is in an agent's terminal.

**Who is acting.** You count as a person, unless `CWK_ROLE` marks the terminal as an agent's. Use `--as ROLE` to act in a role. Commands that do the same for every role, and those that only a person may run, refuse `--as`. Knowledge does depend on the role: each role sees its own. You and roles that plan can see the knowledge of every role, with `--role`.

**Long texts.** Write `-` instead of a text to read it from a pipe. Only one option per command can do this:

```sh
cwk task new "Open the door" --role developer --branch feat/door --brief - < brief.md
```

This works for `--brief`, `--report`, `--despite`, `--text`, `--reason`, `--why` and `--message`, and for the text of `cwk knowledge write`.

**Exit code.**

| Code | Meaning |
| :--- | :--- |
| 0 | Success |
| 1 | Refused or failed, or something could not be read |
| 2 | Mistyped. The closest command or option is suggested |

## Plain text for agents

Agents type `cwk ipc` before a command. The output is plain text, without frames or colours, with one fact per line:

```console
$ cwk ipc board
motor: not running, so no task starts by itself. The person starts it

in work:
- doo-0001 developer, ready, branch feat/door: Open the door
```

`cwk ipc` on its own lists the commands for the agent's role. A few of the planner's that only read, such as `cwk ipc board`, answer every role. Those left to a person, such as `cwk init` or `cwk motor start`, are refused there. An agent that types a command without `ipc` gets the answer for a person, but what is refused then names its skills. You can use `cwk ipc` in your own scripts, but its format may change.
