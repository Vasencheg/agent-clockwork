---
name: cwk-my-role
description: Use when you are no longer sure which role you have, what it may do, which skills are yours or which task you are on, most often late in a long session. Not at the start of a task, and not as a habit.
---

# Finding your way back

Your instructions were given once, at the start. After many logs and diffs they are easy to
misremember, and then an agent does the work of another role without noticing.

1. **Read them again.**
   - On a task: `cwk ipc task prompt`
   - In the room: `cwk ipc role prompt --id "$CWK_ROLE"`
2. **Compare them with what you were about to do.** If it is not yours by the role, leave it.
   Say what is missing with `cwk-task-ask`, or in the room to the person.
3. **Compare the task with what you have done.** If it is the same, go on from the step where
   you stopped and do not start over. If you worked on something else, stop and say so with
   `cwk-task-ask`: name the files that you changed.

Next: go back to the step that sent you here.
