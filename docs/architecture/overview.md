[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Architecture

# Overview of the code

Agent Clockwork is written in Rust, as a workspace of six crates. It builds one program, `cwk`. There is no server and no database: each command reads files, does one thing and ends. The motor is the same program in a loop.

## The layers

```mermaid
flowchart TD
    cli["cli<br>what was typed"] --> application["application<br>what a command asks and changes"]
    cli --> presenters["presenters<br>how an answer looks"]
    cli --> domain
    application --> operations["operations<br>what an act changes, or why it is refused"]
    application --> adapters["adapters<br>files, git, hc, agent programs, assets"]
    application --> domain["domain<br>tasks, contracts, rules"]
    operations --> domain
    adapters --> domain
    presenters --> domain
```

An arrow means *may use*. The `Cargo.toml` of each crate lists what it uses, so the compiler rejects everything else. `domain` knows no file, no git and no clock. `cli` cannot reach `adapters`, so a command can change a board only through `application`.

The texts for agents are in `assets/` and are built into `adapters`.

## How a change is made

`cwk task accept` and every other command that changes a board follow the same steps:

1. **Read** the board from its files.
2. **Decide.** One function in `operations` returns the change, or the refusal. It writes nothing.
3. **Save**, unless the board has changed since it was read. In that case the command is refused, and you can type it again. If something outside has already happened, such as an agent starting or a commit, `cwk` reads the board again and repeats the change itself, so that it is recorded.
4. **Record** what happened in the journal, and commit the board on its branch.
5. **Follow up**: end finished agents, inform the ones affected, and remove folders.

`crates/application/src/actions.rs` shows this from start to finish.

## The main rules of the code

1. **A check belongs in the operation, not in the command.** There is only one place where something can be refused, so there is no way around it.
2. **Types, not strings.** A state with several kinds is an `enum`. When a new kind is added, the code does not compile until every place handles it.
3. **A question changes nothing.** Asking whether a task may start does not start it, stop it or write anything.
4. **Entrances are thin.** A command reads what was typed, calls one operation and prints the result. It decides nothing.
5. **The program states the fact, the skill explains the rule.** A refusal says what is wrong and names the skill or the command that helps.

[`AGENTS.md`](../../AGENTS.md) has the complete set.

## Where to start reading

All paths are in `crates/`:

| File | What it shows |
| :--- | :--- |
| `cli/src/main.rs` | The entry point |
| `cli/src/commands.rs` | All commands and options |
| `application/src/actions.rs` | How a change is made |
| `application/src/aftermath.rs` | What happens after a change |
| `domain/src/task.rs`, `task_change.rs` | A task, and how it changes |
| `domain/src/start_plan.rs` | Which task starts next |
| `application/src/round.rs`, `motor.rs` | One round of the motor, and the loop around it |

## Next

- [The domain language](domain-language.md) before you name anything.
- [What calls what](what-calls-what.md) to find a module.
- [Tests and checks](tests.md) before you hand a change over.
