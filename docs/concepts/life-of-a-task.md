[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# The life of a task

Most tasks have a short and happy life: new, in progress, handed over, accepted. This page covers that life, and everything that can get in the way.

```mermaid
stateDiagram-v2
    state "in-progress" as progress
    [*] --> new
    new --> progress: an agent starts
    progress --> fixed: handed over
    fixed --> closed: accepted
    fixed --> new: sent back
    progress --> new: answered, or a stop lifted
    new --> abandoned: given up
    progress --> abandoned
    fixed --> abandoned
    closed --> [*]
```

## Five stages

| Stage | What it means |
| :--- | :--- |
| `new` | Not started, or ready to be picked up again |
| `in-progress` | An agent is working on it. For a goal: a task beneath it has started |
| `fixed` | Handed over, with a report and everything that was promised. Work that depends on it can start |
| `closed` | Accepted. It is never reopened |
| `abandoned` | Given up, with a reason. Possible from any stage except `closed` |

A goal never returns to `new`, because no agent has to be started for it. When it is sent back, it is `in-progress`. When it is answered or resumed, its stage stays as it was.

## What else the board shows

| It says | What it means | Who can move it on |
| :--- | :--- | :--- |
| ready | Everything it needs is there | The motor |
| waits for … | Something has not been handed over yet | The task that owes it |
| starting, working | Its agent is working on it | The agent |
| 3/5 handed over | A goal: how many of its tasks are done | The tasks beneath it |
| asked you | An agent wants to know something | You |
| asked architect | The same, but the question is for that role | A planner |
| did not pass | A review or a check found faults | You or a planner |
| stopped | It was stopped, and there is a reason | You or a planner |
| stranded | What it needs will never arrive | You or a planner |
| unpromised | It needs something that no task promises | You or a planner |
| out of date | It was built on something that has changed | You or a planner, by sending it back |
| agent needs you | Its agent is waiting at a dialog | You |
| agent idle | Its agent stopped without handing over, or has not begun | You |
| agent failed | Its agent stopped on an error | You |
| no agent | Its agent is gone | The motor |

[When work stands still](../guides/when-work-stands-still.md) says what to do about each of these.

## When an agent has a question

It records the question on its task and pauses. Your answer goes to the same agent if possible, otherwise to the next one.

You will not be asked all day long. Once an agent has asked you two questions on a task, its next one goes to a planner. If there is none, or if the agent itself plans, it has to decide on its own and say so in its report. If you send the work back, the count starts again. Permission to merge is always asked of you.

## When an agent is stuck

It stops its task and says why. There are two kinds of stop:

| Kind | What it means |
| :--- | :--- |
| `escalation` | Somebody has to decide what should happen |
| `environment` | The machine, a tool or a device is not cooperating |

To stop a task yourself, type `cwk task halt --id ID --reason "..."`, adding `--kind environment` for the second kind. You or a planner can resume it with `cwk task lift --id ID`.

`cwk` also stops a task by itself when it is getting nowhere:

- when it is sent back for the **fourth** time. Two agents disagree, and more rounds will not help;
- when its agent is lost for the **fourth** time. That is unlikely to be chance.

## When an agent is gone

Terminals crash and laptops get closed. The motor notices that the agent is gone, puts the task back in the queue and starts another one. The commits are on the branch, and the next agent continues from there.

## Every step is recorded

When handing over, an agent writes what it did, how it checked the result and what it left out. Sending back, stopping and abandoning all require a reason, because the next agent has nothing else to go by.
