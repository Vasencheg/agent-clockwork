[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Reference

# Agent programs

## Programs

`cwk` works with three agent programs. All three do the same with it.

| What works | `claude` | `opencode` | `agy` |
| :--- | :---: | :---: | :---: |
| Gets the skills of `cwk` | ✓ | ✓ | ✓ |
| Continues its earlier conversation | ✓ | ✓ | ✓ |
| Checks each shell command with `cwk` | ✓ | ✓ | ✓ |
| Learns about a stop while working | ✓ | ✓ | ✓ |
| Supports `effort` | ✓ | ✓ | ✓ |
| Tried with version | 2.1.358 | 2.7.0 | 1.6.6 |

The terminals were those of `hc` 0.1.23. Other versions may work as well. We have not tried them.

When a program **checks each shell command**, `cwk` can block git commands that the role does not allow, merges you have not approved, and work on a task that was stopped. The check reads only the command line. It prevents mistakes, but a program can get around it, so it does not protect your machine from an agent. For that, see [Run agents in a container](../guides/agents-in-a-container.md).

Where the check cannot be made, the answer is no. An agent is not started if `cwk` cannot write its hooks, for example because the settings file of the program is damaged. And if `cwk` cannot read a command from what the program sends, the command does not run.

To choose a program for each role, see [Choose agents and models](../guides/choose-agents.md).

### Claude Code (Anthropic)

The default. Its command is `claude`.

To use it, [install Claude Code](https://code.claude.com/docs/en/setup) and sign in with a paid Claude plan or a Claude Console account. It also works through a cloud provider such as Amazon Bedrock. Anthropic's [legal terms](https://code.claude.com/docs/en/legal-and-compliance) apply.

`cwk` starts it like this:

- `--dangerously-skip-permissions` turns off its permission prompts, because nobody is there to answer them.
- `--disallowed-tools` takes away its own question dialog, except in the room. An agent on a task asks on the board, where you are told about it.
- `--plugin-dir` gives it the skills of `cwk`. They arrive as a plugin, so in Claude Code their names begin with `cwk:`, as in `cwk:cwk-task-ask`.

### OpenCode (open source)

Its command is `opencode`.

To use it, [install OpenCode](https://opencode.ai/docs) version 2.7 or later and connect it to a model provider, or use one of its [free models](https://opencode.ai/docs/zen/). It is published under the [MIT licence](https://github.com/anomalyco/opencode/blob/dev/LICENSE).

`cwk` starts it like this:

- `--auto` turns off its permission prompts.
- `--standalone` gives it a server of its own. The one that OpenCode shares between windows would not know which task the agent is on.
- `OPENCODE_CONFIG_CONTENT` gives it the skills of `cwk`, a plugin that asks `cwk` before each shell command, and the model. Except in the room, they also take away its own question dialog: an agent on a task asks on the board. They are added to your settings files of OpenCode. A value that you have given this variable yourself is replaced.

What is different from the others:

- Write its `model` as `provider/model`, as in `openrouter/qwen/qwen4-35b-a3b`. `opencode models` lists them. Without a `model`, it is the one in your settings of OpenCode, or one that OpenCode chooses. See which one that is before you leave it out.
- `effort` is a variant of a model there, and some models have none. Leave `effort` out for those.
- An agent cannot use the automations of OpenCode. They run shell commands later, without a check.
- Nothing is written into your project for it. An OpenCode that you start yourself, or that an agent starts, is not checked.

### Antigravity CLI (Google)

Its command is `agy`.

To use it, [install Antigravity CLI](https://antigravity.google/docs/cli) and sign in with a Google account or a Gemini API key. Google's [terms of service](https://antigravity.google/terms) apply.

`cwk` starts it like this:

- `--dangerously-skip-permissions` turns off its permission prompts.
- `--add-dir` gives it the skills of `cwk`.
- `--settings` tells it to trust the agents' folder, if you have set [`trust`](settings.md) and trust the project there.

### Accounts, costs and your code

These programs do not come with Agent Clockwork. Your agents run on your own accounts there, so their use counts towards your limits and your bill. Your code is sent to the model provider that you choose. Terms and prices change, so check the linked pages for the current ones.

## Terminals

Each agent runs in a terminal managed by `hc`, the command of [herdr-core](https://herdr.dev/core/), which is published under Apache-2.0. Through it, `cwk` can tell whether an agent is working, waiting or gone, and can send it messages. The terminal is named after the task. Open it with `cwk room --id ID`.
