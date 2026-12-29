[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Plan work by hand

You can turn every gear with your own finger. That is useful for a small job, or to see exactly how things work. Normally the architect does this for you in the [room](../concepts/room.md).

## One task, from start to finish

**Create it.** Say who does it, on which branch, and how to tell that it is right. The agent knows only what you write.

```console
$ cwk task new "Open the door" --role developer --branch feat/door \
    --brief "Add open() to door.c. A test shows that it opens." --gives code:file
✓ doo-0001  new  Open the door
```

You can pipe in a longer brief: `--brief - < brief.md`.

**Look before it starts.** Neither of these starts anything:

```sh
cwk motor next
cwk task prompt --id doo-0001
```

**Start it.**

> [!IMPORTANT]
> From this point on, a real agent is working on your account.

```sh
cwk motor start
cwk board --watch
```

**Decide.** When the work is handed over, look at the changes. Then accept them or send them back:

```console
$ cwk task diff --id doo-0001 --files
· changes on feat/door
M	door.c
A	new.c
$ cwk task send-back --id doo-0001 --reason "It squeaks."
✓ doo-0001  new  Open the door
· withdrawn: doo-0001.code, because It squeaks.
· stage: fixed → new
```

The task starts again by itself, with your reason added. Once the work is right:

```console
$ cwk task accept --id doo-0001 --report "Good."
✓ doo-0001  closed  Open the door
· stage: fixed → closed
```

**Merge it.** Accepting does not merge: see [Merge finished work](merge-finished-work.md).

## A goal with several tasks

Create the goal first and give it a branch. Then add the tasks beneath it. [Contracts](../concepts/contracts.md) determine what waits for what.

```console
$ cwk task new "Release the lock" --role architect --branch feat/lock
✓ doo-0001  new  Release the lock
$ cwk task new "Drive the motor" --role developer --parent doo-0001 --gives driver:file
✓ doo-0002  new  Drive the motor
$ cwk task new "Review it" --role reviewer --parent doo-0001 --kind review \
    --needs doo-0002.driver --gives result:verdict
✓ doo-0003  new  Review it
```

> [!TIP]
> Do this before you start the motor. A goal without tasks beneath it is just a task, and the motor would start an architect on it.

Now start the motor. You are the planner of this goal, so once both tasks are handed over, you finish it:

```sh
cwk task hand-off --id doo-0001 --report "The lock opens and closes. Reviewed."
cwk task accept --id doo-0001 --report "Good."
```

## Change a task

- Change its priority: `cwk task priority --id ID --to high`
- Change the brief before an agent starts: `cwk task edit --id ID --brief "..."`
- Add something it waits for: `cwk task edit --id ID --needs ID.NAME`
- Remove something it waits for: `cwk task edit --id ID --without ID.NAME`
- Rename its branch: `cwk task branch --id ID --to NAME`
- Pause it: `cwk task halt --id ID --reason "..."`
- Resume it: `cwk task lift --id ID`
- Abandon it: `cwk task abandon --id ID --reason "..."`
