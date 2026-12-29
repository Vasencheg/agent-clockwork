[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Concepts

# Contracts

"I'm done, it's somewhere in the repo" is not much of a handover. Here, each task states what it will deliver **before** it starts, and what it needs from others. That is a contract: a name and a type.

```mermaid
flowchart TD
    motor["Drive the lock motor"] -->|"driver: file"| radio["Listen to the phone"]
    radio -->|"radio: file"| review["Review the code"]
    review -->|"result: verdict"| trial["Try it on a real door"]
```

These are the teeth of the gears. The review starts when `radio` has been delivered, not when somebody says it is almost ready.

The architect writes them for you. By hand it looks like this:

```console
$ cwk task new "Drive the lock motor" --role developer --parent doo-0001 --gives driver:file
$ cwk task new "Listen to the phone" --role developer --parent doo-0001 \
    --needs doo-0002.driver --gives radio:file
```

A need that can never be met is refused immediately: when the other task does not promise it, was abandoned, or is itself waiting for this one.

## What can be promised

| Type | What must be delivered |
| :--- | :--- |
| `string` | text that is not empty |
| `int` | a whole number |
| `bool` | `true` or `false` |
| `file`, `dir` | a path that exists |
| `url` | a full address, such as `https://…` |
| `json` | valid JSON |
| `verdict` | `pass` or `fail` |
| `list[T]` | several of one of the types above, except `verdict`: `list[file]` |

There is deliberately no type for "anything": a promise like that would mean nothing.

## Where a value came from

A number in a report is only as good as its source, so each value records how it was made:

| `--how` | What it means |
| :--- | :--- |
| `code` | A program produced it. The commit is recorded too |
| `hand` | Somebody wrote it or judged it |
| `outside` | From a vendor, a datasheet or a bench |

## When a check fails

A review delivers a `verdict`. If it is `fail`, everything that depends on it stops. You have two options:

- send the reviewed work back. This is the usual choice;
- accept the failure with `--despite` and say why. The reason is recorded.

## When something changes later

Suppose the motor driver passes its review but is sent back anyway. The review now describes a driver that no longer exists. The board marks it **out of date**: it cannot be accepted and has to be redone against the current version. Nobody has to remember this.

If the driver is abandoned, the review is waiting for something that will never arrive. The board marks it **stranded**, so it does not wait forever.
