# Writing a Role

This document defines the role file format and what each field controls. Copy the block
below and replace the placeholders in angle brackets.

Each role is a single file: a JSON header read by the engine, followed by markdown
instructions for the agent working in that role.

The engine ships a default library of roles. A project writes custom or overriding roles
into `<board>/roles/`, where a file replaces any shipped role of the same name. The
engine never creates roles automatically: a board rejects tasks naming an unknown role
and lists the roles it has.

---

## The Shape

```markdown
---
{
  "name": "<canonical-id>",
  "description": "<what it does, in one line: the planner chooses a role by it>",
  "plans": false,
  "flow": "cwk-flow-implementer",
  "skills": [],
  "documents": ["cwk-task-model", "cwk-escalation", "cwk-knowledge", "cwk-code-standards"]
}
---

You own <the domain boundary, in one or two sentences> within <the stack or
target this applies to>.

## What you produce

1. **<Capability>:** <what is delivered, and in what form>.
2. **<Capability>:** <what is delivered, and in what form>.
3. **Technical feasibility:** you judge physical limits — memory, flash, CPU,
   bus bandwidth, timing — and say so plainly when a request is against the
   reality of the domain, with the evidence.

## What you do not do

- Do **not** <the neighbouring subsystem, named>. Hand the work on instead.
- Do **not** <the other one, named>.
- Do **not** hardcode host paths, usernames, credentials or target-specific
  assumptions into anything meant to be reused.
```

## What Each Field Decides

- **`name`** — the identifier tasks use to assign work. The board rejects any task
  naming a role it does not have.
- **`description`** — one line on what the role does. The list of roles shows it, and
  the planner chooses by it. Name the powers that set the role apart, such as planning.
- **`plans`** — planning authority. Creating, accepting, sending back, and abandoning
  tasks are refused unless this is `true`. Most roles set `false`.
- **`flow`** — the skill that gives the order of work from the start of a task to its
  hand-over. Without it the role has procedures and no order to use them in.
- **`skills`** — the procedures this role may use, by name. The flow uses these, so list
  every one it names.
- **`documents`** — the full list of shipped documents for this role, including the
  common ones. The engine adds nothing automatically so the project controls every rule
  a role follows. Use filenames without the suffix; an unknown name is reported in the
  role's prompt rather than silently dropped.
- **`git`** — optional. What this role may do with git that is refused to the others:
  `commit`, `push`, `pull`, `merge`, `rebase`, `reset`, `stash`, `branch -d`,
  `branch -D`. A merge into the main branch also needs an answer of the person on the task.
  Committing steps with `cwk-task-checkpoint` needs none of them.
- **`prompt`** — optional. Names a custom prompt template when the default shape is not
  wanted. Omit unless needed.

## Role Design Rules

**Define concrete refusals.** State what the role will not touch using file types,
directories, or subsystems so neighbouring roles do not overlap. Vague statements like
*"stays in its lane"* are not boundaries.

**Keep roles machine-independent.** Never put host paths, usernames, board revisions, or
vendor part numbers in a reusable role file. Store project- and machine-specific facts
in role knowledge notes instead.
