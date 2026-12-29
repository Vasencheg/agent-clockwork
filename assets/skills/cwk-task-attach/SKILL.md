---
name: cwk-task-attach
description: Use when an output is evidence, such as a failing log, a trace, a console capture or a test run.
---

# Attaching evidence

Attach it when you find it, not when you finish, and always before you ask, stop or hand
over.

1. **Cut it down** to the part that shows the finding: the failing step, the error and a
   little around it, 20 to 40 lines. An empty file is refused. A capture
   that cannot be taken again is kept whole.
2. **Attach it**, from a file or from a command:

       cwk ipc task attach --name build-error.log --file build/tmp/log.do_compile
       python3 -m pytest -q 2>&1 | cwk ipc task attach --name test-run.log

3. **Name it** in the report, the question or the reason, and say what it shows.

A file copied into a folder by hand is not attached: the board does not show it.

Next: go back to the step that sent you here.
