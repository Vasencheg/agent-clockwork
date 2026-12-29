[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Getting started

# Your first goal

By the end of this page a small crew will have built something for you, and you will have accepted it. You type a few commands. The rest is conversation.

Our example is a door that opens from your phone. Use an idea of your own, but pick a small one: the first time, you want to see the whole clock turn. No idea at hand? Copy [the clock that does not strike yet](../../examples/clock/README.md), a small project with everything prepared.

> [!NOTE]
> The `developer` that comes with `cwk` works in any language. If your project needs a specialist, you can create [a new role](../concepts/roles.md) in step 2.

## 1. Put a board into your project

```console
$ cd door
$ cwk init
✓ board at .agent-clockwork
· work starts from branch main
· new tasks are named doo-…
· the board is kept in git, on its own branch agent-clockwork
...
· next: cwk room, to plan the work
```

Your project must be a git repository with at least one commit. The board is the face of the clock: it shows everything the crew is doing.

Your files stay as they are. Git gets one new branch, `agent-clockwork`, which holds the board, and a hook that prevents it from being pushed along with your code.

## 2. Talk to the architect

```sh
cwk room
```

A terminal opens with an agent in it. This is a real agent, running on your account.

Say what you want in your own words. Then say how you will know that it works. The second part matters most: all later checks are measured against it.

A conversation might go like this (we made this one up):

> **You:** I want to open the door from my phone.
>
> **Architect:** Over Bluetooth or over the network? And what does "it works" mean to you: a test that passes, or a door that moves?
>
> **You:** Bluetooth. And the door has to move, I want to see it.
>
> **Architect:** Then I suggest five tasks: the motor, the radio, a review, a trial on the real door with you standing by, and the merge. Shall I put them on the board?
>
> **You:** Go ahead.

The architect now writes the tasks on the board. You do not have to type any of them.

Look at the board in a second terminal, with `cwk board`:

![The board: the goal doo-0001 with five tasks beneath it. The motor is ready, and each of the others waits for the one before it](../images/plan.svg)

On your board, task names end in four random characters, such as `doo-7fda`. We number them here to make them easier to follow.

These are the gears, and you can see which one drives which. If you don't like the plan, say so in the room. Nothing has started yet.

Leave the room with `Ctrl+\`. The architect stays there and keeps working.

### No role for your project?

If no role fits your project, the architect tells you. If you agree to a new one, `role-crafter` gets the job of writing it. Once the motor is running, it asks you to join it for a conversation, shows you its draft, and saves nothing without your approval. Then the architect plans the rest.

## 3. Wind it up

```sh
cwk motor start
cwk board --watch
```

The motor starts an agent for each task that is ready, and the next one when that work is handed over. Agents work in a separate folder, so your project folder remains yours. They see only what you have committed.

Curious? `cwk room --id doo-0002` lets you look over an agent's shoulder. `Ctrl+\` takes you out again.

Otherwise, this is a good moment for a coffee.

## 4. When it strikes

You get a desktop notification, and the board shows it too:

![Under "Waiting for you" the device-tester of doo-0005 asks: Please stand at the door. Did it open?](../images/question.svg)

```sh
cwk answer
```

It takes you through all questions and finished work, one item at a time. Answer a question, accept the work, or send it back and say what is wrong. The next agent reads your reason, so "it squeaks when it closes" helps more than "bad".

## 5. Say yes

The last question is about your main branch:

![Under "Waiting for you" the integrator of doo-0006 asks: All checks passed. Merge the lock into main?](../images/merge-question.svg)

Your yes applies only to the exact commit you were asked about. Without it, `cwk` stops `claude` and `agy` from merging into the main branch. `cwk` pushes nothing, and none of the included roles may push: that is up to you.

## 6. Let it rest

```sh
cwk motor stop
```

Agents that are working finish what they are doing, and nothing new starts. The board stays. Tomorrow you type `cwk room` and pick up where you left off.

## Where to go now

- [How it works](../concepts/how-it-works.md): what you have just seen, and what the parts are called.
- [Work in the room](../guides/plan-in-the-room.md): how to get the most out of the architect.
- [Choose agents and models](../guides/choose-agents.md): a strong model to plan, a cheaper one to build.
- [When work stands still](../guides/when-work-stands-still.md): for the day the clock stops ticking.
