---
name: cwk-task-lift
description: Use when a stopped task waits for your decision, to let it go on once its cause is gone. For a role that plans.
---

# Letting a stopped task go on

A lift carries no text. The agent goes on with the task as it stands, so a cause that is
still there stops it again.

1. **Read why it stopped:** `cwk ipc task show --id <id>`. The reason and the evidence
   are on the task.
2. **Have the cause removed first**, as your workflow says: a repair by the role whose
   part failed, an act of the person, a missing input delivered.
3. **See that it is gone.** Read the result that removed it, not only that the work was
   ordered.
4. **Lift it:**

       cwk ipc task lift --id <id>

If the task itself was wrong, a lift does not help: give it up and make it again with
`cwk-task-create`.

Next: go back to the step that sent you here.
