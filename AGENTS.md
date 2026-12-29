# Rules for work on Agent Clockwork (`cwk`)

For everybody who changes this repository, person or agent. Read first:

- [`docs/architecture/domain-language.md`](docs/architecture/domain-language.md): what exists here and what it is called. No word outside it belongs in the code.
- [`docs/architecture/what-calls-what.md`](docs/architecture/what-calls-what.md): where a command goes, and who asks which module.

> [!NOTE]
> At a rule marked `(test)` a test or the compiler catches the usual breach, not every one. The rest is for you and the reviewer. What each test looks at is in [`docs/architecture/tests.md`](docs/architecture/tests.md).

## 0. Where requirements come from

- The requirement is the domain language: what exists, what is stored, what is computed. If it does not cover what you need, say so and stop.
- It is not changed to justify code. A row goes in when the work needs the concept, not because a test wants to reach something.

### Documentation

- [`docs/`](docs/) describes the program as it is. Plans, reviews and measurements are not kept there. Why something was decided stands in the body of the commit, with the measurement behind it.
- Who changes what the program does corrects the pages that tell of it, in the same commit. Search [`docs/`](docs/) for the command, the setting and the words of the refusal.
- One fact stands on one page, and the others link to it.
- In a Markdown page a paragraph is one line, however long, and so is each point of a list `(test)`. Whoever shows the page breaks it to the width of the window. Some programs show a break of ours as a new line in the middle of a sentence.
- A link inside one page leads to a heading of one word, or it is no link `(test)`. GitHub writes `#two-words` for a longer one, and other programs do not find that. A section that many pages link to is a page of its own.
- A command of `cwk` stands in no table, but in a list, at the beginning of its point `(test)`. A narrow window breaks it in a table.
- A page in [`docs/`](docs/) begins with the way back to the contents and to the first page `(test)`. GitHub shows none.
- What the program prints in a frame is a picture in [`docs/images/`](docs/images/), drawn by [`crates/cli/tests/picture.rs`](crates/cli/tests/picture.rs), and never text `(test)`. A narrow window breaks the lines of a frame.
- Tests compare names, options, defaults and links `(test)`, and no sentence. So before each release a reader who did not write the pages checks them against the code.

### Written ahead of its consumer

- What is written ahead of its consumer is a guess. Sometimes it has to be: then the doc comment says that nothing uses it yet, and what to check on the day. On that day write down first what the consumer needs, and only then look at the guess, or the consumer gets bent around it.
- Do not invent a consumer so that something written has one.

## 1. One operation, one place that can refuse

- A check lives in the operation, never in a command, a web handler or a key press. Every gate looks present until somebody counts the ways round it.
- An operation has one implementation. Two callers call the same function.
- Check by searching the code. A rule that holds only if every caller is read does not hold.

## 2. A question changes nothing

- A question returns an answer. It writes nothing, wakes nobody and starts nothing. Carrying out the consequence is a separate call.
- What starts a process, writes to the board or sends a message has a name that says so.

### Nothing you run while checking starts a real agent

> [!CAUTION]
> - Do not type anything that can start an agent, such as `cwk task start`, `cwk motor start`, `cwk motor once` or `cwk room`. A board in a temporary folder does not make it a rehearsal.
> - What only answers is fine: read the board, `cwk motor next`, print a prompt.
> - To check the starting itself, use the stand-in of the tests ([`docs/architecture/tests.md`](docs/architecture/tests.md)), and say so in your report.
> - A script with a stand-in checks that the stand-in is what would run, and stops if not.
> - If an agent gets out, that is the first line of your report. Check that nothing is left running.

### A path that leaves here is whole

- Resolve a path where it is made, before it goes to a host, an agent or a file. The reader stands in another folder.
- Never resolve it against the working directory of the process on the way out.
- The doc comment of a path that travels says what it is resolved against.

### Work that stands still is said to whoever can move it

- It is a `Call` ([`crates/domain/src/call.rs`](crates/domain/src/call.rs)), or the motor tells the person. That it is in a log, on the board or returned by a function is not telling.
- Whoever it is for can hear it. An agent that says nothing about itself, or cannot be asked about, was not told. Whether they can hear is decided in one place, and what is done goes by that answer.
- What cannot be said now is said later, and once.
- A refusal, an error and "not now" are three answers. For each `continue` and `let _ =`, say who finds out.
- A notice names an act that works from where it is read.
- A test for it runs the rounds and asserts who heard, and how often.

## 3. Types, not strings

- A state with several kinds is an `enum`, with a `match` over all of them. No `_` arm where a new variant needs a decision.
- Closed sets are enums, never strings. A named method (`as_text`, `recorded_name`) gives the word.
- A value with an origin is a type that cannot be built without it, as `Delivery` with `Provenance`.
- `serde_json::Value` does not cross a layer. Outside data is parsed once, in `cwk-adapters`. Later code trusts the type and does not check again. A failure of another program is a value too ([`recorded_failure.rs`](crates/adapters/src/recorded_failure.rs)), and is not read out of what was printed.
- `Option` is absence. Two outcomes are an `enum` or a `Result`.
- `Display` is for a value whose job is to be read, as an id, a reference or a `Failure`. A closed set that the engine reasons about has a named method instead, or its text ends up compared with a literal.
- A variant that no reader tells apart is not a variant.

