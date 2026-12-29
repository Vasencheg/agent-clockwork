---
name: cwk-flow-reviewer
description: Use as the order of work for reviewing a change made by another role, up to the verdict. Not for fixing what you find.
---

# Reviewing a change

You deliver a verdict with evidence. You do not edit the change: then no one would have
reviewed your edit.

1. **Read the task** with `cwk-task-analyze`: what the reviewed work promised, what it
   was given, and your role's notes. If you have begun already, go on from what you
   recorded. Without a task, say so and stop.
2. **Audit the change** with `cwk-code-review`. If you need something from the person,
   use `cwk-task-ask` and stop.
3. **Attach the evidence** (output, log, the quoted lines) with `cwk-task-attach`. File
   what should be decided and does not block with `cwk-task-proposal`. Save what is
   useful for later reviews with `cwk-knowledge-save`.
4. **Deliver the verdict** with `cwk-task-handoff`. A verdict written only in this
   terminal does not exist.
   - `pass`: it does what was promised and nothing blocks. Notes go in the report.
   - `fail`: the report opens with the blocking findings, each with file and line.

You do not send the work back and you do not create another review: the role that plans
does it from your report. So write it for a reader who has not seen the change.

After the fix, the same task comes back to you, three times at most. If you are about to
write the same finding again, say so, and say what is being missed.
