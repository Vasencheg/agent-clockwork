[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Guides

# Install roles

Why train somebody if you can hire them? Install roles that others have written, or that you use in several projects, from a folder or a git repository:

```sh
cwk role install --from ~/my-roles
cwk role install --from https://github.com/Vasencheg/agent-clockwork-roles.git --folder embedded/yocto
```

| Option | What it does |
| :--- | :--- |
| `--from` | The folder, or the URL of the repository |
| `--folder` | Install only the roles in this subfolder |
| `--id` | Install only this role |
| `--replace` | Overwrite a role that this board already has in a different version |

The second line installs the specialists for Yocto from [agent-clockwork-roles](https://github.com/Vasencheg/agent-clockwork-roles), our collection of roles. It has roles for ESP32 in `embedded/esp32`.

If the source has roles in several folders, choose with `--folder` or `--id`. Either all the chosen roles are installed or none.

> [!IMPORTANT]
> A role tells an agent what to do on your machine. Read other people's roles before you use them: `cwk role prompt --id ROLE`. When installing, `cwk` points out special permissions, such as planning or merging.

Roles are copied into `.agent-clockwork/roles/`. The copy is yours to change, and it is not updated when the original changes. Only a person can install roles, not an agent.
