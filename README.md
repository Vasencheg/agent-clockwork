# Agent Clockwork

![Wind it up and let it run.](docs/images/slogan.svg)

One coding agent is a helper. Five of them are five terminals, and you are the one who keeps them all turning.

Agent Clockwork turns the coding agents you already have into a crew, in your terminal and on your own accounts. It works with `claude`, `opencode` and `agy` today, and others will follow. You sit down with an architect and say what you want and how you will know it works. The architect splits it up and hands out the tasks. One agent builds, another checks, and whatever is not good enough goes back. You go and have a coffee. The clock strikes when it needs you.

![A goal on the board: agents build it one after the other, a review sends work back, a tester asks the person, and the person agrees to the merge](docs/images/one-goal.svg)

## Why clockwork?

In a clock, nobody tells each gear when to move. The gears are cut to fit, and once the clock is wound up, one turns the next. Work with agents can run in the same way: plan it so that the pieces fit, then let it go.

Say you want a door that locks itself. You tell the architect, who is the watchmaker here and cuts three gears: build the lock, review it, merge it. Their teeth decide which one drives which: the review needs the code of the lock, and the merge needs a review that passed.

You wind it up. The first gear turns: an agent builds the lock. When it hands over the code, the teeth catch and the review starts. If the review finds a fault, the first gear has to turn once more. If everything is fine, the last gear moves, and the clock strikes: may this go into your main branch?

The comparison ends in one place. A clock is always right and agents are not. That is why their work is checked, and why the clock calls you before anything gets into your main branch. [How it works](docs/concepts/how-it-works.md) shows every part of the clock and what it is called here.

## How it turns

```mermaid
flowchart TD
    you([You]) <-->|"talk in the room"| architect["Architect"]
    architect -->|"plans, accepts"| board[("Board")]
    board -->|"what is ready"| motor["Motor"]
    motor -->|"starts"| agent["An agent for each task,<br/>on a branch of its own"]
    agent -->|"asks, hands over"| board
    motor -->|"calls"| you
    you -->|"answer, accept"| board
```

There is nothing to host and nothing to sign up for. Agent Clockwork is a single program, and the board is a folder of plain files in your project. You can read it, search it and keep it in git.

## What is in the case

### You and the crew

**One conversation, a whole crew.** You talk with the architect in the [room](docs/concepts/room.md), and the architect deals with everybody else. Argue, change your mind, ask how it is going. The others are busy working.

**It asks and does not guess.** An agent that is missing an answer puts a question on the board: for the architect if it is about the plan, for you if only you can know. While its task waits, another can run. You answer everything in one go, with [`cwk answer`](docs/guides/answer-and-accept.md).

**Your folder stays yours.** Agents work on their tasks in a separate git worktree, on a branch for each goal and never on your main branch. Nothing switches your branch while you work, and your uncommitted changes are in nobody's way. Your `.gitignore` is not touched, and the [board](docs/guides/board-in-git.md) has its own branch. Only the architect joins you in the project folder.

### How the work runs

**The gears fit.** Each task says what it will [deliver](docs/concepts/contracts.md): a file, a number, a verdict. The next one names what it needs from that, and starts as soon as it is there. Nobody has to ask "are you done yet?", and a need that nobody can meet is refused while you are still planning.

**It knows when to stop.** When a gear slips, the work goes back with the reason. If it is sent back a fourth time, the clock stops that gear and calls you, instead of grinding through your limits all night.

**An agent may die. The work does not.** A terminal crashes, a laptop is closed. The motor notices that an agent is gone, puts its task back in the queue and starts another one, which continues from the last commit on the branch.

**One bench, one at a time.** A board on your desk, a licence, a build that eats all your memory: declare it as a [resource](docs/concepts/slots-and-resources.md), and agents queue for it, [across all your projects](docs/guides/share-a-bench.md) if you like. You can also reserve it for yourself, and they wait.

**It knows that it has no hands.** When a job needs fingers on a real device, the `device-tester` asks for yours: press this, look at that, what do you see?

**"Done" is a thing, not a word.** These are not requests in a prompt. The program refuses:

| An agent wants to | Agent Clockwork says no |
| :--- | :--- |
| hand over work with uncommitted changes | until they are committed |
| hand over without the file it promised | until the file exists |
| accept its own work | always: somebody else has to look |
| rely on a review of an older version | the review is out of date and has to be redone |
| merge into your main branch | until you agree to that exact commit |

### What stays

**Close the chat. Nothing is lost.** What was agreed, what was done and why is all on the [board](docs/concepts/how-it-works.md), in plain files next to your code. Tomorrow another agent can take over, even one from a different vendor, and carry on.

**What one finds out, the next one knows.** After half a day of measuring, an agent finds that the ADC needs 16 samples. It adds this to the [knowledge](docs/concepts/knowledge.md) of its role, and every later agent in that role has it. You can add what you know yourself. The crew learns your project, so you do not have to explain it again every morning.

**Good ideas neither get lost nor get out of hand.** An agent fixing the lock notices that the hinge is dry. It does not just oil it. It files a [proposal](docs/guides/decide-on-proposals.md) and carries on with the lock. You or the architect decide, and a goal is not finished while one of its proposals is still open.

