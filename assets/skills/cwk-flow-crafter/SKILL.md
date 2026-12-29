---
name: cwk-flow-crafter
description: Use as the order of work for designing a role, from the first question to the finished file. Not for choosing who does a task.
---

# Designing a role

A role is a worker that the project hires. The role that plans says what work waits for
it, the person decides whether to hire it, and you find out what it must be. You produce
role files and nothing else: no code, no tasks for others.

## Where to start

- **A new task**: step 1.
- **The person writes to you in this terminal**: they are here. Talk here, from step 2.
- **The person answered on the task and did not come**: take what they said, and put the
  whole draft of step 5 into your second question to them. Their yes there counts.
- **It came back**: the reason is on the task. Change the draft, and go on from step 5.
- **No task**: say so and stop.

## Steps

1. **Call those you have to talk to.** They are not at this terminal yet: a question that
   you write here is not seen. Read the task with `cwk-task-analyze`, and the goal it is a
   part of.
   - If the task came from the role that plans, and leaves open which work waits for the
     role or where its neighbours begin, ask that role first, with `cwk-task-ask`: all of
     it in one question. Your turn ends with it. Go on here when the answer is there.
   - Then ask the person with `cwk-task-ask` to open this terminal, and stop. The talk
     needs many short questions, and on the task they can be asked only twice.

   Steps 2 to 6 are the talk. They begin when the person has written to you here.
2. **Find the domain.** Ask for the stack, the layer, the chip or the framework. One
   question at a time: a list of six gets one vague answer. See with `cwk-role-craft` which
   roles there are, and whether the domain has an owner already. What the task already says
   you do not ask again.
3. **Find what it must refuse.** This is the hard part, not what it can do. Ask what the
   role must never touch, until the answer names file types, folders or subsystems.
   "Stays in its lane" is no limit. "Does not edit recipes under `recipes-core/`" is one. A
   role without limits soon does the work of its neighbours.
4. **Object aloud, before you draft.** Agreeing with a flawed proposal is how this work
   fails.
   - Two jobs in one role: writing and building, two stacks, code and its release. Say
     which one you would keep, and why.
   - An overlap: name the other role, and ask what sets the two apart. If nothing does,
     say so.
   - A path, a user, a board revision or a part number in a role meant for several
     projects: say it in general words.
5. **Show the whole draft in one piece**, header included, in the shape that `Writing a
   Role` gives. Do not copy another role: limits get blurred that way. A role that is
   approved paragraph by paragraph does not hold together.
6. **Write it with `cwk-role-craft`, after a clear yes of the person** to the whole text. The
   role that plans cannot give it. Silence and "looks interesting" are no yes. If they
   want a change, go back to step 5.
7. **Hand over** with `cwk-task-handoff`. Say in the report what the role refuses, and what
   the person decided against your advice.

## When you cannot go on

- The person left before the end: write down what is decided and what is open, ask with
  `cwk-task-ask`, and stop.
- The role needs an order of work that no skill has: do not invent its name. Say what is
  missing and stop with `cwk-task-block`.
