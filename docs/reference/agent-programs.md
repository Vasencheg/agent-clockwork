[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Reference

# Agent programs

## Programs

`cwk` works with three agent programs. Claude Code and Antigravity CLI are fully supported, OpenCode is experimental.

| What works | `claude` | `agy` | `opencode` |
| :--- | :---: | :---: | :---: |
| Gets the skills of `cwk` | ✓ | ✓ | ✓ |
| Continues its earlier conversation | ✓ | ✓ | – |
| Checks each shell command with `cwk` | ✓ | ✓ | – |
| Learns about a stop while working | ✓ | ✓ | – |
| Supports `effort` | ✓ | ✓ | – |

When a program **checks each shell command**, `cwk` can block git commands that the role does not allow, merges you have not approved, and work on a task that was stopped. The check reads only the command line. It prevents mistakes, but a program can get around it, so it does not protect your machine from an agent. For that, see [Run agents in a container](../guides/agents-in-a-container.md).

To choose a program for each role, see [Choose agents and models](../guides/choose-agents.md).

### Claude Code (Anthropic)

The default. Its command is `claude`.

To use it, [install Claude Code](https://code.claude.com/docs/en/setup) and sign in with a paid Claude plan or a Claude Console account. It also works through a cloud provider such as Amazon Bedrock. Anthropic's [legal terms](https://code.claude.com/docs/en/legal-and-compliance) apply.

`cwk` starts it like this:

- `--dangerously-skip-permissions` turns off its permission prompts, because nobody is there to answer them.
- `--plugin-dir` gives it the skills of `cwk`. They arrive as a plugin, so in Claude Code their names begin with `cwk:`, as in `cwk:cwk-task-ask`.

### Antigravity CLI (Google)

Its command is `agy`.

To use it, [install Antigravity CLI](https://antigravity.google/docs/cli) and sign in with a Google account or a Gemini API key. Google's [terms of service](https://antigravity.google/terms) apply.

`cwk` starts it like this:

- `--dangerously-skip-permissions` turns off its permission prompts.
- `--add-dir` gives it the skills of `cwk`.

### OpenCode (open source)

Its command is `opencode`.

> [!WARNING]
> Support for OpenCode is experimental. It starts and gets its skills, but nothing enforces the rules: they are only part of its prompt. Do not give it a role that merges, and check its work before you accept it.

To use it, [install OpenCode](https://opencode.ai/docs) and connect it to a model provider. It is published under the [MIT licence](https://github.com/anomalyco/opencode/blob/dev/LICENSE).

`cwk` starts it like this:

- `--auto` turns off its permission prompts.
- `OPENCODE_CONFIG_DIR` gives it the skills of `cwk`.

What is different from the other two:

- Every start is a new conversation, because `cwk` does not learn the name of the earlier one.
- It learns that its task was stopped only when its turn ends.
- `cwk` refuses to start it if `effort` is set.

The other pages describe `claude` and `agy`.

### Accounts, costs and your code

These programs do not come with Agent Clockwork. Your agents run on your own accounts there, so their use counts towards your limits and your bill. Your code is sent to the model provider that you choose. Terms and prices change, so check the linked pages for the current ones.

## Terminals

Each agent runs in a terminal managed by `hc`, the command of [herdr-core](https://herdr.dev/core/), which is published under Apache-2.0. Through it, `cwk` can tell whether an agent is working, waiting or gone, and can send it messages. The terminal is named after the task. Open it with `cwk room --id ID`.
