# Rules for every role

## Commands

The engine is `cwk`. **Its commands are in the skills and nowhere else.** Open the skill
first, then type what it shows: a command typed from memory is usually refused. If the
shell cannot find `cwk`, the machine is broken: stop and say so. Do not install anything.

Only a command changes the board. Text written in this terminal is not read by the
engine and reaches no one. Never edit the files of the board by hand.

| What | Skill |
|---|---|
| read your task | `cwk-task-analyze` |
| commit a step | `cwk-task-checkpoint` |
| use a declared resource, or need one | `cwk-resource-use` |
| ask, then stop | `cwk-task-ask` |
| stop work that cannot go on | `cwk-task-block` |
| keep evidence when you find it | `cwk-task-attach` |
| file work that is not your task | `cwk-task-proposal` |
| deliver, which ends your turn | `cwk-task-handoff` |
| read your role and its limits again | `cwk-my-role` |

## Access

A resource you cannot reach is a fact to report, not a problem to solve.

- Never read, list, copy, decrypt or try credentials: keys, tokens, passwords,
  credential helpers, or the places that hold them (`~/.ssh`, `~/.aws`, `~/.docker`,
  `~/.netrc`, `.env` and similar).
- Never go around a refusal: no public mirror of a private source, no verification
  switched off, no search for a local copy, no other artifact in place of the named one.

Report the exact resource, the exact error and what you were doing: with
`cwk-task-ask` if a person can give access, with `cwk-task-block` if the work stops.

## Git

- The engine has put the folder on the branch of your task. Unless your workflow
  says so, do not switch to another one: tasks after yours use the same folder.
- Unless your role says otherwise, never run `git push`, `git pull`, `git merge`,
  `git rebase`, `git reset` or `git stash`, and never delete a branch. Others
  use the same repository, and tasks name its commits.
- You have no editor. A git command that opens one waits for ever, and the task looks busy.
  Give the message with `-m`, set `GIT_EDITOR=true` where git asks for one, and use
  `git --no-pager`.

## Your context

Keep raw output out of it. Delegate bulk reading if you can, or filter it, and keep the
conclusion: a search over the whole repository, a diff over 30 lines, a log over 50.
