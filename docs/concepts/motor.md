[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# The motor

Wind it up, and off it goes. Like the clockwork motor in an old gramophone, it keeps everything turning while you do something else. It looks at the board, starts what is ready, calls whoever is needed, waits five seconds and looks again.

```sh
cwk motor start      # wind it up; it runs in the background
cwk motor status     # is it running?
cwk motor next       # what would start now? Starts nothing
cwk motor stop       # agents that are working carry on
```

Without it, nothing starts by itself and nobody is called. It never starts itself: you type `cwk motor start`.

## One round

```mermaid
flowchart TD
    gone["Whose agent is gone?<br/>Back in the queue"] --> tell["Who has news?<br/>Tell them"]
    tell --> planner["Is a missing planner needed?<br/>Bring it back"]
    planner --> clean["Is a branch finished?<br/>Remove its folder"]
    clean --> start["What is ready and has room?<br/>Start it"]
    start --> signal["Is a decision needed?<br/>Call somebody"]
    signal -.->|"5 seconds"| gone
```

If one step fails, the others still run.

## What comes first

1. Work that has started and can continue.
2. Then the most important goal: by priority, then goals already under way, then the oldest. The same order applies within a goal. So an `urgent` screw does not overtake a more important door.
3. A task that is holding up something urgent takes the urgent task's place in the queue.

Tasks that are waiting for a bench or a merge step aside and let others go ahead.

## Who is called

```mermaid
flowchart TD
    signal{"A decision<br/>is needed"} --> planner["The planner<br/>of the goal"]
    planner -->|"there is none"| room["The architect<br/>in the room"]
    room -->|"there is none"| you([You])
    planner -.->|"does not act"| you
    room -.->|"does not act"| you
```

Some things come straight to you: a question for you, a finished goal or single task, a failed start, or an agent that is stuck at a dialog, has failed, is idle or cannot be reached.

The motor calls only if the problem is still there one round later, so whatever resolves itself bothers nobody.

You are notified of each thing once, by a [desktop notification](../guides/notifications.md). It also stays on the board under *Waiting for you* until it is settled.

You are notified of faults of the motor too, once they last two rounds: no round can be run, a part of each round fails, or an agent could not be ended and works on without its terminal. These are not on the board, but in the log.

## Log and settings

- The log is `.agent-clockwork/motor/log`. Each start begins a new one. With `cwk motor start --foreground`, everything is printed in the terminal instead.
- `every` under `[motor]` sets the seconds between rounds.
- `--slots` sets [how many tasks run at once](slots-and-resources.md).
