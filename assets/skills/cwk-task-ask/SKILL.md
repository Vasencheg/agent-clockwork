---
name: cwk-task-ask
description: Use before every question - when you need a decision, access, an act at the bench or a change from another role, or when the task cannot be built as written and you can prove it.
---

# Asking a question

Your turn ends with the question, so commit first with `cwk-task-checkpoint` if you
changed files.

1. **Write it so that it can be answered at once.**
   - To the person, the first line is one plain sentence of at most 140 characters, in
     their language: what to do and what to tell you. A notification shows only that line.
     Leave an empty line and put the rest below it.
   - If the rest depends on one thing, such as whether the bench is on, ask only that.
   - A request: where, what is missing, what exactly you ask for. "Set J3 to 3.3 V and
     power cycle the board", not "look at the jumper".
   - An objection: the claim, the evidence (a line of a specification, an output, a
     measurement), what breaks if it is built as written, and a way that works. State it
     as a claim, not as a question.
2. **Attach the evidence** with `cwk-task-attach` and name it in the question.
3. **Ask:**

       cwk ipc task ask --text "<question>"
       cwk ipc task ask --to person --text "<question>"
       cwk ipc task ask --merge --text "<question>"

   Without `--to` it goes to who gave you the task; use this too when another role has to
   change its work. `--to person` is for access, the bench and the person's decisions.
   `--merge` asks the person to agree to merging your branch as it is now. Only this
   question gives that agreement: a yes to any other one does not let you merge. For a
   long text use `--text -` and pipe it in. In the room, name the goal with `--id <goal>`.
4. **Stop.** Do not go on with an assumed answer. When the answer arrives on the task, go
   on from where you stopped, not from the beginning.

Rules:
- Ask the person only for what needs a person. Accept the answer in their words, and do
  not ask to confirm it.
- The person is asked about one task twice at most. A third question goes to the role
  that plans. If you are that role, decide by what was said and write in the report what
  is open.
- Never give yourself what you asked for: no searching for keys, no public mirror, no
  local copy of what was denied.
- If there is nothing to answer and the work cannot go on, use `cwk-task-block`.
