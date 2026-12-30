[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# The room

This is where you will spend most of your time. The room is a terminal with the architect in it. You talk about what you want, what comes next and what went wrong, while the other agents work elsewhere.

```sh
cwk room
```

- `cwk room`: Open the room, or return to the same conversation.
- `Ctrl+\`: Leave. The architect stays and keeps working.
- `cwk room --fresh`: Start a new conversation. If the architect is busy, wait until it has finished, or stop it in its terminal first.
- `cwk room --role ROLE`: Choose the role, if several can plan. You need it only when you open the room for the first time, or when its role can no longer plan.
- `cwk room --id ID`: Watch the agent that is working on a task.

A board has one room, and it keeps the role it was first opened with, for as long as that role exists and plans. After that, choose another one, and a new conversation begins. The room takes up no slot. It opens in your project folder, so the architect sees what you see. All other agents work [outside your project folder](branches-and-folders.md).

## What reaches the architect

While a room is open, planning happens there and no second architect is started. The architect is also told about anything that nobody else is handling: a stopped task, a finished goal, a proposal. If its agent has gone and something comes up, the motor brings it back.

So it may come up in the middle of your conversation: "By the way, the review did not pass. I have sent the work back."

## Talk is cheap, the board is not

The conversation itself is not kept as a record. What you agree on counts once it is on the board, as a task, a proposal or [knowledge](knowledge.md). The architect knows this and writes things down. If in doubt, ask: "Is that on the board?"

That is also why you can close the room without worrying. The next architect reads the board and knows what matters.
