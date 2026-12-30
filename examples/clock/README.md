# A clock that does not strike yet

A small project to see Agent Clockwork at work. It has one Python file that tells the time:

```console
$ python3 clock.py 15:00
It is three o'clock.
```

Real clocks strike. A crew of agents will teach this one:

```console
$ python3 clock.py 15:00
It is three o'clock.
Bong! Bong! Bong!
```

One agent builds it, a second one checks it, and a third one merges it once you agree. In between, the clock strikes for you: there is something only you can decide. When we tried it with Claude Haiku, the whole thing took about five minutes, our answers included. With another model it can take longer, and the clock may turn out a little different.

You need `python3`, and everything in [Installation](../../docs/getting-started/installation.md). Read the warning there first.

## 1. Take a copy

The project needs a repository of its own, so do not use it inside this one. In the folder of Agent Clockwork:

```sh
cp -r examples/clock ~/clock-demo
cd ~/clock-demo
git init -b main
git add .
git commit -m "A clock that does not strike"
cwk init
```

## 2. Put the work on the board

```sh
sh plan.sh
cwk board
```

[`plan.sh`](plan.sh) creates three tasks with briefs, and says which one waits for which. Normally an architect does that for you. To see what would start now, type `cwk motor next`. To read what the first agent will be told, type `cwk task prompt` with `--id` and the name of the task.

Up to here, no agent has started and nothing has cost anything. If you only wanted to look, you can stop now and delete the folder.

## 3. Wind it up

> [!IMPORTANT]
> From here on, real agents work on your account.

```sh
cwk motor start
cwk board --watch
```

**If the board says `agent needs you`**, the agent program is probably asking whether you trust the new folder. Open its terminal with `cwk room --id` and the name of the task, choose "Yes" (Claude Code has "No" selected at first), and leave with `Ctrl+\`.

## 4. Answer when it strikes

Soon the first agent asks whether the clock should be silent at night. Later the last one asks whether it may merge. In between, finished work waits for you to accept it. All of this goes through one command, in a second terminal:

```sh
cd ~/clock-demo
cwk answer
```

If the review finds a mistake, it appears on the board, and you can send the work back to be corrected. That is not a fault of the example. It is what the review is for.

## 5. Listen

```sh
python3 clock.py 15:00
git log --oneline --graph
```

Accept what is still waiting with `cwk answer`, and stop the motor with `cwk motor stop`.

## Now with an architect

The clock could do more. This time, do not write any tasks. Start the motor, open the room with `cwk room`, and say what you want:

> The clock should have an alarm. I type a time, it waits, and then it rings until I press Enter. I want to try it myself before it is merged.

The architect will ask what it needs to know, suggest tasks, and put them on the board when you agree.

## Clean up

Stop the motor, then delete the folder. The board and its branch are inside it, so your other projects are not affected.
