---
name: cwk-task-checkpoint
description: Use whenever you finish a step you could explain on its own, before you ask or stop, and every time you would type `git commit`.
---

# Committing a step

1. **Look at the change:** `git status -s` and `git diff`. No scratch files, no build
   output, no credentials.
2. **Commit it:**

       cwk ipc task checkpoint --message "<what changed>"
       cwk ipc task checkpoint --message "<what changed>" --files src/a.c --files src/a.h

   Without `--files` it takes all changed files that git already tracks. With `--files` it
   takes only the files you name. If one file is new, name it and every other changed file.

The message is one sentence: "raise the sdio power-on delay to 50 ms", not "fixes". A
commit without changes is refused.

Also do this before you ask a question or stop the task.

Next: go back to the step that sent you here.
