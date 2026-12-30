[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Getting started

# Installation

## What you need

- **Linux** on an `x86_64` or `aarch64` processor. macOS and Windows have not been tested.
- **git.** Your project must be a git repository.
- **An agent program**, installed and signed in. The default is `claude` ([Claude Code](https://code.claude.com/docs/en/setup)). `opencode` ([OpenCode](https://opencode.ai/docs)) and `agy` ([Antigravity CLI](https://antigravity.google/docs/cli)) work too. With `opencode` you can [start without a subscription](../guides/choose-agents.md#start-without-a-subscription). [Agent programs](../reference/agent-programs.md) explains how they differ.
- **`hc`** from [herdr-core](https://herdr.dev/core/). It gives each agent a terminal that you can open.
- **`notify-send`**, if you want desktop notifications. You can use [another program](../guides/notifications.md) instead.

## Know this first

> [!WARNING]
> Agents can run any command that you can run, without asking you first.

Agents work unattended, so nobody is there to approve each step. That is why `cwk` starts them with [permission prompts turned off](../reference/agent-programs.md#programs).

`cwk` blocks git commands that the role of an agent does not allow, such as `git push`. This prevents mistakes, but it is not a sandbox. If there is anything on your machine that an agent must not reach, [run the agents in a container](../guides/agents-in-a-container.md).

## Install

Download the [latest release](https://github.com/Vasencheg/agent-clockwork/releases/latest), unpack it and copy the program to a folder on your `PATH`:

```sh
curl -fsSL https://github.com/Vasencheg/agent-clockwork/releases/latest/download/cwk-$(uname -m)-linux.tar.gz | tar -xz
install -D -m 755 cwk-$(uname -m)-linux/cwk ~/.local/bin/cwk
cwk --version
```

It needs no libraries of your system, so it runs on any distribution. `SHA256SUMS` in the release has the checksums.

To build it yourself, you need Rust 1.89 or later:

```sh
git clone https://github.com/Vasencheg/agent-clockwork.git
cd agent-clockwork
cargo build --release
install -D -m 755 target/release/cwk ~/.local/bin/cwk
```

If `cwk` is not found, add `~/.local/bin` to your `PATH`. Agents call `cwk` by name, so it must be on their `PATH` too.

`cwk` is a single file with its roles, skills, prompts and documents built in. The first command that needs them unpacks them into [a folder on your machine](../reference/files.md#the-machine), because agents open them by path.

To install a new version or to uninstall, see [Update or remove it](../guides/remove.md).

## Next

[Your first goal](first-goal.md).
