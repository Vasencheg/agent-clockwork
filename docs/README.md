[Agent Clockwork](../README.md) / Documentation

# Documentation of Agent Clockwork

`cwk` is the command of Agent Clockwork. In these pages, `cwk` means both the command and the program.

New here? [Install it](getting-started/installation.md), then work through [your first goal](getting-started/first-goal.md). After that, [How it works](concepts/how-it-works.md) explains what you have just seen.

These pages describe the version of the program they are stored with. `cwk --version` tells you which one you have. For an older version, open its tag in the repository, such as `v0.1.0`.

## Getting started

| Page | What you get from it |
| :--- | :--- |
| [Installation](getting-started/installation.md) | What you need, and what to know before you start |
| [Your first goal](getting-started/first-goal.md) | From an idea to finished work, step by step |
| [A clock that does not strike yet](../examples/clock/README.md) | A small project to copy, and to see a crew at work |

## Concepts

| Page | What it is about |
| :--- | :--- |
| [How it works](concepts/how-it-works.md) | The parts, and who decides what |
| [The room](concepts/room.md) | Where you talk with the architect |
| [Tasks and goals](concepts/tasks-and-goals.md) | How work is divided |
| [Contracts](concepts/contracts.md) | How one piece builds on another |
| [The life of a task](concepts/life-of-a-task.md) | The states of a task, and what can stop it |
| [Roles](concepts/roles.md) | Who is in the crew, and how to add a role |
| [Knowledge](concepts/knowledge.md) | How the crew remembers what it learns about your project |
| [The motor](concepts/motor.md) | What starts automatically, and who gets called |
| [Branches and folders](concepts/branches-and-folders.md) | What happens in git |
| [Slots and resources](concepts/slots-and-resources.md) | How to share one bench |

## Guides

### Every day

| Page | What you do |
| :--- | :--- |
| [Work in the room](guides/plan-in-the-room.md) | Get the most out of the architect |
| [Answer and accept](guides/answer-and-accept.md) | Deal with what is waiting for you |
| [Merge finished work](guides/merge-finished-work.md) | Merge accepted work into the main branch |
| [Decide on proposals](guides/decide-on-proposals.md) | Act on what agents have noticed, or decline |
| [When work stands still](guides/when-work-stands-still.md) | Find out why |

### Set up a project

| Page | What you do |
| :--- | :--- |
| [Choose agents and models](guides/choose-agents.md) | Use a strong model to plan and a cheaper one to build |
| [Write your own role](guides/write-a-role.md) | Write one without `role-crafter` |
| [Install roles](guides/install-roles.md) | Add specialists that others have written |
| [Give each branch a folder](guides/separate-folders.md) | Let several work at once |
| [Share a bench between projects](guides/share-a-bench.md) | Share one queue between all projects |
| [Get notifications](guides/notifications.md) | Choose how you are called |

### Now and then

| Page | What you do |
| :--- | :--- |
| [Keep the board in git](guides/board-in-git.md) | Restore the board, or push it to a repository |
| [Run agents in a container](guides/agents-in-a-container.md) | Limit what agents can reach |
| [Plan work by hand](guides/plan-by-hand.md) | Create and run tasks yourself |
| [Update or remove it](guides/remove.md) | Install a new version, or uninstall |

## Reference

| Page | What is in it |
| :--- | :--- |
| [Commands](reference/commands.md) | What each command does, and the rules they share |
| [Settings](reference/settings.md) | Every setting with its default |
| [Files](reference/files.md) | What is stored where, and the environment variables |
| [Shipped roles, skills and documents](reference/shipped-roles.md) | What is included |
| [Agent programs](reference/agent-programs.md) | Which ones are supported, and what each one needs |

## Architecture

For developers who want to change the code. Read them in this order.

| Page | What is in it |
| :--- | :--- |
| [Overview of the code](architecture/overview.md) | The layers, the rules they follow, and where to begin to read |
| [The domain language](architecture/domain-language.md) | Every word of the program, and what each thing is. This is the requirement |
| [What calls what](architecture/what-calls-what.md) | How a command travels through the code, and what each module does |
| [Tests and checks](architecture/tests.md) | What must pass, and how the recorded commands work |
| [Releases](architecture/releases.md) | How a new version is published |
| [Writing skills](architecture/writing-skills.md) | How to write the texts that instruct agents |

The rules for a change are in [`AGENTS.md`](../AGENTS.md).
