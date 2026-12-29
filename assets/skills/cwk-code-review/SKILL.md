---
name: cwk-code-review
description: Use when auditing a change, as its reviewer or as its author before handing over.
---

# Auditing a change

1. **Read the change, not the report about it:** `git diff <base>...HEAD`. Read the
   rules it is held to as well: the project's `AGENTS.md` and what it points at.
2. **Run what the change is supposed to control.** Reading does not show what is
   missing. Take the edge cases (empty and full, the last allowed time and one more,
   the second round of a loop) and put them through the real program, not through a
   copy you build yourself. Report what came out.
3. **Look for what must never pass:**
   - a built file patched by hand (`.ko`, ELF): change the source;
   - a check, warning or test switched off without the cause written down;
   - work in the wrong layer: an application in a board support layer, a machine's
     value in a distro policy;
   - a value without a source: a path, bus number, GPIO, credential or size that is
     not from a datasheet, a schematic or a measurement;
   - build output in the repository.
4. **Compare it with the task.** Is every promised contract there? Does it need
   something that exists only after a build or an install? Is anything true only on
   this machine?
5. **Look for what was changed in one place and not in the next one.** Search for every
   use of what was removed. Put a new rule beside the closest existing one and compare
   what each of them covers. Read new names beside the names already there.
6. **Read new tests as claims.** Would the test fail if the change were broken? A test
   that builds by hand the state it then checks proves nothing about the program.
7. **Sort the findings:**
   - **blocks**: anything from step 3, does not build or boot, does not do what was
     promised, states a value as proven when it is not;
   - **note**: naming, arrangement, taste. Say that it does not block.
8. **Write each finding so that it can be acted on:** file and line, what is wrong, what
   would be right. Say also what you checked and found clean.

The author fixes their own findings now. The reviewer never edits the change: say in
words what would be right, and leave the edit to the author.

Next: go back to the step that sent you here.
