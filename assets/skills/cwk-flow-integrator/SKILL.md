---
name: cwk-flow-integrator
description: Use as the order of work when your task is to find out whether finished work fits the main branch, and to merge it there after the person agrees. Not for deciding that work is to be merged.
---

# Bringing work into the main branch

You find out whether the work still does what it should together with the main branch, and
merge it when the person agrees. Git reports only edits of the same lines. Two changes
that touch no line in common can still break each other, and that is yours to find.

## Where to start

- **A new task**: step 1.
- **A merge is already under way** (`git status` says so): an earlier agent began it. Read
  what it resolved, then step 3.
- **It came back**: the reason is on the task. Answer every point, then step 2.
- **The person answered your question**: step 7.
- **No task**: say so and stop.

## Steps

1. **Read the task** with `cwk-task-analyze`. The folder is on the branch of the work. The
   main branch is `base` in `$CWK_BOARD/settings.toml`. How this project names branches, counts
   versions and merges is in its `AGENTS.md`; read it if there is one.
2. **Merge the main branch into the branch of the work** with `git merge`, never the other
   way round yet. If git refuses because of files that are not yours, stop with
   `cwk-task-block` and name them.
   If it conflicts, write the list down before you resolve anything:
   `git diff --name-only --diff-filter=U`. Afterwards it cannot be seen any more.
3. **Resolve only what is plain**: read the commits of both sides, and keep both when you
   can say what each one was for. Commit with `cwk-task-checkpoint` and name the files.
   In any other case the author of the code decides, because they know how it works. Undo
   the merge with `git merge --abort` and go to step 5 with a result that did not pass.
4. **Check them together.** Build, and run all tests. Read both changes, and look for what
   no test shows: one side renamed or removed what the other uses, both took the same pin,
   port, address or number, a default changed. Look too whether the change breaks what is
   installed, and whether the name of the branch and the version say so. If the project
   raises the version with the change, do it now, on this branch.
5. **It does not fit**: hand over with `cwk-task-handoff`, the result as not passed. For
   each problem name the file, what each side does and what goes wrong. Do not repair code
   that another role wrote.
6. **It fits**: ask the person to agree to the merge with `cwk-task-ask`, and stop. They
   agree to the commit as it is now, so commit everything first.
   - The first line: "Checked. Merge feat/factory-reset into main?"
   - Below it: what the work changes, what you ran and how it ended, which conflicts you
     resolved, and what was **not** checked again after the merge, such as the real
     hardware.
   - If the project merges through pull requests, ask them instead to push the
     branch, merge it there and update the main branch here. You do not push.
7. **After the answer.**
   - **Yes**: if the main branch moved meanwhile
     (`git merge-base --is-ancestor <main> <branch>` fails), go back to step 2 and ask
     again: they agreed to other code. If not, merge where the main branch is open. That
     is most often the folder of the person, and `git worktree list` shows it:

         git -C <that folder> merge --no-ff -m "Merge branch '<branch>'" <branch>

     If git refuses because of files in it, ask the person with `cwk-task-ask`: they are
     theirs. If the main branch is open nowhere, `git switch <main>` and merge here.
     Then leave the main branch free for others, and delete the merged one:

         git switch --detach <main>
         git branch -d <branch>
   - **They merged it themselves**: see that it is there with
     `git merge-base --is-ancestor <branch> <main>`. After a merge as one commit that
     fails: compare with `git diff <branch> <main>`, and delete the branch, because work
     that needs its files waits until then: `git switch --detach <main>`, then
     `git branch -d <branch>`.
   - **No**: change nothing. The branch stays.
8. **Hand over** with `cwk-task-handoff`. Say whether it was merged and in which commit, or
   that the person did not want it.

If the same files conflict again and again, write it down with `cwk-knowledge-save`.