### Who does it

**Clever ones think, cheap ones do.** Give the architect your strongest model, and let a cheaper one turn the screws. `claude`, `opencode` and `agy` can work on the [same goal](docs/guides/choose-agents.md) and pass results to each other through the board.

**No role for your stack? Create one.** Every agent works in a role, and `role-crafter` writes new ones together with you. It is the crew's headhunter, except that you are the one being interviewed: what is the work, and what must this role never touch? You read [the role](docs/guides/write-a-role.md) before anybody works in it. The included roles are yours to [change](docs/concepts/roles.md) too, and your project's `AGENTS.md` applies to the whole crew.

## Wind it up

At the terminal, Agent Clockwork is called `cwk`: **c**lock**w**or**k**, in three letters.

```sh
cwk init           # put a board into your project
cwk room           # talk it over with the architect
cwk motor start    # wind it up
```

And when the clock strikes:

```sh
cwk answer         # its questions and its finished work, one by one
```

[**Your first goal**](docs/getting-started/first-goal.md) walks you through it. Everything else is in the [documentation](docs/README.md).

## Get it

You need Linux, git, [`hc`](https://herdr.dev/core/) for the terminals of the agents, and at least one [agent program](docs/reference/agent-programs.md) that is signed in.

```sh
curl -fsSL https://github.com/Vasencheg/agent-clockwork/releases/latest/download/cwk-$(uname -m)-linux.tar.gz | tar -xz
install -D -m 755 cwk-$(uname -m)-linux/cwk ~/.local/bin/cwk
```

You can also [build it yourself](docs/getting-started/installation.md) with Rust.

**Want to see it run?** [A clock that does not strike yet](examples/clock/README.md) is a small project to copy. A crew teaches it to strike, asks you one question on the way, and merges once you agree.

**Just want to look?** None of this starts an agent or costs a token. In one of your git repositories:

```sh
cwk init
cwk task new "Open the door" --role developer --branch feat/door
cwk board          # there it is
cwk motor next     # what would start now, if you started the motor
```

If you do not like it, [take it out again](docs/guides/remove.md#remove-it-from-a-project).

> [!WARNING]
> Agents work here without asking you before each command. That is what lets you leave the room, but it also means that they can run anything you can run. Agent Clockwork stops them from pushing or merging without permission, but it is not a cage. [Read this first](docs/getting-started/installation.md#know-this-first).

## The agents it works with

| Program | Developer | Support |
| :--- | :--- | :--- |
| [Claude Code](https://code.claude.com/docs/en/setup), `claude` | Anthropic | Full. This is the default |
| [OpenCode](https://opencode.ai/docs), `opencode` | Open source | Full, from version 2.7. Also has [free models](https://opencode.ai/docs/zen/) |
| [Antigravity CLI](https://antigravity.google/docs/cli), `agy` | Google | Full |

For what each of them supports and needs, see [Agent programs](docs/reference/agent-programs.md).

**These programs are not part of Agent Clockwork.** They are third-party products, as are [herdr-core](https://herdr.dev/core/) and [Git](https://git-scm.com/). You install them yourself, and each has its own licence and terms. An agent program also needs access to a model, which usually costs money:

- Your agents run on your own accounts, so their use counts towards your limits and your bill. Several agents reach a limit sooner than one.
- Your code and your tasks are sent to the model provider that you choose. Read how it handles them.

Agent Clockwork is an independent project. It is not affiliated with, or endorsed by, any of the companies and projects named here. Product names and trademarks belong to their owners.

## Where it stands

It grew out of work on embedded devices, where several agents share one bench, somebody has to stand next to the board, and builds take a long time. That is why it queues for hardware, waits for people and checks finished work twice. It does not care which programming language you use.

It ticks, and the cogs still get filed.

- So far it has only been run on Linux.
- It does not make a model smarter. How good the result is depends on the [models you choose](docs/guides/choose-agents.md#results).
- One builder is included, the `developer`, which works in any language. Specialists for ESP32 and Yocto are in [a separate repository](https://github.com/Vasencheg/agent-clockwork-roles), and `cwk role install` adds them to your project. For anything else, `role-crafter` writes the role with you.

## Licence

Agent Clockwork is free software under the [GNU Affero General Public License](LICENSE), version 3 or later (`AGPL-3.0-or-later`). Copyright (C) 2026 Vasencheg.

In short: use it for whatever you like, change it, pass it on. If you pass on a changed version, or let others use one over a network, you have to give them its source too. Your projects and the roles you write are yours, and this licence does not affect them.

## Look inside

For a list of all pages, see the [**documentation**](docs/README.md).

| You want to | Open |
| :--- | :--- |
| get going | [Your first goal](docs/getting-started/first-goal.md) |
| see how the wheels fit together | [How it works](docs/concepts/how-it-works.md) |
| do something specific | [Guides](docs/README.md#guides) |
| find out why it has stopped | [When work stands still](docs/guides/when-work-stands-still.md) |
| look up a command or a setting | [Reference](docs/README.md#reference) |
| take the back off | [Overview of the code](docs/architecture/overview.md) |
| report a problem or an idea | [Contributing](CONTRIBUTING.md) |
| let an agent read about it | [`llms.txt`](llms.txt) |