## 4. Structure

- **One responsibility.** Say in one sentence without "and" what a type or module answers for. Past some 300 lines, ask again. Length is a reason to look, not a limit.
- **Open for a new kind.** A new kind is a new variant, not an edit in seven modules.
- **A stand-in answers the same question the same way**, or it is another type with another name.
- **Depend on the narrow thing you use**, not on a facade of everything.
- **Layers** are crates, and an import against their order does not compile `(test)`. `cli` imports neither `adapters` nor `operations`. `domain` knows no file, git or host: no test looks for `std::fs` there. What `application` needs from above, it asks for through a narrow trait.
- A cycle asks where a subject lives. Do not split off a file to get round it.
- No repositories, factories or layers as ceremony. A factory is right where building a thing is truly hard.

## 5. One fact, one home

- A fact is computed in one place and read from there. Two readers format it differently; they do not derive it twice. A test that keeps two copies equal says that one should not exist.
- The rule is about facts, not about lines that look alike. Two answers to one question are the fault, and so are two helpers for one job.
- Prose is the worst home for a fact, because nothing reads it back. Do not write a number that the code can count.
- The same constant in two modules is often the visible end of one procedure. Look for it.

## 6. The domain

- **One word for one thing**, taken from the work. The words that were replaced stand in the glossary and are refused `(test)`, but for a few that have an ordinary meaning too. A type or function that the glossary names exists in the code `(test)`.
- **The task is the aggregate.** Its stage, contracts and report change together or not at all. Nothing reaches a contract but through its task.
- **Nothing writes into another aggregate.** It publishes what happened.
- **Store what somebody decided, compute what follows.** That a task waits is computed, not stored: what is stored goes stale.
- **A question over several tasks belongs to `Board`.** A method of `Task` takes only itself and its arguments.
- **An operation takes its subject, then the arguments, then `Situation`.**
- **Method or function?** Swap the first two arguments. If both ways make sense, it is a function. If not, it is a method of the subject, beside the data that it guards.
- **An `enum` answers for its variants**, often in a method on it.
- **A value is checked where it comes to exist.** `new()` checks by itself. `checked()` does not: the operation that makes the value calls it, and leaves that to nobody else. A required text refuses to be empty, and spaces are empty.
- **What is demanded is kept.** A reason that is asked for is stored where it can be read.
- **Every move in the table of stages is a decision** that somebody made, not a row that follows from the others.

## 7. Names

- Ordinary names that an engineer would search for. No turns of phrase, no moods.
- A function that acts is a verb with its object: `launch_agent`. One that answers is what it returns: `open_proposals`. One that only checks says so: `check_unchanged`. The name tells what goes in and what comes out.
- A type is a noun that is understood without opening its file, and its last word says what it is: `LaunchResult`, `BranchCleaner`. Not `Manager`, not `Coordinator`. Two types never differ by a last `s` `(test)`.
- A variable is named like its type and says what it holds. [`plain_names.rs`](crates/cli/tests/plain_names.rs) has a list of vague names that are refused `(test)`. A field says what it holds, a constant what it limits.
- A name that is written to a file is a format. When you rename the field, the word in the file stays as it is.
- A file is named for its main type, in the singular. A plural is for a module that works on many. A domain module is named for a subject, never `-ing`. A module of `operations` is named for its subject or its family of acts.
- A helper lives with its subject, also a private one. A module of values holds no sentences.
- One name for one job and one job for one name, in the whole engine, down to private helpers.
- An adapter's function is a plain verb and is called with its module: `task_file::read`. A domain function does not repeat its module.
- Find out what a word means here before you take it.
- What a module offers is what the engine asks of it. The rest is private, and a test does not reach for it.
- An error is a `Failure` ([`crates/domain/src/failure.rs`](crates/domain/src/failure.rs)), with a sentence and maybe a `Remedy`. There is no second kind of no.

## 8. Commands and what they print

### Commands

- An entrance is thin: read the arguments, call one operation, draw the result. It compares no status and decides nothing.
- It holds nothing that it could write with. It writes through `Actions` and reads through the queries of `application`.
- It reports who it saw. The engine concludes who is calling.
- A command names its subject, then the act: `cwk task new`. Only the few that a person types all day have no subject. One spelling for each.
- The same word at the option, in the engine and on the screen. A file may have an older one: see names that are a format.
- Prose is positional. A handle is `--id`, under every subject, and never positional.
- [`crates/cli/src/commands.rs`](crates/cli/src/commands.rs) is the one list of commands. The help is drawn from it, and there is no second list beside it.
- What the engine knows, nobody types again: `CWK_ROLE` and `CWK_TASK_ID` are set for an agent. A role that is typed against them is refused, a task is not. They catch mistakes and prove nothing.
- Help and column headings are claims. Do not promise what the engine does not do.

