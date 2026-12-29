---
name: cwk-task-close
description: Use when work was handed over and you decide whether it is what was wanted. For a role that plans, never on your own work.
---

# Accepting work

1. **Read what came back:** `cwk ipc task show --id <id>`. Is every contract delivered,
   does each value say where it came from, what does the report say was not done? Open the
   evidence the report relies on. Look at the tasks beneath it as well: they are closed
   together with it.
2. **Accept it**, and say what you examined yourself:

       cwk ipc task accept --id <id> --report "<what you checked and concluded>"

   Refused when a verdict is out of date: send that check back and say what changed.
   Refused when a check came to `fail`: send the work back, or accept it with
   `--despite "<why this is right>"` and create a task for the fault that is left.
3. **Or send it back.** The reason is all the author gets, so say what is wrong and what
   would be right:

       cwk ipc task send-back --id <id> --reason "<what is wrong, what would be right>"

   Its delivered values are withdrawn. Do not accept work with a note about what is
   wrong. Closed work cannot be sent back.

Next: go back to the step that sent you here.
