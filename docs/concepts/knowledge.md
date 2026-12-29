[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# Knowledge

An agent spends half a day measuring and finds that the ADC needs 16 samples. That does not belong in a task, because the next task is about something else. It does not belong in a chat either, because the chat is gone tomorrow. So the agent writes it down for the next one in its role.

Everything written down for a role in this way is its **knowledge**. It comes from two sides: agents add what they find out, and you add what you already know. It grows with the project, so that nobody has to discover the same thing twice.

## How agents use it

1. An agent starts a task. Its prompt lists the topics that its role has notes on. If there are many, it lists the first ones and says how many more there are.
2. Before investigating anything, it reads the ones that concern its work.
3. When it discovers something that took time and will still be true after this task, it writes a **note**, one per topic.
4. The next agent in that role finds it in its list.

You do not have to remind anybody. The skills of `cwk` tell agents when to read and when to write.

## What belongs in it

| Write it down | Leave it out |
| :--- | :--- |
| A quirk of the hardware that no datasheet mentions | What the datasheet or the code already says |
| A value that must be exact, and why | A guess |
| An error, its cause and the fix | What only this task needed |

A good note gives the exact error or behaviour, the cause with its version or revision, and the exact fix. If a note turns out to be wrong, it is corrected, not contradicted by a second one.

## Each role has its own

The developer does not see the reviewer's knowledge, or the other way round, so no agent has to read what does not concern it. If two roles need the same fact, each has a note about it. You can see everything, and so can a role that plans.

## Add what you know

You know things about your project that no agent can find in the code: why the old connector must stay, which board revision has the wrong resistor, what the vendor told you on the phone. Write them down before the work starts, and the agents begin with your experience.

```sh
cwk knowledge write --role developer --id adc-noise "Use 16 samples. With 4 the value jumps."
```

`--role` says which role the note is for. Writing to an existing topic replaces its text.

For longer texts, create the file yourself: `.agent-clockwork/knowledge/<role>/<topic>.md`. It is plain Markdown. For the name of the topic, use only small letters, digits, hyphens and underscores.

Notes from you and from agents are treated the same, so an agent may correct yours if the hardware proves it wrong.

The easiest way is to tell the architect in the [room](room.md): "Write down for the developer that the ADC needs 16 samples." A role that plans can write notes for every role. The other roles write only for themselves.

## Read it

`cwk knowledge show --id adc-noise` prints one note, and `cwk knowledge list` shows who knows what:

![The knowledge of the roles: the developer has a note on adc-noise](../images/knowledge.svg)

The notes are part of the board and are [kept in git](../guides/board-in-git.md) with it.

## Where to write what

| What you want to say | Where it goes |
| :--- | :--- |
| "In this task, keep the old connector." | the brief of the [task](tasks-and-goals.md) |
| "The ADC needs 16 samples." | the knowledge of a role |
| "You never touch the bootloader." | the [role](roles.md) itself |
| "Run `make test` before every commit." | the [`AGENTS.md`](roles.md#the-rules-of-your-project) of your project, for all roles |
| "The bench is on `/dev/ttyUSB0`." | the description of the [resource](slots-and-resources.md) |