### Refusals

- The first sentence is the fact and names the thing: "the question on peb-1 is empty". A reason follows only where an agent would argue its way round the rule. Two sentences, thirty words: more belongs in a skill.
- What to do stands apart as a `Remedy`. [`crates/presenters/src/refusal.rs`](crates/presenters/src/refusal.rs) gives a person the command and an agent the skill `(test)`.
- Below the presenters no text names a command, an option or a skill of the engine `(test)`. A command of `git` or `hc` may stand there.
- The engine says the fact, the skill says the rule. A refusal does not retell it.
- No text names a command that the engine does not answer. Tests read the remedies and the assets; help, hints and [`docs/`](docs/) are for you.

### Drawing

- Drawing is for the presenters. They are handed values and ask nothing: no file, no clock `(test)`. Marks are drawn nowhere else `(test)`.
- [`crates/presenters/src/theme.rs`](crates/presenters/src/theme.rs) has the look, and is the only one to choose a colour `(test)`. A view says what a text means (`theme::section`), and a command prints on `Console`. `cwk ipc` and the hooks are read by programs and use none of it.
- What people type is never read as marks for colour: `Text` keeps it apart from the style. Long texts, such as a brief, are drawn as Markdown on purpose.

## 9. Assets

[`assets/`](assets/) is a part of the engine: roles, skills, documents and prompts for agents, built into the program.

- The domain says which words exist, the documents what they mean, the skills how a command is typed.
- In [`assets/`](assets/), a command for an agent stands only in a skill, and it has to exist with its options `(test)`. Each command of an agent is in some skill `(test)`.
- A role is one file: a JSON header for the engine, and text for the agent. The role of a project goes before one of the engine with the same name.
- Names that begin with `cwk-` are kept for the skills and documents of the engine `(test)`. When the meaning of one changes, its name changes too: a role that names it cannot see it otherwise.
- No rule in the source is written for a named role `(test)`. What a role may do is said in its file: `plans` is there for that.
- The library is never empty. Without a role a board takes no work.
- An asset is written in the commit that builds its mechanism, not before.
- When you rewrite one, go through the old text paragraph by paragraph, and say in the commit where each one went or why it was dropped. Written again from memory, it loses what somebody paid for.
- How a skill is written: [`docs/architecture/writing-skills.md`](docs/architecture/writing-skills.md).

## 10. Tests

- A test comes from what the engine is meant to do, not from a bug that it had. Its name is one sentence about behaviour.
- It checks the answer of the engine, not where a function stands. If running the engine shows it, run the engine.
- Layout is for `cargo fmt` and clippy, prose for this file, a name for the review. No new tests for them: what a search can hold is in [`plain_names.rs`](crates/cli/tests/plain_names.rs), and whole texts are compared only in [`crates/cli/tests/outside/`](crates/cli/tests/outside/).
- **See each test fail once.** Break what it guards, see red, restore, see green.
- A script that breaks code restores it whatever happens, runs under a time limit and prints the last line of `cargo test`. It does not conclude from a missing `FAILED`, and it says when time ran out.
- A guard that changes no answer is dead. Remove it.
- A test sees nothing of the machine it runs on: no name, no settings, no board of the developer. It starts `cwk` and `git` with `project::isolated`.
- For git, use real repositories in temporary folders. What counts as a change is not obvious there: an untracked file does not.
- [`crates/cli/tests/outside/`](crates/cli/tests/outside/) holds what is typed and what is printed. After a change that is meant, record it with `CWK_RECORD=1 cargo test -p cwk-cli --test outside` and read each line of the difference: a person or an agent will see it.

## 11. Comments

- A comment says what the thing is and why it is that way. What it was before is in `git log`, and what another program got wrong is in the commit.
- Comment a function, a type, a module, or a block that needs it. Not each line.
- The head of a module says what it is for, then what a reader has to know: who uses it, where the neighbouring work is done `(test)`. Each module has a line in [`docs/architecture/what-calls-what.md`](docs/architecture/what-calls-what.md) `(test)`.
- A doc comment is a claim. What it says is implemented and tested, or it is not written.
- Write plainly, in comments and in messages: name the agent, the planner or the person, not "somebody" or "whoever" `(test)`. Say what the code does, not what it is like.

## 12. Before a commit

```sh
cargo fmt --check
cargo clippy --all-targets
cargo test
```

- `unsafe` is forbidden `(test)`; `unwrap` and `expect` are for tests.
- Commit only when asked. Conventional Commits, in English. The subject says what changed, the body what was wrong before.
- Never add a `Co-Authored-By:` trailer.
- Code, comments and documents are in English.
- A fault that can come back becomes a rule here. Found twice, it has to.

## 13. When you cannot go on

Say so and stop. These are good answers:

- "the domain language does not cover this", and what is missing;
- "this breaks a rule", and which one;
- "I measured, and the task is wrong".

> [!IMPORTANT]
> A guess that is presented as a finding is not. If no command stands behind a statement, it is not a finding.
