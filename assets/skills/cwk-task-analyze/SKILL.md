---
name: cwk-task-analyze
description: Use at the start of a task, or when you come back to one, before you write anything. Loads what it must produce, what it was given and what your role knows.
---

# Reading a task

1. **Read it whole:** `cwk ipc task show`
   - `delivers`: the contracts and their types. This is what finished means.
   - `needs`: the inputs with their values and where they came from.
   - `description`: the goal and what done means. If it does not say what done means,
     ask now.
   - `evidence`: logs and findings from others.
   - `branch` and `resources`.

   To read the work you review, test or build on, take its id from `needs`:
   `cwk ipc task show --id <id>`
2. **Check that every input exists**, files on disk included. If one is missing, do not
   guess it and do not put in a default: ask or stop, as your workflow says.
3. **Read your role's notes** with `cwk-knowledge-load`.

Start when you can say what the task must produce, where each input is and what your role
already knows about it.

Next: go back to the step that sent you here.
