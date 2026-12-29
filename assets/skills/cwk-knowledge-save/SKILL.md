---
name: cwk-knowledge-save
description: Use when you found out something that took time and is true beyond this task, such as a chip quirk, a timing limit or a workaround. If you plan, also when another role has to know something for all its later tasks.
---

# Writing a note

Write what cost you time and would cost the next session the same: a symptom whose cause
was elsewhere, a value that must be exact and why, a workaround. Do not write what the
code or the datasheet says, or what only this task needed.

1. **Look for a note on the same component:** `cwk ipc knowledge list`. If there is one,
   read it and extend it. Writing to a topic replaces its whole text.
2. **Write it** for a reader who was not here. Quote errors exactly:

```
cwk ipc knowledge write --id <topic> - <<'NOTE'
## <component>
- **Symptom:** the exact error or behaviour
- **Cause:** why it happens, on which version or revision
- **Fix:** the exact value or change
NOTE
```

3. **Read it back:** `cwk ipc knowledge show --id <topic>`

**For another role, only if you plan.** A role does not see the notes of the others. When
the person tells you something that the developer has to know, a note of your own does not
reach them. Add `--role <role>` to each of the three commands, the list included: what the
role wrote itself is lost if you replace its note unread. What only one task needs belongs
in the brief of that task.

```
cwk ipc knowledge list --role <role>
cwk ipc knowledge show --id <topic> --role <role>
cwk ipc knowledge write --id <topic> --role <role> "<text>"
```

Next: go back to the step that sent you here.
