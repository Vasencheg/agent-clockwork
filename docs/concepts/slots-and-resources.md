[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# Slots and resources

You have one soldering iron and three people who want it. Here nobody grabs it: they queue.

## Slots: how many tasks run at once

Each running task takes one slot. `cwk motor start --slots 3` allows three.

While all agents share one folder, only one task runs at a time, whatever number you give. To run more, [give each branch a folder](../guides/separate-folders.md) first.

Goals, planners and the room take no slot. A task that is waiting for an answer, or was stopped, gives up its slot once its agent is idle and has committed everything.

## Resources: things in short supply

A test bench, a licence, a build that uses all your memory. Declare it once:

```console
$ cwk resource declare --id bench --description "A door on a stand, console on /dev/ttyUSB0."
✓ bench  1 declared
· resource declared
```

A task that needs the bench says so with `--takes bench`, and waits until it is free. It keeps the bench until the work is handed over, even while waiting for your answer, because a measurement may be in progress.

The description is all that an agent knows about the resource, so include how to reach it.

If you need the bench yourself:

```sh
cwk resource hold --id bench --note "Measuring."
cwk resource release --id bench
```

> [!NOTE]
> This is an agreement, not a lock. `cwk` manages the queue and tells each agent what it may use and what to leave alone. It does not physically block access.

## One bench, two projects

Declare the resource for the whole machine, and agents from all your projects share one queue: [Share a bench between projects](../guides/share-a-bench.md).
