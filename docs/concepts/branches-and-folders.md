[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# Branches and folders

Your project folder is yours. Agents on a task do not work there, and none of them switches your branch while you are using it. They have a workshop of their own.

```mermaid
flowchart TD
    subgraph git ["One git repository"]
        main["main"]
        work["feat/phone-lock"]
        board["agent-clockwork"]
    end
    you["Your project folder"] --- main
    agents["The agents' folder"] --- work
    face["The board"] --- board
    work -->|"after your yes"| main
```

All three belong to the same repository, so you can see an agent's commits immediately, on its branch.

> [!IMPORTANT]
> Agents see what you have **committed**. If they need something you have just changed, commit it first.

## A branch for each goal

The tasks of a goal share its branch, unless a task names its own. The branch starts from your main branch, which is the one you were on when you ran `cwk init`. No task is done on the main branch itself.

## One folder or several

| `use` under `[isolation]` | Where agents work | How many at once |
| :--- | :--- | :--- |
| `"shared"`, the default | In one folder, which is switched to the branch of each task and keeps its builds | One |
| `"worktree"` | In a separate folder for each branch | One per branch |

Start with one. When that becomes too slow, [give each branch a folder](../guides/separate-folders.md).

If a tracked file has uncommitted changes, `cwk` does not switch the folder to another branch and asks for a commit instead. Untracked files do not stop it: they stay in the folder and are still there on the next branch. So commit new files on the branch they belong to.

## When one branch needs another

A file created on `feat/lock` does not exist on `feat/door`. A task that needs it waits until the first branch is merged:

```text
· doo-0004 waits for feat/lock in main
```

> [!TIP]
> Still waiting after a squash merge? [Delete the branch](../guides/merge-finished-work.md).

## Into the main branch

Accepted work stays on its branch until it is merged, either by you or by the `integrator` with your approval: [Merge finished work](../guides/merge-finished-work.md).

`cwk` never pushes your code. It does not delete branches either, unless you turn that on for empty ones with `delete_empty_branches` under `[git]`.

## Rename a branch

`cwk task branch --id ID --to NAME` changes the name on the board. If work on the branch has begun and `cwk` created it, it is renamed in git too. A branch that you created yourself has to be renamed with `git branch -m` first. If the task uses the branch of its goal, give the ID of the goal. If you have already renamed it in git, the board notices, and its tasks wait until you run this command. If the work is already handed over, restore the old name in git instead.
