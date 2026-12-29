---
name: cwk-task-create
description: Use when putting a task on the board. For a role that plans; other roles file a proposal.
---

# Creating a task

    cwk ipc task new "<title>" --role <role> --parent <id> \
      --gives <name>:<type> --needs <task>.<name> --brief "<the job, and what done means>"

1. **Role.** `cwk ipc role list`. Choose by the craft the change needs, not by the folder
   it is in. If none fits, stop: do not invent one and do not take the closest.
2. **`--gives`: what it must produce.** Once per contract. Types: `string`, `int`, `bool`,
   `file`, `dir`, `url`, `json`, `verdict`, or `list[...]` of these except `verdict`.
   - Promise only what this task itself makes. A task that writes a recipe promises the
     recipe, not the built image.
   - Work that checks other work promises `result:verdict`.
   - What a task with others beneath it promises must be produced by one of them.
3. **`--needs`: what must be delivered first.** Name the task and the contract. This is
   the only kind of dependency. If the order matters for another reason, say it in the
   brief. A file made on another branch arrives by a merge: the task waits until that
   branch is in the main branch. What should not wait for a merge goes under one goal.
   A task that needs a `verdict` starts after a `pass`, or after you accepted a `fail`.
4. **`--brief`.** The goal, what done means, the limits. For a long text use `--brief -`
   and pipe it in.
5. **`--branch`: where the work is done.** All work has one. Name it on the goal, and
   the tasks beneath inherit it; a task without a goal needs its own. That holds also
   where no file changes: other work goes on meanwhile, and the code under this one
   stays the same.
   - The project's `AGENTS.md` says how branches are named, and what is breaking.
   - If it does not: `feat/factory-reset`, with two to four English words for what
     changes. `feat` is new behaviour, `fix` a defect, `feat!` and `fix!` a change that
     breaks what is installed or what others use. For the rest `refactor`, `docs`, `test`,
     `chore`: `chore/count-files`.
   - If it turns out to be breaking later: `cwk ipc task branch --id <goal> --to <name>`.
6. **Only when it applies:**
   - `--parent`: the goal this is a part of;
   - `--takes <resource>`: each declared resource that the work will use. The agent must
     not touch the others. Declare a missing one first (`cwk-resource-declare`);
   - `--priority urgent|high|low`: only when it must go before or after the rest. Later:
     `cwk ipc task priority --id <id> --to <priority>`;
   - `--kind feature|bugfix|review|doc`: for the reader, it changes nothing.

Check first: can a reader who has not seen this talk tell from it when the work is done?

While no agent has begun a task, its brief and what it needs can be changed. `--brief`
replaces the whole text, so read the old one with `cwk ipc task show` and keep what still
holds. `--needs` adds one, `--without` takes one away:

    cwk ipc task edit --id <id> --brief - --needs <task>.<name> --without <task>.<name>

For another role, other contracts, or work that was begun, give the task up and make a
new one. Tasks beneath it are finished or given up first:

    cwk ipc task abandon --id <id> --reason "<why, and what replaces it>"

Next: go back to the step that sent you here.
