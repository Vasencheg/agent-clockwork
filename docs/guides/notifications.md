[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Get notifications

A clock that has to be watched misses the point. While a motor is running, you are notified when something is waiting for you: a question, finished work, a stopped task, a proposal, a failed start, or an agent that is stuck. You are also told about faults of the motor itself. You are notified once about each. By default, notifications are shown with `notify-send` and stay until you close them.

## Use another program

Name it in the settings. It receives the text as its last argument:

```toml
[notify]
command = ["/home/me/bin/to-my-phone"]
```

It has 10 seconds to finish. If it fails or takes longer, the motor logs the problem and tries again in a later round.

Test your command in a terminal first, with any text.

## Turn it off

```toml
[notify]
command = []
```

The board still lists what waits for you, under *Waiting for you*. Faults of the motor itself are then only in its log.

## If no notifications arrive

- Run `cwk motor status`. Without a motor, nothing is sent.
- Check `.agent-clockwork/motor/log` to see whether the command failed.
- The motor runs where you started it. In a container without a desktop, `notify-send` cannot show anything.
