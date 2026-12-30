[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Choose agents and models

Planning a job takes more thought than doing a well-described part of it. So let your strongest model plan and review, and let a cheaper one build. They do not even have to come from the same vendor, because they work together through the board.

By default, every role uses `claude` with its own default model. Change this for all projects in `~/.config/agent-clockwork/settings.toml`, or for one project in `.agent-clockwork/settings.toml`:

```toml
[default]
agent = "agy"          # for everybody else

[roles.architect]
agent = "claude"
model = "opus"
effort = "high"

[roles.reviewer]
agent = "claude"
```

- `agent` is `claude`, `opencode` or `agy`. For how they differ, see [Agent programs](../reference/agent-programs.md).
- `model` is passed on exactly as written. `cwk` does not check that it exists. Without it, each program uses its own default. For `opencode` it has the form `provider/model`.
- `effort` is `low`, `medium`, `high`, `xhigh` or `max`. Some models of `opencode` have none. Leave it out for them, or the agent stops with "Variant unavailable".
- Each setting that a role leaves out is taken from `[default]`. So if `[default]` has a `model` and a role uses a different `agent`, give that role its own `model`: one vendor's model names mean nothing to another.

To see the result, and whether any program is missing:

```sh
cwk agent list
```

A change takes effect the next time an agent starts. A conversation cannot move to a different program, so the new agent starts from what is on the board.

## Start without a subscription

OpenCode offers some models for free, for a limited time and up to a daily limit. [Install it](https://opencode.ai/docs), run `opencode models` to see which it has now, and name one in `.agent-clockwork/settings.toml`:

```toml
[default]
agent = "opencode"
model = "opencode/nemotron-3.5-super-vl-free"
```

- When the limit of the day is reached, the agent stops and `cwk` calls you. Name another model, or go on the next day.
- Free is often paid for with data. Some of these models keep what you send and learn from it, and some are for trials only. Read [what each one does](https://opencode.ai/docs/zen/) before you give it code that is not public.
- Try it with a small goal first. A free model may do well on a single task and still be a poor architect.
