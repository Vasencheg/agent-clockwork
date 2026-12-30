[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Getting started

# Installation

## What you need

- **Linux** on an `x86_64` or `aarch64` processor. macOS and Windows have not been tested.
- **git**, with your name and e-mail set. Your project must be a git repository.
- **An agent program**, installed and signed in. The default is `claude` ([Claude Code](https://code.claude.com/docs/en/setup)). `opencode` ([OpenCode](https://opencode.ai/docs)) and `agy` ([Antigravity CLI](https://antigravity.google/docs/cli)) work too. OpenCode also has [free models](https://opencode.ai/docs/zen/). [Agent programs](../reference/agent-programs.md) explains how they differ.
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

## Set up your agent program

Agents commit their work, so git has to know your name. If `git config user.name` or `git config user.email` prints nothing, set it:

```sh
git config --global user.name "Your Name"
git config --global user.email "you@example.com"
```

Then follow the steps for the program you use. One is enough. Do them wherever agents will run: if that is a container, inside it. Your settings go into `~/.config/agent-clockwork/settings.toml` for all projects. The file does not exist until you create it.

### Claude Code

1. Run `claude` in the folder of your project, and sign in.
2. Agree when it asks whether you trust the folder. Otherwise the first agent waits at that question.

It is the default, so it needs no settings.

### OpenCode

1. Run `opencode`. Type `/connect` to connect a model provider, and leave.
2. `opencode models` lists the names of the models. Put one into your settings:

   ```toml
   [default]
   agent = "opencode"
   model = "provider/model"
   ```

### Antigravity CLI

1. Run `agy` in the folder of your project, and sign in.
2. Agree when it asks whether you trust the folder.
3. Put this into your settings. With `trust`, it does not ask again for each folder in which agents work:

   ```toml
   [default]
   agent = "agy"

   [worktree]
   trust = true
   ```

`agy models` lists the names for `model`. You can leave `model` out.

### Check it

`cwk agent list` shows which program and model each role uses, and what is not installed. It needs a board, so type it after `cwk init`. It does not check whether you are signed in, or whether the model exists.

To mix programs, or to give a role a model of its own, see [Choose agents and models](../guides/choose-agents.md).

## Next

[Your first goal](first-goal.md).
