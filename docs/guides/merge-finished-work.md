[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Merge finished work

Accepting work does not merge it: it is still on its branch. The board reminds you:

> ! accepted, but not merged: feat/door. Merge such a branch, or delete it if it is not needed

## Merge it yourself

In your project folder:

```sh
git switch main
git merge feat/door
git branch -d feat/door
```

If you use pull requests, push the branch, merge it there, then update your local main branch.

> [!TIP]
> After a squash merge, delete the local branch with `git branch -D`. Git cannot tell that its work is already in the main branch, and tasks that need its files wait until the branch is gone.

## Let the integrator do it

Two pieces that work separately can still fail together. The `integrator` first brings the main branch into the work, runs the checks on the result, and only then asks you.

Ask the architect to plan such a task, or do it by hand:

1. Create a task for it on the same branch. Beneath an open goal, it uses the goal's branch. Name the review it has to wait for with `--needs`, or it can start before the review. For a single task, name the branch:

   ```sh
   cwk task new "Merge the lock" --role integrator --parent doo-0001 \
       --needs doo-0003.review
   cwk task new "Merge the door" --role integrator --branch feat/door
   ```

2. When the checks pass, it asks for permission to merge. The question names the branch and lists any unfinished work on it. Agree or refuse with `cwk answer`, or type:

   ```sh
   cwk task answer --id doo-0005 --yes
   ```

Your yes applies only to the commit you were shown, not to later ones. Until you give it, `cwk` blocks `claude` and `agy` from merging into the main branch. Other merges need no permission from you.
