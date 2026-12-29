[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# Roles

You would not ask the person who solders to write the contracts as well. A role defines what an agent is there for, what it can look up, and what it must leave alone. Every task names one.

Six are included: an architect, a developer, a reviewer, an integrator, a tester who needs your hands, and `role-crafter`, which writes new roles. [Shipped roles](../reference/shipped-roles.md) describes them.

## No role fits? Create one

The developer works in any language. If you need a specialist, tell the architect what is missing, and it gives the job to `role-crafter`, which interviews you. What is the work? What must the role know? What must it never touch? You see the complete role before it is saved, and nothing is saved without your approval.

You can also [write one yourself](../guides/write-a-role.md). A role is a single file in `.agent-clockwork/roles/`. If it has the same name as an included role, yours is used instead. Or hire somebody who is already trained: `cwk role install` [installs roles](../guides/install-roles.md) from a folder or a repository.

## What an agent gets on its first day

- the text of its role;
- the house rules: how to use `cwk` and git, and what to leave alone;
- **skills**: short instructions that it opens when needed, such as how to ask a question or hand over work;
- **documents**: reference texts for looking up exact rules;
- the [knowledge](knowledge.md) that earlier agents in this role collected;
- the task.

To read it yourself, use `cwk role prompt --id ROLE`, or `cwk task prompt --id ID` for a particular task.

On top of this, the agent program reads the `AGENTS.md` of your project. More about that below.

## Make a role your own

You can change every role and give it material of your own. The folders named here are in `.agent-clockwork/`, and are kept in git with the board:

- **Change an included role.** Copy its file from [`assets/roles/`](../../assets/roles/) to `roles/`, keep the name and edit it. Your copy replaces the original in this project.
- **Add your own documents**, such as a wiring plan or a protocol description. Put a Markdown file in `documents/` and name it in the role. The agent opens it when it needs it.
- **Add your own skills.** They do not go into `.agent-clockwork/`, but where your agent program looks for skills, such as `.claude/skills/`. Name them in the role.
- **Change the prompts** that `cwk` puts together, with templates in `prompts/`. You will rarely need this.

[Write your own role](../guides/write-a-role.md) explains the file and its fields.

## The rules of your project

Rules that apply to everybody belong in your project, not in each role: how to build and test, how to name branches, which style to follow. If your project already has an `AGENTS.md`, agents will follow it here too. You do not have to copy it into a role.

`cwk` does not pass this file on. The agent programs load it themselves:

| Program | What it reads |
| :--- | :--- |
| Claude Code | `CLAUDE.md`. It reads `AGENTS.md` only if there is no `CLAUDE.md` |
| Antigravity CLI | `AGENTS.md` and `GEMINI.md` |
| OpenCode | `AGENTS.md`, or `CLAUDE.md` if there is none |

> [!TIP]
> Do you have both `AGENTS.md` and `CLAUDE.md`? Put the line `@AGENTS.md` into `CLAUDE.md`, so that all your agents follow the same rules.

Commit the file: agents on a task see only what is committed. The details are in the documentation of [Claude Code](https://code.claude.com/docs/en/memory), [Antigravity](https://antigravity.google/docs/rules/) and [OpenCode](https://opencode.ai/docs/rules).

## What a role may do

A role file grants two kinds of permission:

- `plans`: Create and change tasks, accept work or send it back, abandon tasks, decide on proposals, declare resources, read and write the knowledge of every role, and work in the room. Agents without it file a proposal instead.
- `git`: Use commands such as `git push` and `git merge`. Without it, `cwk` blocks the command before it runs, with `claude` and `agy`.

Any agent can commit its work with `cwk task checkpoint`. A plain `git commit` needs permission.

These limits apply to agents only, not to you.

## What a role has learned

A role keeps what its agents have found out, so that later ones can read it. See [Knowledge](knowledge.md).
