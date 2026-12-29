[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Decide on proposals

While fixing the lock, an agent sees that the hinge is dry. It does not oil it, because that is not its job. It files a proposal and carries on with the lock. The decision comes later, from you or from a planner.

While a room is open, the architect handles proposals and you do not have to do anything. To decide yourself, start with `cwk proposal list`:

![The list of proposals: prop-0002 by the developer is open, Oil the hinge](../images/proposals.svg)

Read the proposal, then take it or reject it:

```sh
cwk proposal show --id prop-0002
cwk proposal take --id prop-0002 --role developer --branch fix/hinge
cwk proposal reject --id prop-0002 --reason "The hinge is replaced next month."
```

`take` creates a task with the title of the proposal. It accepts the other options of `cwk task new`.

A proposal that came up while working on a goal belongs to that goal. The goal cannot be handed over until the proposal is decided.

You can also file a proposal yourself, as a reminder: `cwk proposal new "Add a bell" --why "..."`.
