[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Keep the board in git

The board is your project's memory, so it should not get lost. It is already in git: `cwk init` creates a branch called `agent-clockwork`, which shares no commits with your code, and every change to the board is a commit on it. The folder `.agent-clockwork` is the working tree of that branch. If your project is a subfolder `app` of its repository, the branch is called `agent-clockwork-app`.

```sh
git log agent-clockwork
```

Anything specific to one machine is left out: the settings, the room, the motor and the agents' folders. [Files](../reference/files.md) has the full list.

## Restore a deleted board

Switch to your main branch first: work starts from the branch you are on when you do this.

```sh
cwk init
```

The tasks, the roles, their knowledge and the journal come back. Your changes to `.agent-clockwork/settings.toml` do not, so you have to make them again.

## Send it to a repository

`cwk` never pushes the board. It contains briefs, questions and reports, which may be more private than your code. So it goes to a separate repository.

1. Create an empty repository, then type:

   ```sh
   cwk init --remote ADDRESS
   ```

2. Push the board whenever you want:

   ```sh
   git -C .agent-clockwork push
   ```

## The guard

`git push --all` pushes every branch, including the board. So `cwk init` installs a `pre-push` hook that refuses to push the board anywhere except its own repository:

```text
agent-clockwork is the board of Agent Clockwork and does not go to origin.
Nothing was sent. To send it there all the same: --no-verify
```

To avoid this, name the branches you push: `git push origin main`. If your project already has a `pre-push` hook, or sets `core.hooksPath`, the guard is not installed and `cwk init` warns you.

## After moving or copying a project

Run `cwk init` once in the new location. Until then, changes of the board do not reach git. The board says so, but only after its first change there.
