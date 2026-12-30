---
name: cwk-task-handoff
description: Use when the work is done and before you type `cwk ipc task hand-off`, for a verdict too.
---

# Handing the work over

1. **Check the result** as far as your role may: build, run the tests, look at the target.
2. **If you changed files, have the change reviewed by a subagent** before you hand over. A
   fault found here costs minutes; found later, it costs a whole round.
   - Start a new subagent with a clean context, not a copy of yourself: you do not see your
     own mistakes. Give it only this:

     > Open the skill `cwk-code-review` and audit a change with it. The task:
     > `cwk ipc task show --id <your task>`. The change: `git diff <commit before your
     > work>..HEAD`. Only read and run: do not edit files and run no other `cwk` command.
     > Answer with the findings, file and line for each, and what you ran.

     Do not tell it what you think of the change.
   - Wait for its answer. Fix what blocks, and commit it with `cwk-task-checkpoint`. Test
     the fixes yourself and hand over. Have it reviewed a second time only if the fixes
     replaced the approach, and never a third time: what
     is left then goes into the report.
   - If you cannot start a subagent, do the review yourself with `cwk-code-review`, and say so
     in the report.
3. **Save what will be useful later** with `cwk-knowledge-save`.
4. **Attach what the report relies on** (test run, log, measurement) with
   `cwk-task-attach`.
5. **If the task holds a declared resource, leave it ready for the next task**, as
   `cwk-resource-use` says.
6. **Hand over**, with everything committed: what you changed and each new file you
   deliver. Files that git ignores need no commit. Every line of the report is required:

```
cwk ipc task hand-off --delivers "<name>=<value>" --how <code|hand|outside> \
  --source "<where from>" --report - <<'REPORT'
Did: <what you did or examined, findings first>
Checked: <what you ran, at which commit, and what came out>
Self-review: <by a subagent or by yourself; each finding and what you did about it; or "no files changed">
Not done: <what is left or was not checked, or "nothing">
REPORT
```

For a verdict, the options are exactly these, and the reasons go in the report:

```
--delivers "result=pass" --how hand --source "<what you ran or read, at which commit>"
```

Rules:
- While a question on the task has no answer, nothing is handed over. End your turn: the
  answer comes to you.
- Deliver every contract the task lists and no other, `--delivers` once for each.
  Something extra goes in the report. Without contracts, leave out `--delivers`, `--how`
  and `--source`.
- The value has to fit the type: a `file` or `dir` is a path from the folder you work
  in that exists, `bool` is `true` or `false`. A list is separated by commas, or is a JSON array
  when a value holds a comma.
- A verdict is `pass` or `fail`, one word. A `fail` is finished work.
- Deliver only what you made or observed. A value that needs a build or an install you did
  not run belongs to the task that runs it.
- `--how`: `code` - a program made it, needs a checkpoint first; `hand` - you decided or
  judged it; `outside` - a datasheet, a vendor, a bench.
- `--source` names something another person can open or repeat, not your own output.
- A check on this machine is not a check on the target. Say which one you did.

Your turn ends here. If the work comes back, you are told why.
