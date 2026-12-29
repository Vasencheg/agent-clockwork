---
name: cwk-resource-declare
description: Use when work has to queue for something scarce (a bench, a board, a programmer, a licence), or to see which tasks hold it. For a role that plans.
---

# Declaring what is scarce

A resource is a name and how many tasks may have it at once. A task that takes it waits
until it is free. What is `shared by all projects` belongs to this machine: the person
declares it in the settings, and it also waits for tasks of other projects. The person
can hold any resource for a while.

1. **See what is declared**, how much is free and which tasks hold it:
   `cwk ipc resource list`
2. **If it is not in the list, declare it before you create the tasks that need it.**
   What you declare is known on this board only. If other projects can use the same
   thing, ask the person to declare it for the machine.

       cwk ipc resource declare --id <name> --capacity <how many> \
           --description "<what it is, and its path, address or command>"

   Every agent sees the description. The one that holds the resource finds it by that,
   and the others know by it what to leave alone.

   Use the name the team uses. Count together only things that are alike: two different
   benches are two resources.
3. **Name it in the task** with `--takes <name>` when you create it (`cwk-task-create`).
   It cannot be added later: a task that turns out to need one is abandoned and made again.
   The agent gets the description with its task, so do not repeat it in the brief.
4. **Remove it:** `cwk ipc resource undeclare --id <name>`. Refused while any task names
   it, a finished one too.

Next: go back to the step that sent you here.
