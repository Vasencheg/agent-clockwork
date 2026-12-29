---
name: cwk-role-craft
description: Use when you need to see which roles there are before you design one, and when the person agreed to a draft and the role file has to be written and checked. For the role that designs roles.
---

# Writing a role file

1. **See which roles there are:** `cwk ipc role list`. If one covers most of the domain, a
   changed copy of it may be better than a new role: a file of the project replaces the
   role of the same name. The person chooses.
2. **Fill in the header.** `Writing a Role` in your documents has the shape and says what
   each field decides. Each one is a decision:
   - `flow`: one that exists. In your list of skills its description begins with "Use as
     the order of work". Without it the role has no order of work.
   - `skills`: every skill that the flow names, and no others.
   - `documents`: `cwk-task-model` and `cwk-escalation` at least. Rules of the project that
     are too long for the role can be a document too: `$CWK_BOARD/documents/<name>.md`, with
     a heading. Its name does not begin with `cwk-`.
   - `plans`: `true` only for a role that divides goals and accepts work.
3. **Write the file** as `$CWK_BOARD/roles/<name>.md`, with the text the person agreed to
   and nothing changed. It holds for this project. Roles and
   documents are the only files of the board that you write by hand. Do not commit them.
4. **Check it:** `cwk ipc role check --id <name>`. It refuses a file that cannot be read, a
   role without a `flow`, and a name with `cwk-` that does not exist. Correct the file until
   it passes: no task can be given to a role that is refused here. A warning names a skill or
   a document of the project that was not found: see that it is spelt right. Then compare
   `skills` with what the flow names. The check does not do that.

Next: go back to the step that sent you here.
