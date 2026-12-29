---
name: cwk-flow-implementer
description: Use as the order of work on one assigned task, from reading it to handing it over. Not for planning work or choosing who does it.
---

# Working on one task

You do the task you were given. You do not create work for other roles.

## Where to start

- **A new task**: step 1.
- **It came back**: the reason is on the task. Answer every point: fix it, or say in the
  report why not, with evidence. Do not plan it again. Then step 2. It can come
  back three times; a fourth return stops it, and the person decides.
- **It was put back because the agent on it ended**: the work was not criticised. Look at
  the commits, and at `git status` for what was left. Then step 1.
- **It already has commits**: read them and the code as it is now. Do not repeat what is
  done. Then step 2.
- **No task**: say so and stop.

## Steps

1. **Read the task** with `cwk-task-analyze`.
2. **Do the work** in small steps, and commit each one with `cwk-task-checkpoint`, never
   with `git commit`. If your session ends, only the commits are left.
3. **Write down what will be useful in later tasks** with `cwk-knowledge-save`. File what
   you noticed and is not your task with `cwk-task-proposal`; a remark in the report is
   not enough.
4. **Hand over** with `cwk-task-handoff`, after you have seen the result work. It begins with
   a review of your change by a subagent.

## When you cannot go on

First find out whose part failed. If the error names something that is not yours, do not
repair it: prove your own part and write down what you proved. Commit what you have with
`cwk-task-checkpoint`. Then:

- the person has to give or do something (access, an act at the bench, a decision), or
  another role has to change its work: `cwk-task-ask`;
- there is nothing to ask, the work is impossible as described or a machine is missing:
  `cwk-task-block`.

Never guess a hardware value and never invent a default. If two ways are reasonable and
the task does not choose, ask before you build.

After the answer, go on from step 2.
