[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Work in the room

This page picks up where [your first goal](../getting-started/first-goal.md) ends: what to tell the architect, and what to leave to it.

## Say what, not how

The architect needs two things from you: what you want, and how you will know that it is right.

| Instead of | Say |
| :--- | :--- |
| "Refactor the lock code." | "The lock code has two copies of the timing. I want one, and the tests as they are." |
| "Make it faster." | "The door opens after 3 seconds. I want it under 1, measured on the bench." |
| "Create three tasks for the radio." | "The radio loses the phone after a minute. Find out why, then we talk." |

If you do not know yet, say so. Finding out can be a task in itself.

## Check the plan before it runs

`cwk board` shows it:

![The board: the goal doo-0001 with five tasks beneath it. The motor is ready, and each of the others waits for the one before it](../images/plan.svg)

Is the work checked by a second agent? Is anything waiting without a reason? Is a task so large that you would not want to review it? Tell the architect. Until a task has started, changing it costs nothing.

If the motor is running, work starts as soon as it is on the board. To discuss a plan first, start the motor afterwards.

## While they work

You do not have to stay. When you come back, these are useful things to say:

- "What is going on?"
- "Why was the radio sent back?"
- "I need the bench this afternoon. What can continue without it?"
- "I've changed my mind about the timeout."
- "What did the reviewer find that we haven't planned for yet?"

The motor keeps the architect informed, so news may come up while you are talking. Decisions that only you can make stay on the board under *Waiting for you*. Answer questions and accept work with [`cwk answer`](answer-and-accept.md) in another terminal.

## When it goes wrong

- **You agreed on something, but it is not on the board.** It does not count yet. Ask the architect to add it.
- **The architect is stuck on a wrong idea.** Start again with `cwk room --fresh`. The new architect knows the board, but not the conversation.
- **It starts writing code.** Remind it that code is another role's job.

For what the room is and what is kept from it, see [The room](../concepts/room.md).
