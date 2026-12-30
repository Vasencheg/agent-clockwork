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
- Each setting that a role leaves out is taken from `[default]`. So if `[default]` has a `model` and a role uses a different `agent`, give that role its own `model`: one vendor's model names mean nothing to another. If a role with `opencode` gets a model that is not written as `provider/model`, no agent starts until you correct it, whatever its role.

To see the result, and whether any program is missing:

```sh
cwk agent list
```

A change takes effect the next time an agent starts. A conversation cannot move to a different program, so the new agent starts from what is on the board.

## Results

A clockwork does not make its cogs any better. `cwk` passes the work on, has it checked, and calls you when a decision is yours. How good the plan, the code and the review are depends on the models you choose. The same goal can turn out differently with each of them, and from one run to the next.

A weak model may split a goal badly, miss a fault in a review or forget to hand its work over. `cwk` notices some of this: work that was not handed over, or a check that did not pass. It cannot tell whether work that passed is good. If a role disappoints you often, give it a stronger model.
