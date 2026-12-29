[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Reference

# Shipped roles, skills and documents

These come with `cwk`. Their source is in `assets/` in this repository. A project can replace a shipped role, but not a shipped skill or document: names that begin with `cwk-` are reserved for those.

## Roles

These six are enough to get started. If you need a specialist, you can [install a role](../guides/install-roles.md) or [write one](../guides/write-a-role.md).

- `architect`: Plans the work. It splits goals into tasks, reads what is delivered, and accepts it or sends it back with a reason. It is the only shipped role that plans. **Leaves alone:** writing code, designing roles, and decisions that are yours.
- `developer`: Writes and changes code, in the language and style of your project. It runs the project's build and tests, and reports anything it could not run. **Leaves alone:** anything the task does not ask for (it files a proposal instead), tests on a real device, and merging.
- `reviewer`: Checks other roles' changes against the evidence and your project's rules. It names each defect with its file and line, and says which ones are blocking. **Leaves alone:** fixing the code, and reviewing its own work.
- `integrator`: Brings the main branch into the work, builds and tests the result, and merges once you agree. It may use `git merge`, `git rebase` and `git branch -d`. **Leaves alone:** merging without your approval, fixing other roles' code, and `git push`.
- `role-crafter`: Interviews you about a new role, and turns down one that overlaps with another. It shows you the full text before saving it. **Leaves alone:** saving without your approval, starting agents, and committing.
- `device-tester`: Checks what the firmware does on the real device, step by step, with you at the bench. It reports what was observed, with the output that proves it. **Leaves alone:** fixing what it finds, and passing anything that nobody has observed.

`cwk role list` lists these and your project's own roles. `cwk role prompt --id ROLE` prints the complete text that the agent gets.

## Skills

### Flows

A **flow** sets out the order of the work. Each role has one.

| Flow | For |
| :--- | :--- |
| `cwk-flow-architect` | Dividing a goal, following the work, finishing the goal |
| `cwk-flow-implementer` | One task, from reading it to handing it over |
| `cwk-flow-reviewer` | Reviewing a change of another role, up to the verdict |
| `cwk-flow-tester` | Checking behaviour on real hardware |
| `cwk-flow-integrator` | Bringing work into the main branch |
| `cwk-flow-crafter` | Designing a role |

### Actions

An **action** explains how to do one thing. Flows refer to actions.

| For every role | Use |
| :--- | :--- |
| `cwk-task-analyze` | Read the task before starting work |
| `cwk-task-ask` | Ask a question |
| `cwk-task-block` | Stop a task that cannot go on |
| `cwk-task-attach` | Attach evidence |
| `cwk-task-proposal` | Suggest work outside the task |
| `cwk-task-handoff` | Hand the work over |
| `cwk-resource-use` | Follow the rules for a declared resource |
| `cwk-knowledge-load` | Read the knowledge of the role |
| `cwk-knowledge-save` | Add to the knowledge of the role |
| `cwk-my-role` | Look up its own role and limits |

| For a role that changes or checks the work | Use |
| :--- | :--- |
| `cwk-task-checkpoint` | Commit a step |
| `cwk-code-review` | Review a change |

| For a role that plans | Use |
| :--- | :--- |
| `cwk-board-status` | Check the state of the board |
| `cwk-task-create` | Create a task |
| `cwk-task-answer` | Answer a question of another role |
| `cwk-task-lift` | Resume a stopped task |
| `cwk-task-close` | Accept work or send it back |
| `cwk-proposal-triage` | Decide on proposals |
| `cwk-resource-declare` | Declare a resource |

| For the role that designs roles | Use |
| :--- | :--- |
| `cwk-role-craft` | Work out what a role should be, and write it |

## Documents

A role lists the documents that its agent can consult.

| Document | What it says |
| :--- | :--- |
| `cwk-task-model` | What a task is, its fields and the allowed transitions |
| `cwk-escalation` | What to do when stuck |
| `cwk-knowledge` | How knowledge is read and written |
| `cwk-code-standards` | Standards for writing code |
| `cwk-role-template` | How to write a role |
