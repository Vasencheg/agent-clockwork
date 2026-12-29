[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Give each branch a folder

By default there is one workbench and one agent at a time. With a folder for each branch, several agents can work side by side. This has a price: more disk space, a full build in every folder, and more merging.

1. Put this in `.agent-clockwork/settings.toml`:

   ```toml
   [isolation]
   use = "worktree"

   [worktree]
   max_folders = 3
   ```

2. Start the motor with the same number of slots. If one is running, stop it first with `cwk motor stop`.

   ```sh
   cwk motor start --slots 3
   ```

3. The board shows the folders:

   ```text
   ⎇ feat-door is for feat/door  doo-0001
   ⎇ feat-paint is for feat/paint  doo-0002
   ```

Only one task runs on a branch at a time, so two agents never write to the same folder.

## Where the folders are

They are in `.agent-clockwork/trees`, named after their branches. To put them next to your project instead, set `place = ".."` under `[worktree]`. Their names then start with the project name, as in `door_cwk-feat-door`. A location inside the project must be ignored by git.

## When a folder is removed

A folder is removed once all work on its branch is accepted or abandoned. It may be removed earlier if another branch needs the space and nothing below prevents it. The branch itself stays.

> [!WARNING]
> Everything in the folder that git ignores is deleted with it: builds, logs, local settings. Commit what you want to keep, or store it elsewhere.

A folder is kept as long as any of these is true:

- a task on its branch has started but has not been handed over;
- an agent is using it: working, waiting for input, not responding, or planning a goal that is still open;
- it contains uncommitted files, or commits that are on no branch;
- git cannot read it;
- it contains submodules. You have to remove such a folder by hand.

If no folder is free, the waiting task lists the folders and what is keeping each of them.

## When agy asks whether to trust a folder

`agy` asks this for every new folder, and the agent waits until somebody answers. With `trust = true` under `[worktree]` it no longer asks, provided you have already told `agy` to trust the project folder.

## Going back to one folder

Set `use = "shared"`. If a branch is still checked out in its own folder, tasks on it do not start, and the message gives you the `git worktree remove` command to fix that.
