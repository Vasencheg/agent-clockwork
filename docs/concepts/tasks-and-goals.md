[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# Tasks and goals

Nobody is told to "build the door". One agent gets the motor, another the radio, and a third reviews what they wrote. Each of these pieces is a **task**. "The door" is their **goal**.

![The board: the goal doo-0001 with five tasks beneath it. The motor is ready, and each of the others waits for the one before it](../images/plan.svg)

The board lists them in working order: each task comes after the ones it waits for.

## What a task contains

| Part | What it means |
| :--- | :--- |
| **title** | Its name, in one line |
| **role** | Who does it. Work is assigned to a role and never to a particular agent, so any agent can take over |
| **brief** | What to do, and how to tell that it is right. If the work is sent back, the reason is added here |
| **branch** | The git branch for the work. If none is given, the task uses the branch of its goal |
| **gives** | What it [promises](contracts.md) |
| **needs** | What must be there before it can start |
| **takes** | The bench, licence or other resource that it [uses](slots-and-resources.md) |
| **priority** | `urgent`, `high`, `normal` or `low` |
| **kind** | `task`, `bugfix`, `feature`, `review` or `doc`. A label for the reader |

`cwk task show --id ID` shows everything.

## How a goal differs

A task becomes a goal as soon as another task is created beneath it. There is nothing else to set up.

- No agent is started to do the goal itself. If an architect split it up, that agent stays on as its **planner**.
- It takes up no slot and no resource.
- It is handed over when everything beneath it is finished. What it promised comes from those tasks.
- Accepting it also accepts all finished work beneath it.
- It can be abandoned only once everything beneath it is finished or abandoned.

A small job needs no goal. One task for one role is fine.

## Who creates them

The architect, after you have [talked it over](room.md). You can also [do it by hand](../guides/plan-by-hand.md), which is sometimes quicker.

## When the plan changes

Until an agent has started on a task, you can change its brief and its needs with `cwk task edit`. After that you cannot, because the agent would be working from one text and judged by another. Send the work back with a reason instead, or abandon the task and create a new one.
