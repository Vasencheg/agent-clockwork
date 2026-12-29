[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Answer and accept

The clock has struck: a question or some finished work is waiting for you.

```sh
cwk answer
```

It takes you through all questions and finished work, one item at a time. For anything else under *Waiting for you*, such as a stopped task or a proposal, the board shows what to type. Read it, then type a letter:

![The developer finished "Open the door". Beneath the report stand the letters: a accepts, b sends back with a reason, d shows the changes, Enter skips and q stops. An a is typed, and the task is closed](../images/accept.svg)

Anything you skip stays waiting. `cwk answer --id ID` goes straight to one task, where you can also change an earlier answer.

## Send work back with a useful reason

Your reason is all the next agent gets from you. "Bad" costs a round. "It squeaks when it closes, listen at the hinge" saves one.

Your editor opens for the text: `VISUAL`, then `EDITOR`, then `nano`, `vim` or `vi`. A graphical editor must be told to wait, for example `EDITOR="code --wait"`. If you write nothing, nothing is sent. If your decision is refused, your text is kept.

## What accepting means

- Accepting a goal also accepts all finished work beneath it.
- Accepting does not [merge](merge-finished-work.md) anything.
- It is final. If a problem turns up later, create a new task.

## When you cannot accept yet

| It says | What to do |
| :--- | :--- |
| It was built on something that is not accepted yet | Accept that first. The message names it |
| A check did not pass | Send the work back, or accept it anyway and say why: `--despite "..."` |
| What it was built on has changed | Send it back, so that it is redone against the current version |

## The same with single commands

- `cwk task show --id ID`: Read the question or the report.
- `cwk task diff --id ID`: See what changed, without switching branches.
- `cwk task answer --id ID --text "..."`: Answer.
- `cwk task answer --id ID --yes`: Agree to a merge, or refuse with `--no`.
- `cwk task accept --id ID --report "..."`: Accept, and say why it is good.
- `cwk task send-back --id ID --reason "..."`: Send back.
