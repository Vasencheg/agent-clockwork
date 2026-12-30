[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Reference

# Files

## The board

The board is in `.agent-clockwork/` in your project. Git ignores this folder: `cwk init` adds it to `.git/info/exclude` and does not touch your `.gitignore`.

| Path | What it is | Edit it by hand? |
| :--- | :--- | :--- |
| `tasks/<id>.md` | One task: a JSON header followed by the brief | Use commands instead |
| `tasks/<id>/<role>/` | Files attached to the task | You can add files |
| `proposals/<id>.md` | One proposal | Use commands instead |
| `resources/<id>.md` | One resource of this board, in JSON | Use commands instead |
| `roles/<name>.md` | Roles of the project | Yes |
| `documents/<name>.md` | Your own documents for roles | Yes |
| `prompts/<name>.md` | Templates that replace those of `cwk`, by the names in [`assets/prompts/`](../../assets/prompts/) | Yes |
| `knowledge/<role>/<topic>.md` | The [knowledge](../concepts/knowledge.md) of a role, one note for each topic | Yes |
| `journal.jsonl` | Everything that happened, one JSON object per line | No |
| `settings.toml` | [Settings](settings.md) of the project | Yes |

`cwk init` creates the first folders, and the others appear when they are needed. Everything above except `settings.toml` is kept in git, on the [branch of the board](../guides/board-in-git.md). The following files belong to this machine and are not kept in git:

| Path | What it is |
| :--- | :--- |
| `trees/` | The agents' folders |
| `motor/` | The motor's lock and log, and a record of what it has reported |
| `told/<agent>.md` | The full prompt of each agent |
| `room.json` | The room and its conversation |
| `held.json` | Resources that you are holding |
| `not-in-git.json` | Exists only if the last change could not be committed, and says why |

A task looks like this:

```markdown
---
{
  "id": "doo-0001",
  "title": "Open the door",
  "role": "developer",
  "kind": "task",
  "stage": "new",
  "priority": "normal",
  "added": "<time>+00:00",
  "created-by": {
    "person": "ann"
  },
  "branch": "feat/door"
}
---

It opens.
```

In the file, the stage `abandoned` is written as `wont-fix`.

## In an agent's folder

Before an agent starts, `cwk` writes its hooks into the folder where the agent will work. It does this for every program that keeps its hooks in the project, not only for the one being started. Git ignores these files.

| Program | Hooks |
| :--- | :--- |
| `claude` | `.claude/settings.local.json` |
| `opencode` | none: it gets a plugin at its start |
| `agy` | `.agents/hooks.json` |

The room's agent works in your project folder, so you will find them there too.

The skills of `cwk` are not copied into your project. Each agent program is told where to find them when `cwk` starts it. An agent program that you start yourself does not see them.

## The machine

- `~/.config/agent-clockwork/settings.toml`: [Settings](settings.md) for all projects.
- `~/.config/agent-clockwork/in-use/`: Which tasks hold the slots and resources that projects share.
- `~/.local/share/agent-clockwork/<version>-<digest>/`: The roles, skills, prompts and documents that come with `cwk`, and its plugin for `opencode`. Do not edit them, because `cwk` overwrites them. Each build has its own folder. You can delete the folders of older builds once no agent is using them.

`XDG_CONFIG_HOME` and `XDG_DATA_HOME` change these locations as usual.

## Variables

`cwk` sets these for each agent, and reads them when the agent types a command.

| Variable | Meaning |
| :--- | :--- |
| `CWK_BOARD` | The board, if the current folder has none |
| `CWK_ROLE` | The agent's role. If you set it yourself, you act in that role |
| `CWK_TASK_ID` | The agent's task, and the default for `--id` |
| `CWK_ROOM` | Set for the room's agent |
| `CWK_RULES` | A digest of the rules the agent was given |
| `CWK_MACHINE` | The machine's settings folder, as an absolute path. Set it to use a folder other than `~/.config/agent-clockwork`. The folder must exist |

It also reads these common variables:

- `USER`: Your name, recorded with your tasks and answers.
- `VISUAL`, `EDITOR`: The editor that `cwk answer` opens for long texts.
- `NO_COLOR`: If set, turns off colours.
- `COLUMNS`: The output width. Overrides the width of the terminal.
