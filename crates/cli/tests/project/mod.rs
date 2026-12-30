//! A project with a board for the tests, in a folder of its own. `hc` and `claude` are
//! small scripts here.

#![allow(dead_code)] // Not every test uses all of it.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::{env, fs, process};

/// Has a terminal for each file `terminal-<agent>`, and writes down what it is told to
/// do.
const HC: &str = r#"#!/bin/sh
case $1 in
get)
    cat "$TOP/terminal-$2" 2>/dev/null && exit 0
    echo '{"error": {"kind": "not_found", "message": "none"}}'
    exit 1;;
exec) shift; exec "$@";;
run)
    [ -f "$TOP/meanwhile" ] && sh "$TOP/meanwhile"
    [ -f "$TOP/full" ] && { echo '{"error": {"message": "full"}}'; exit 1; }
    printf '%s\n' "$@" > "$TOP/started"
    echo '{"address": "x"}';;
kill) echo killed >> "$TOP/said"; echo '{}';;
send)
    [ -f "$TOP/meanwhile" ] && sh "$TOP/meanwhile"
    [ -f "$TOP/deaf" ] && { echo '{"error": {"message": "deaf"}}'; exit 1; }
    echo "$@" >> "$TOP/said"; echo '{}';;
attach) echo "attached to $2";;
esac
"#;

/// How each prompt ends.
const PROMPT: &[u8] = b"[q] stop: ";

const SETTINGS: &str = r#"[tasks]
prefix = "peb"
[git]
base = "main"
[host]
use = "herdr-core"
"#;

/// What a terminal of an agent sets, and what would lead to the folders of the
/// developer.
const LEFT_OUT: [&str; 10] = [
    "CWK_TASK_ID",
    "CWK_ROLE",
    "CWK_ROOM",
    "CWK_BOARD",
    "CWK_RULES",
    "CWK_MACHINE",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
    "GIT_CONFIG_GLOBAL",
];

/// Return a program that sees nothing of the machine it runs on: `ann` types it, and
/// git reads no settings but those in `home`.
pub fn isolated(program: &str, home: &Path) -> Command {
    let mut command = Command::new(program);
    for name in LEFT_OUT {
        command.env_remove(name);
    }
    command.env("USER", "ann").env("GIT_CONFIG_NOSYSTEM", "1").env("HOME", home);
    for role in ["AUTHOR", "COMMITTER"] {
        command
            .env(format!("GIT_{role}_NAME"), "ann")
            .env(format!("GIT_{role}_EMAIL"), "ann@example.com");
    }
    command
}

/// A project with a board and three tasks, which is removed at the end of its test.
pub struct Project {
    pub top: PathBuf,
    /// The folder of the project.
    pub door: PathBuf,
}

impl Project {
    pub fn new(name: &str) -> Project {
        let top = env::temp_dir().join(format!("cwk-test-{name}-{}", process::id()));
        fs::create_dir_all(top.join("door/.agent-clockwork/tasks")).unwrap();
        fs::create_dir_all(top.join("bin")).unwrap();
        fs::create_dir_all(top.join("machine")).unwrap();
        let top = top.canonicalize().unwrap();
        let project = Project { door: top.join("door"), top };
        for program in ["hc", "claude", "agy", "opencode", "notify-send", "cwk"] {
            let path = project.top.join("bin").join(program);
            fs::write(&path, if program == "hc" { HC } else { "#!/bin/sh\n" }).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        project.write("door/.agent-clockwork/settings.toml", SETTINGS);
        project.write("door/a.c", "one\n");
        project.git(&["init", "-q", "-b", "main"]);
        project.write("door/.git/info/exclude", ".agent-clockwork/\n");
        project.git(&["add", "."]);
        project.git(&["commit", "-q", "-m", "one"]);
        project.add_task("peb-1", "feat/one", "");
        project.add_task("peb-2", "feat/two", "");
        project
    }

    /// Put a new task on the board. `fields` are further fields of its file.
    pub fn add_task(&self, id: &str, branch: &str, fields: &str) {
        let text = format!(
            r#"---
{{
  "id": "{id}",
  "title": "Door",
  "role": "reviewer",
  "kind": "task",
  "stage": "new",
  "priority": "normal",{fields}
  "branch": "{branch}"
}}
---
"#
        );
        self.write(&format!("door/.agent-clockwork/tasks/{id}.md"), &text);
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.top.join(name), text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.top.join(name)).unwrap_or_default()
    }

