---
name: cwk-board-status
description: Use when you need the state of the whole board, to see what is worked on, what waits, and what is stuck and why. For a role that plans; other roles read their own task.
---

# Reading the board

Reading changes nothing. Read as often as you need.

1. **The whole board:**

       cwk ipc board

   First what waits and for whom, each with what to do about it. You act on what
   waits for your role on your task, or for your role in the room. Then the work that goes
   on. The text is the same for every reader. `--all` adds the finished work.
2. **One task**, before you decide anything about it:

       cwk ipc task show --id <id>

   The board says that a task is stopped. The task says why.
3. **The history**, when you need the cause: `$CWK_BOARD/journal.jsonl`, one JSON object per
   line, oldest first. Read it before you say who found, decided or broke something.

What the state of a task means:

- `ready`: nothing is in the way. The motor starts it when a slot and its resources are
  free, and the line says which of them it waits for.
- `waits for <task>.<name>`: this is not delivered yet, and there is nothing to do. But if
  that task `did not pass`, the wait ends only when you act on it. With `in-progress`
  in front the task was already started and keeps its slot.
- `1/2 handed over`: the work is in the tasks beneath it.
- `working`, `starting`: its agent is busy.
- `agent idle`: the agent ended its turn without handing over or asking. Read the task.
- `agent failed`, `no agent`: the agent does not work. Read the task.
- `its agent waits for the person`: a dialog in its terminal. Only the person can
  answer it.
- `asked <role>`, `asked the person`: a question waits for an answer.
- `out of date`: it was built on something that changed since. Send it back and say
  what changed.
- `did not pass`: it delivered a `fail`. Work that needs it does not start. Send back the
  work it checked, and the check, or accept the failure (`cwk-task-close`).
- `stopped`: it needs a decision before it can go on.
- `stranded`, `unpromised`: it needs something that will never be delivered. The plan
  is wrong, and it stays there until you change the plan.

If nothing starts and tasks are `ready`: see whether the first line says that no motor runs,
and what holds the resources with `cwk ipc resource list`.

Next: go back to the step that sent you here.
