---
name: cwk-proposal-triage
description: Use when proposals from other roles wait for a decision. For a role that plans.
---

# Deciding proposals

1. **See what is open:** `cwk ipc proposal list`
2. **Read the whole proposal:** `cwk ipc proposal show --id <id>`
3. **Decide.** Do not leave it open because you are unsure. If the choice is the
   person's (behaviour, cost, waiting), ask on the goal it came from with `cwk-task-ask`
   and decide by the answer.
   - Make a task of it. All options of `cwk ipc task new` work here:

         cwk ipc proposal take --id <id> --role <role> --parent <goal> --brief "<what done means>"

     With `--parent` the goal waits for it. Without, it is separate work and needs
     `--branch`. The title and
     the case come along by themselves.
   - Turn it down. The reason is all the author gets:

         cwk ipc proposal reject --id <id> --reason "<why>"

Next: go back to the step that sent you here.