    pub fn change(&self, name: &str, old: &str, new: &str) {
        let text = self.read(name);
        assert!(text.contains(old), "{old} is not in {text}");
        self.write(name, &text.replace(old, new));
    }

    pub fn git(&self, words: &[&str]) -> String {
        let mut git = isolated("git", &self.top);
        let output = git.args(words).current_dir(&self.door).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn start(&self, id: &str) -> Output {
        self.run(&["task", "start", "--id", id])
    }

    /// Type a command as the person, away from a terminal.
    pub fn run(&self, words: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_cwk")).args(words).output().unwrap()
    }

    /// Type a command at a terminal, and a line of `keys` at each prompt. `editor` is
    /// what the editor of the person does with the file `$1`, as a line of a shell;
    /// `$CWK` is the engine.
    pub fn type_at(&self, words: &[&str], keys: &str, editor: &str) -> String {
        self.type_with(words, keys, editor, &[("NO_COLOR", "1")])
    }

    /// The same with these variables, and in colour if `NO_COLOR` is not among them.
    pub fn type_with(
        &self,
        words: &[&str],
        keys: &str,
        editor: &str,
        variables: &[(&str, &str)],
    ) -> String {
        self.write("bin/editor", &format!("#!/bin/sh\n{editor}\n"));
        let program = self.top.join("bin/editor");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let line = format!("\"$CWK\" {}", words.join(" "));
        // A dialog that does not end fails its test, and does not hold up the others.
        let mut script = self.command("timeout");
        script
            .args(["10", "script", "-qec", &line, "/dev/null"])
            .env("CWK", env!("CARGO_BIN_EXE_cwk"))
            // `script` runs the line with the shell of the person.
            .env("SHELL", "/bin/sh");
        script.env("VISUAL", program).env("GIT_PAGER", "cat").env_remove("NO_COLOR");
        script.envs(variables.iter().copied());
        script.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut script = script.spawn().unwrap();
        let mut keyboard = script.stdin.take().unwrap();
        let mut screen = script.stdout.take().unwrap();
        let mut keys = keys.split_inclusive('\n');
        let (mut shown, mut part) = (Vec::new(), [0; 4096]);
        while let Ok(count @ 1..) = screen.read(&mut part) {
            shown.extend(&part[..count]);
            if shown.ends_with(PROMPT) {
                // Ctrl-D if nothing is left to type.
                let typed = keys.next().unwrap_or("\u{4}");
                let _ = keyboard.write_all(typed.as_bytes());
            }
        }
        script.wait().unwrap();
        String::from_utf8(shown).unwrap()
    }

    /// Return a program that finds the stand-ins and the board.
    pub fn command(&self, program: &str) -> Command {
        let path = env::var("PATH").unwrap();
        let mut command = isolated(program, &self.top);
        command
            .current_dir(&self.door)
            .env("PATH", format!("{}:{path}", self.top.join("bin").display()))
            .env("TOP", &self.top)
            .env("TMPDIR", &self.top)
            .env("XDG_DATA_HOME", self.top.join("data"))
            .env("CWK_MACHINE", self.top.join("machine"))
            .env("COLUMNS", "400");
        command
    }

    pub fn is_started(&self, id: &str) {
        let output = self.start(id);
        assert!(output.status.success(), "{output:?}");
    }

    /// Start a task, and return why that was refused.
    pub fn refusal(&self, id: &str) -> String {
        let output = self.start(id);
        assert!(!output.status.success(), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    }

    /// Let the terminal of an agent answer that it is in that state.
    pub fn set_terminal(&self, agent: &str, state: &str) {
        let board = self.door.join(".agent-clockwork").display().to_string();
        let known = format!(r#""state": "live", "labels": {{"board": "{board}"}}"#);
        let answer =
            format!(r#"{{{known}, "turn": 2, "status": {{"state": "{state}"}}}}"#);
        self.write(&format!("terminal-{agent}"), &answer);
    }

    /// Return the word after `option` among those the terminal was started with.
    pub fn started_with(&self, option: &str) -> Option<String> {
        let started = self.read("started");
        let mut words = started.lines().skip_while(|word| *word != option);
        words.nth(1).map(str::to_string)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.top);
    }
}
