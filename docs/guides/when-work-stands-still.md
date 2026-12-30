[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# When work stands still

The clock has stopped ticking. Before you shake it, look. Go through these in order; none of them changes anything:

1. **`cwk board`** shows what is waiting for you, what each task is waiting for, and whether a motor is running.
2. **`cwk motor next`** says what would start now, and what is holding up the rest.
3. **`cwk task show --id ID`** shows one task in full: its state, its question, and why it was stopped.
4. **`.agent-clockwork/motor/log`** records what the motor has done, and what has failed, since it was started.

## What you may see

- **`no motor is running`**: Start it with `cwk motor start`.
- **`asked you`**: Answer with `cwk answer`.
- **`asked architect`**: Nothing to do. If the architect does not answer, the question comes to you.
- **`stopped`**: Fix the cause, then `cwk task lift --id ID`.
- **`waits for doo-0002.driver`**: Nothing to do. That task has not delivered yet.
- **`waits for feat/lock in main`**: [Merge that branch](merge-finished-work.md).
- **`waits for bench, held by …`**: It starts when the bench is free. If you hold it: `cwk resource release --id bench`.
- **a task under *Next in line***: Nothing to do. All slots are taken, or its branch is in use, so it starts later.
- **`waits for a folder`**, **`no folder is free`**: Raise `max_folders`, or finish the work that is using the folders.
- **`stranded, nothing will deliver …`**: What it needs was abandoned. If no agent has started it, remove the need with `cwk task edit --id ID --without ID.NAME`. Otherwise abandon it and create a new task.
- **`unpromised, no task promises …`**: Do the same. No task promises what this one needs.
- **`did not pass`**: A review or a check found faults. Read the report with `cwk task show --id ID` and send the work back, unless a planner takes care of it.
- **`out of date`**: It was built on something that has changed since. Send it back, so that it is redone. See [Answer and accept](answer-and-accept.md).
- **`doo-0003 does not start: …`**: Its role is not usable, and the message says why. Correct the role file, or [install the missing role](install-roles.md).
- **`the motor was not started: …`**: A role with tasks that are not accepted yet, or the role in the room, is not usable. The message names the role and the problem.
- **`agent needs you`**: It is waiting at a dialog. Open its terminal: `cwk room --id ID`.
- **`agent idle`, `agent failed`**: It stopped without handing over, or hit an error. If it has not finished one turn yet, *Waiting for you* says that. Open its terminal and look.
- **`no agent`**: Its agent is gone. The motor starts another one.
- **`has an agent whose state cannot be read`**: The reason follows. Correct it on the machine or in the container where the agents run.
- **uncommitted changes**: They are in the agents' folder. Commit them there, or discard them.

## A setting is wrong

A mistake in `settings.toml` stops the commands that need that part of it. The message names the setting, but not always the file, so look in [both files](../reference/settings.md). `cwk settings example` lists every available setting. Once the mistake is corrected, `cwk settings show` prints the settings in effect.
