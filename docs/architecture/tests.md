[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Architecture

# Tests and checks

These must pass:

```sh
cargo test
cargo clippy --all-targets
cargo fmt --check
```

No test starts a real agent. Small scripts stand in for `hc`, `claude` and the others, and each test works in a temporary folder with a real git repository. The host `process`, set with `use` under `[host]`, starts an agent without a terminal. It is there for tests: `cwk` cannot follow such an agent, so the pages for users do not name it.

**Do the same when you try something by hand.** `cwk task start`, `cwk motor start`, `cwk motor once` and `cwk room` start a real agent, in a temporary folder too. To look without starting anything, use `cwk motor next`, `cwk task prompt` and `cwk board`.

## Where the tests are

| Place | What is tested |
| :--- | :--- |
| `crates/domain/tests/`, `crates/operations/tests/` | The rules, without a file |
| `crates/adapters/tests/` | Files, git, settings |
| `crates/application/tests/` | When the person hears of a fault of the motor |
| `crates/presenters/tests/` | How text is laid out |
| `crates/cli/tests/` | The built program from outside, and the checks below |

## The recorded commands

The files in `crates/cli/tests/outside/` hold commands as they are typed, and what the program prints for them. `crates/cli/tests/outside.rs` runs them and compares each line. They are also the best place to see what the program does.

```sh
cargo test -p cwk-cli --test outside
```

After an intended change of the output, record them again:

```sh
CWK_RECORD=1 cargo test -p cwk-cli --test outside
```

Read the diff before you commit it. A person or an agent will see every line of it.

## Checks of names and texts

These files are in `crates/cli/tests/`. Each fails when it finds one of the following.

**`plain_names.rs`**

- a vague name, or a word that the [domain language](domain-language.md) refuses;
- a module that is missing in [What calls what](what-calls-what.md);
- a command named below the presenters;
- a choice by agent program anywhere but in `adapter_of`.

**`assets.rs`**

- a role, a skill or a refusal that names a command or an option that does not exist;
- a role example in [Write your own role](../guides/write-a-role.md) that `cwk role check` refuses.

**`examples.rs`**

- a plan in `examples/` that `cwk` refuses, or that puts other tasks on the board than its page says. No agent starts, so whether a crew gets it done has to be tried by hand before a release.

**`picture.rs`**

- a picture of the terminal that differs from what the program prints. `CWK_RECORD=1 cargo test -p cwk-cli --test picture` draws it again.

**`documentation.rs`**

- a command, setting, role, skill or document that a page names and the program does not have, or the other way round;
- an option that a page names and the program does not have;
- a default that differs;
- a type or function in [What calls what](what-calls-what.md) that is not in the code;
- a link that leads nowhere or works only on GitHub, and a page that is in no list;
- a page that does not begin with the way back to the contents;
- a command, file or link on the landing page that does not exist, and install commands there that differ from the README;
- a paragraph broken by hand, output with a frame typed as text, or a command in a table.

**`opencode_plugin.rs`**

- the plugin for OpenCode lets a command run that `cwk` refuses or was not asked about, or judges it in the wrong folder. It runs the plugin, so these tests need [Node.js](https://nodejs.org/en).

`plain_names.rs` reads the refused words from the domain language, and the modules from the map. A new module needs a line in the map.
