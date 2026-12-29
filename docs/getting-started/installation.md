[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Getting started

# Installation

## What you need

- **Linux.** macOS and Windows have not been tested.
- **git.** Your project must be a git repository.
- **Rust with `cargo`**, version 1.89 or later, to build the program.
- **An agent program**, installed and signed in. The default is `claude` ([Claude Code](https://code.claude.com/docs/en/setup)). `agy` ([Antigravity CLI](https://antigravity.google/docs/cli)) works too. [Agent programs](../reference/agent-programs.md) explains how they differ, and which others you can try.
- **`hc`** from [herdr-core](https://herdr.dev/core/). It gives each agent a terminal that you can open.
- **`notify-send`**, if you want desktop notifications. You can use [another program](../guides/notifications.md) instead.

## Know this first

> [!WARNING]
> Agents can run any command that you can run, without asking you first.

Agents work unattended, so nobody is there to approve each step. That is why `cwk` starts them with [permission prompts turned off](../reference/agent-programs.md#programs).

`cwk` blocks `claude` and `agy` from git commands that their role does not allow, such as `git push`. This prevents mistakes, but it is not a sandbox. If there is anything on your machine that an agent must not reach, [run the agents in a container](../guides/agents-in-a-container.md).

## Build and install

In a clone of this repository:

```sh
cargo build --release
install -m 755 target/release/cwk ~/.local/bin/cwk
cwk --version
```

Make sure `~/.local/bin` is on your `PATH`. Agents call `cwk` by name, so it must be on their `PATH` too.

`cwk` is a single file with its roles, skills, prompts and documents built in. The first command that needs them unpacks them into [a folder on your machine](../reference/files.md#the-machine), because agents open them by path.

To install a new version or to uninstall, see [Update or remove it](../guides/remove.md).

## Next

[Your first goal](first-goal.md).
