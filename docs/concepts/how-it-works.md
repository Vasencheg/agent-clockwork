[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# How it works

Open the case and you will find less than you might expect: a folder of files, a loop, and agents that come and go.

You say what you want. An architect breaks it into tasks and writes them on a **board**. A **motor** watches the board, starts an agent for each task that is ready, and starts the next one when that work is handed over. When a decision is needed, it calls the architect, or you if only you can decide.

```mermaid
flowchart TD
    person([You]) <-->|"talk in the room"| architect["Architect"]
    architect -->|"plans, accepts"| board[("Board")]
    person -->|"answer, accept"| board
    board -->|"what is ready"| motor["Motor"]
    motor -->|"starts"| agent["Agent on a task"]
    agent -->|"asks, hands over"| board
    motor -->|"calls"| person
```

## The parts

The [first page](../../README.md) tells why the program is named after a clock. These are its parts, and what they are called here:

| In a clock | Here | What it does |
| :--- | :--- | :--- |
| the dial | **[board](../reference/files.md)** | Shows all the work in a project: who is doing what, what is waiting, and for whom |
| the gears | **[tasks](tasks-and-goals.md)** | One piece of work each. When one is finished, those that depend on it can turn |
| the teeth | **[contracts](contracts.md)** | What one task passes to the next |
| the clockwork motor | **[motor](motor.md)** | You wind it up once, and it keeps everything going |
| the workshop | **[room](room.md)** | Where you talk with the architect |
| the watchmaker | **[architect](roles.md)** | Plans the work, and accepts it or sends it back |
| the strike | **[notification](../guides/notifications.md)** | Calls you when a decision is yours |

From here on we use the real names.

## Who decides what

**An agent** decides how to do its task. It asks when it does not know something, and stops when it is stuck. It does not create work for others, and it cannot accept its own.

**The architect** decides which tasks there are, and whether the results are good enough.

**You** decide what you want. You can do everything the architect can, and some things only you can do: allow a merge into the main branch, open the room or an agent's terminal, answer questions addressed to you, reserve a [resource](slots-and-resources.md) for yourself, and install [roles](roles.md).

## What the program checks

`cwk` has no opinion about your code. It enforces the things that are easy to forget:

- no task starts before the things it needs are there;
- no work is handed over while something promised is missing, a change is uncommitted or a question has no answer;
- no agent accepts its own work;
- a review of an old version does not count for the new one.

These rules apply to you as well, except that you may accept your own work. When `cwk` refuses something, it says what is wrong and what to do instead.

## Why it does not forget

Decisions are stored in files, not in an agent's head. An agent can crash, be replaced, or come from a different vendor tomorrow. The next one reads the task, the commits and the [knowledge](knowledge.md) of its role, and carries on.

Everything else is worked out from those files each time you ask, such as whether a task is ready or who has the bench. So the board never shows a task waiting for something that has already arrived.
