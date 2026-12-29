---
name: cwk-task-answer
description: Use when a question from another role waits for your role. For a role that plans. Not for a question that was asked of the person.
---

# Answering a question

The task stands still until you answer, and its author reads nothing but the answer.

1. **Read the question where it was asked:** `cwk ipc task show --id <id>`. Read the
   evidence it names and the goal the task is a part of.
2. **Find out whose decision it is.**
   - The plan, the order, which of two ways fits the goal, a change by another role:
     yours.
   - Access, an act at the bench, money, a deadline, what the person wants: theirs. Ask
     them on your goal with `cwk-task-ask`, and answer here when you have their words.
   - You do not know: say so in the answer, and what to find out first. Do not guess.
3. **Answer:**

       cwk ipc task answer --id <id> --text "<the decision, and why>"

   Answer every point that was asked. For a long text use `--text -` and pipe it in.

If the answer changes what the task has to deliver, do not answer: give the task up and
make it again with `cwk-task-create`.

Next: go back to the step that sent you here.
