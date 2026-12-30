[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Share a bench between projects

You have two projects and one bench. Declare the bench once for the whole machine, and agents from both projects share one queue. For what a resource is, see [Slots and resources](../concepts/slots-and-resources.md).

1. Declare it in `~/.config/agent-clockwork/settings.toml`. You have to edit this file yourself; no command does it.

   ```toml
   [resources.esp32-bench]
   capacity = 1
   description = "ESP32-S3, console on /dev/serial/by-id/..., 115200 baud"
   ```

2. On any board, create a task that uses it:

   ```sh
   cwk task new "Measure the current" --role device-tester --branch chore/current \
       --takes esp32-bench
   ```

3. See which task and which project are using it:

   ```sh
   cwk resource list
   ```

If only one project uses a resource, declare it on that board instead, with `cwk resource declare --id bench --description "..."`. With `--capacity 2`, two tasks can use it at once. A name already declared for the machine is refused.

## Use it yourself

```console
$ cwk resource hold --id bench --note "Measuring."
✓ bench  held by you  Measuring.
· when you are done: cwk resource release --id bench
```

This is refused if none is free. You take one of them. If there is only one, no task that needs it starts until you release it.

## Limit the number of tasks on the machine

This also belongs in the settings of the machine:

```toml
[machine]
slots = 3
```

Now at most three tasks run at once, across all projects. Starting a task by hand with `cwk task start` ignores this limit. Add this setting, and your first shared resource, while no agents are working: tasks that are already running are not counted until their project's motor has recorded them.

## What can go wrong

- **A project folder was deleted while one of its tasks had the bench.** Free the bench with `cwk resource release --id esp32-bench`.
- **A resource cannot be removed.** `cwk resource undeclare` is refused while any task refers to it, even a finished one.
- **An agent uses the bench without having it.** `cwk` does not prevent this. Describe the resource clearly, so that agents recognise it.
