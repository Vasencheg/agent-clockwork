---
name: cwk-resource-use
description: Use before you touch a declared resource, whether your task holds it or not, and when the work turns out to need one that your task does not hold.
---

# Working with a declared resource

A declared resource is anything of which there are only a few: a device, a licence, a
file, a heavy build. Tasks wait for it in turn. `cwk ipc task show` names what your task
holds and what it does not. The description tells you what the resource is.

**You are in the room, where you have no task:**

1. **See what is declared** and who has it: `cwk ipc resource list`.
2. **Do not use one yourself, a free one neither.** Nothing marks it as taken by you, so
   the motor can give it to a task while you work with it.
3. **Create a task that takes it** (`cwk-task-create`, `--takes <name>`) if the work can
   be done by a role.
4. **Ask the person to take it** if you need it in this talk. They type
   `cwk resource hold --id <name>` in another terminal, and no task gets it until they
   type `cwk resource release --id <name>`. Check the list before you start, and remind
   them to release it when you are done.

**Your task does not hold it:**

1. **Leave it alone**, even if nothing stops you and even if the task asks for it. Another
   task or the person may be in the middle of using it.
2. **Do the part of the work that does not need it**, and commit it with
   `cwk-task-checkpoint`.
3. **Stop the task** as `cwk-task-block` says:

       cwk ipc task halt --reason "The work needs <name>, which this task does not hold: <what for>. Done so far: <what>. Make a task that takes <name>."

   Do not ask for permission instead. A resource cannot be added to a task, so a "yes"
   would not give you a turn.

**Your task holds it:**

1. **Check that it works** before you build on it. If it is missing or broken, use
   `cwk-task-block`.
2. **Do not keep others waiting.** You hold it until the work is handed over, also while
   you wait for an answer. Finish what needs no answer, and ask after that.
3. **Leave it ready for the next task** before you hand over: end the programs you started
   that use it, and undo what you changed only to do the work. What you cannot undo goes
   in the report.

Next: go back to the step that sent you here.
