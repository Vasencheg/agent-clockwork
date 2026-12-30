[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Reference

# Settings

Settings are written in TOML files. Two commands help you with them:

- `cwk settings show` prints the settings in effect and the file each one comes from. Resources are not included; see `cwk resource list`.
- `cwk settings example` prints a commented file with every setting, to copy from.

## The two files

- `~/.config/agent-clockwork/settings.toml` applies to all projects on this machine.
- `.agent-clockwork/settings.toml` applies to one project, and overrides the first file.

Neither file is required. `cwk init` creates the second one, with the main branch and the prefix for task names. It is not kept in git.

If a file contains an unknown setting, every command that needs that section refuses to run. The motor checks most of the settings when it starts, and refuses if one is wrong. A mistake under `[machine]` or `[resources]` is found only while it runs: no task starts then, and its log says why.

## In either file

### `[default]`

The agent for every role.

- `agent`: The program: `claude`, `agy` or `opencode`. See [Agent programs](agent-programs.md). Default: `"claude"`.
- `model`: Its model. Not set by default, so the program chooses. For `opencode` it is written as `provider/model`.
- `effort`: `low`, `medium`, `high`, `xhigh` or `max`. Not set by default. Some models of `opencode` have none: leave it out for them.

### `[roles.<role>]`

The agent for one role. Anything you leave out is taken from `[default]`.

- `agent`: As above.
- `model`: As above.
- `effort`: As above.

### `[host]`

- `use`: Where agents run: in terminals of `hc`. Default: `"herdr-core"`.

### `[isolation]`

- `use`: `shared` gives all agents one folder. `worktree` gives [each branch its own](../guides/separate-folders.md). Default: `"shared"`.

### `[worktree]`

- `place`: Where those folders are created. Default: `".agent-clockwork/trees"`.
- `prefix`: The name of the shared folder, and the start of the names of folders outside the project. By default the project name followed by `_cwk`.
- `max_folders`: The maximum number of folders, with `worktree`. Default: `2`.
- `trust`: If `true`, `agy` does not ask whether to trust these folders, provided it already trusts the project. Default: `false`.

### `[motor]`

- `every`: Seconds between two rounds, at least 1. Default: `5`.

### `[notify]`

- `command`: The command that shows you a [notification](../guides/notifications.md), as a list of words. `[]` turns notifications off. By default `notify-send` is used.

## Only for the machine

### `[machine]`

- `slots`: The maximum number of tasks that run at once, across all projects. Not set by default, which means no limit.

### `[resources.<name>]`

A resource that [all projects share](../guides/share-a-bench.md).

- `capacity`: How many tasks can use it at once. Default: `1`.
- `description`: What it is and how to reach it, for the agent. Empty by default.

## Only for the project

### `[git]`

- `base`: The branch that work starts from. Set by `cwk init`.
- `delete_empty_branches`: If `true`, a branch that `cwk` created is deleted once all work on it is accepted or abandoned, provided it has no commits of its own. Default: `false`.

### `[tasks]`

- `prefix`: How the names of new tasks begin. Set by `cwk init`.
