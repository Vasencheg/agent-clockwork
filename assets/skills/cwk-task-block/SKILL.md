---
name: cwk-task-block
description: Use when the work cannot go on as described and there is nothing to ask, because an input is missing or wrong, requirements contradict, or a machine is not there.
---

# Stopping a task

Your turn ends with the stop, so commit first with `cwk-task-checkpoint` if you changed
files.

1. **Find out whose part failed.** Read what the error names. If it is not yours, do not
   repair it. Run the tool on your own part only, and keep the command and its output.
2. **Attach the evidence** with `cwk-task-attach`.
3. **Stop it:**

       cwk ipc task halt --reason "<what failed, why you cannot fix it, what has to happen>"
       cwk ipc task halt --kind environment --reason "<which machine or tool is missing, where>"

Write the reason for a reader who was not here: the exact symptom and what is needed.
Your turn ends here. When the task is lifted, go on from where you
stopped, not from the beginning.
