[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Update or remove it

## Install a new version

Stop all motors first. Then build, and overwrite the old file:

```sh
cwk motor stop
cargo build --release
install -m 755 target/release/cwk ~/.local/bin/cwk
```

Then start your motors again. Your boards are not affected. If your agents run in a container, copy the same file there too.

## Remove it from a project

> [!CAUTION]
> This deletes the board, with all its tasks, knowledge and history. To keep them, [push the board to a repository](board-in-git.md#send-it-to-a-repository) first.

1. Stop the motor, and close any agents that are still working. If you are holding a shared resource, [release it](share-a-bench.md).

   ```sh
   cwk motor stop
   ```

2. Remove the agents' folders. `git worktree list` shows them. Leave out `--force`: git then refuses if anything is uncommitted, so you can look at it first.

   ```sh
   git worktree remove .agent-clockwork/trees/door_cwk
   ```

3. Remove the board, its branch and the hook that guards it:

   ```sh
   git worktree remove --force .agent-clockwork
   git branch -D agent-clockwork
   rm .git/hooks/pre-push
   ```

   Check the hook first, and delete it only if it contains `# Agent Clockwork:`. If your project is a subfolder of its repository, the branch [has a longer name](board-in-git.md). If you set up a repository for the board, also run `git remote remove agent-clockwork`.

The branches with your work stay. A few lines about `.agent-clockwork` and the hooks remain in `.git/info/exclude`; they are harmless. If you have used the room, there are also hooks in your project folder, in `.claude/settings.local.json` and `.agents/hooks.json`. Delete the entries that call `cwk` and keep your own.

## Remove it from the machine

```sh
rm ~/.local/bin/cwk
rm -r ~/.local/share/agent-clockwork ~/.config/agent-clockwork
```

The second folder holds your settings.
