[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Run agents in a container

Agents can run anything you can run. If that is too much freedom, put them in a container.

Agents run wherever the `hc` server runs. If it runs in a container, so do all the agents, and you can use `cwk` from inside or outside.

The container needs:

- `cwk`, on the `PATH`. Build it once and copy the same file to both sides;
- `hc`, with its server running there;
- the agent program, signed in there;
- `git`;
- the project under the **same path** as outside, because `cwk` uses absolute paths;
- the folders `~/.config/agent-clockwork` and `~/.local/share/agent-clockwork`, shared with the outside under the **same path**, so that both sides use the same settings and files.

`hc` outside the container must be able to reach the server inside it.

If `~` is a different folder in the container, both folders must still be available there under their outside paths, because agents are given absolute paths. Set `CWK_MACHINE` to the absolute path of the first folder, which must exist. Agents inherit this variable from the command that starts them. It moves the settings only: `cwk` typed inside the container then keeps a copy of the engine's files of its own there, which does no harm.

## Check it

`cwk agent list` checks the place where agents run, not the place where you type it, and reports any program that is missing there.

If `cwk` or an agent program works in your terminal but agents cannot find it, the server was started with a different `PATH`. Restart it from a terminal where both work.

> [!CAUTION]
> This ends every program running in that server, including those of other projects.

```sh
hc server stop
hc server start
```
