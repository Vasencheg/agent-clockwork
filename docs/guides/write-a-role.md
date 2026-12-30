[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Write your own role

You rarely have to. Tell the architect what is missing, and `role-crafter` interviews you and writes the role. Somebody may also have written it already: see [Install roles](install-roles.md). This page is for writing a role yourself, or changing one you have.

A role is one file, `.agent-clockwork/roles/<name>.md`. The `name` inside it is what counts, so give the file the same name. The header is JSON between two `---` lines, and the text for the agent follows:

```markdown
---
{
  "name": "web-developer",
  "description": "Writes the web application: pages, forms and their tests",
  "plans": false,
  "flow": "cwk-flow-implementer",
  "skills": [
    "cwk-task-analyze", "cwk-task-checkpoint", "cwk-task-ask",
    "cwk-task-attach", "cwk-task-block", "cwk-task-handoff",
    "cwk-task-proposal", "cwk-resource-use", "cwk-my-role",
    "cwk-code-review", "cwk-knowledge-load", "cwk-knowledge-save"
  ],
  "documents": ["cwk-task-model", "cwk-escalation", "cwk-knowledge", "cwk-code-standards"]
}
---

You write the web application: pages, forms and their tests.

You do not change the database schema and you do not deploy. If a task needs one of
them, ask.
```

Once the file is in place:

1. Check that the role is usable:

   ```sh
   cwk role check --id web-developer
   ```

2. Read what the agent will be told:

   ```sh
   cwk role prompt --id web-developer
   ```

3. Give it a task with `--role web-developer`.

## The fields

| Field | Meaning |
| :--- | :--- |
| `name` | The name that tasks use |
| `description` | One line. Planners choose a role by its description |
| `plans` | `true` lets it create, accept, send back and abandon tasks |
| `flow` | Required: the skill that sets out the order of its work |
| `skills` | The skills it may use. Include every skill that its flow names |
| `documents` | What it can look up: [shipped documents](../reference/shipped-roles.md#documents) and your own |
| `git` | Optional: the git commands it may use, such as `["merge", "rebase"]` |
| `prompt` | Optional: a different prompt template from `.agent-clockwork/prompts/` |

The skills are described in [Shipped roles, skills and documents](../reference/shipped-roles.md#skills). For advice on writing a good role, see [`cwk-role-template.md`](../../assets/documents/cwk-role-template.md).

## Names that begin with `cwk-`

These names are reserved for the skills and documents of `cwk`. That is how it tells its own from yours:

| If the role names a missing | Then |
| :--- | :--- |
| skill or document that begins with `cwk-` | the role is not usable. It gets no tasks and no agent |
| skill or document of your own | you get a warning, but the role is usable. The file may be somewhere `cwk` does not look |

A role is also not usable if it names no `flow`, or a `prompt` that does not exist. If one of your own documents has a name that begins with `cwk-`, no role is usable until you rename it.

The motor makes the same check when it starts, for every role with tasks that are not accepted yet and for the role in the room. If one is not usable, the motor does not start and says which. The check is repeated before each agent starts, so if a role breaks while the motor is running, only its own tasks wait, and you are told why.

**Your own document** is a Markdown file in `.agent-clockwork/documents/`. Name it in the role without the `.md`, for example `"door-wiring"`. The agent is shown its first heading and its path.

**Your own skill** is a folder with a `SKILL.md`, in a place where your agent program looks for skills: in the project, such as `.claude/skills/`, or in your home folder.

## Good to know

- A role with the same name as a shipped one replaces it completely.
- Rules that apply to every role belong in the [`AGENTS.md`](../concepts/roles.md#the-rules-of-your-project) of your project.
- State what the role does **not** touch, so that roles do not overlap.
- Leave out anything specific to one machine, such as paths, addresses and serial numbers. Put those in the description of a [resource](../concepts/slots-and-resources.md) or in the [knowledge](../concepts/knowledge.md) of the role.
