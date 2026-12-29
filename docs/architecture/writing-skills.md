[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Architecture

# Writing skills

How the skills under `assets/skills/` are written. Each is a folder with a `SKILL.md`. A rule marked **(tested)** is checked by `crates/cli/tests/assets.rs`. The others are for a reviewer.

There are two kinds:

- an **action skill** (`cwk-task-ask`) says how to do one thing;
- a **flow skill** (`cwk-flow-implementer`) says in which order a role works.

A flow names action skills. An action skill names no flow.

**A command of the engine stands in an action skill and nowhere else**: not in a role, a prompt or a document **(tested)**, and not in a flow. They name the skill. An agent copies what it is shown: a planner that read the command for a question in its role wrote it into the tasks of others, and those agents followed it instead of their own skills.

**Every command an agent may run is in a skill (tested).** What the engine tells a planner to do names that skill too. The person is given the command: they have no skills.

## Both kinds

1. **One rule, one place.** The documents define the words, the engine states the facts, and the action skill gives the command. A copy drifts from its original.
2. **The description says when to open the skill.** An agent chooses by it. It begins with `Use` **(tested)** and names the occasion: `Use when`, `Use before`. It adds the limit where another skill is near: `Not for ...`. It does not retell the content: an agent that has read a summary does not open the skill.
   - Bad: `Use for questions. Writes the question and sends it.`
   - Good: `Use before every question - when you need a decision, access, an act at the bench ...`
3. **Nothing of one project.** No path into `.agent-clockwork/`, no host path, no role or board of one project. A board in an example is fine when it is plainly an example.
4. **The reason stands beside a rule that is not obvious.** "Commit each step: if your session ends, only the commits are left."
5. **A condition is something the agent can see.** "If you changed files", not "if needed".
6. **Plain English.** Short sentences that say what to do, in the words of `docs/architecture/domain-language.md`. What was wrong before goes in the commit.
7. **Every skill named is one that ships (tested).**
8. **An example does not look like the reader's work.** A model takes an example that resembles its task for an order. Take it from another subject.

## Action skills

1. **One thing.** A name that wants an "and" is two skills.
2. **Commands and their options live here and nowhere else.** Each is one the engine takes **(tested)**.
3. **No flow is named.** The skill does not know what sent the agent here, so any role can use it.
4. **The order**: the steps, the command to copy, the rules and what is refused, what comes next.
5. **What is required is a form to fill in.** The lines `Did`, `Checked` and `Not done` get filled in; a request to mention them gets forgotten.
6. **It says how it ends (tested)**: `Next: go back to the step that sent you here.`, or `Your turn ends ...`.

## Flow skills

1. **One order of work.** Roles that work in the same order share the flow.
2. **It opens with where to start**: a new task, one that came back, one whose agent ended, one that has commits. Each case names its step.
3. **A step says what to do and with which skill.** No option of `cwk` is written. The commands of other programs, such as `git`, may stand here when only this role runs them.
   - Bad: `cwk ipc task ask --to person`
   - Good: ask the person with `cwk-task-ask`
4. **No other flow is named.** Work for another role becomes a task.
5. **It says what to do when the work cannot go on**: when to ask, when to stop the task, and from which step to go on after the answer.
6. **It says what is not the role's**, and whose it is.
7. **It says where the turn ends**: handed over, asked or stopped.

## Changing a skill

1. **See the fault first**, on a live agent, in the situation that brought it about. If it does not appear without the change, the change is not proven.
2. **Find where the rule belongs** and correct it there. Do not add a second one beside it.
3. **Repeat it on cheap models**, several times before and after, on `claude` and on `agy`: they fail differently. Read what each run did, not only the count.
4. **Look for what you can remove.** Agents follow a short skill more reliably.
