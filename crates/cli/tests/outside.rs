//! Run the commands of `outside/` as a person types them, and compare what they
//! print. The program is only started here, so the files say what it does without a
//! look into it. After a change that is meant, `CWK_RECORD=1` writes them anew: read
//! the difference before it is committed.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs, process, thread};

use regex::Regex;

/// Stands in for each agent program: it writes down how it was started.
const AGENT: &str = r#"#!/bin/sh
{ echo "agent: $(basename "$0")"
  for word in "$@"; do echo "  given: $word"; done
  env | grep '^CWK_' | sort | sed 's/^/  /'
} >> "$HOME/started"
"#;

/// What differs from run to run, and what is written for it.
const CHANGING: [(&str, &str); 10] = [
    (r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(\+|Z)", "<time>$1"),
    (r"(since )\d{4}-\d\d-\d\d \d\d:\d\d:\d\d", "$1<time>"),
    (r"\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\b", "<session>"),
    // Where the engine keeps its files, and which version of it this is.
    (r"/[^\s`]*/agent-clockwork/(?:assets|\d+\.\d+\.\d+-[0-9a-f]+)/", "<assets>/"),
    (r"(?m)^· the roles, skills and documents of [^·✓]*?\snow\n", ""),
    // Its length differs, and with it the frame and where the line breaks.
    (r"(<assets>/[^\s`]*) +│", "$1 │"),
    (r"from\s+(<assets>)", "from $1"),
    // The digest of the prompt, which names those files.
    (r#"("rules": "|CWK_RULES=)\w+"#, "$1<digest>"),
    (r"/agent-clockwork/\d+\.\d+\.\d+-[0-9a-f]+", "/agent-clockwork/<version>"),
    // What a library says about a damaged file is its own.
    (r"(✗ \.agent-clockwork/settings\.toml: ).*", "$1<reason>"),
];

/// The commit that an agent was started from is in the journal, and differs too.
const COMMIT: &str =
    r#""under\.commit": ?"\w+", ?("under\.changed": ?"(?:yes|no)", ?)?"#;

/// Stands for the folder of a check, and is as long.
const HERE: &str = "/tmp/of-the-test";

/// Stands for the date, and is as long.
const TODAY: &str = "2026-01-01";

/// An empty home and project, where nothing of the machine is seen.
struct Workplace {
    top: PathBuf,
    /// How many tasks and proposals were created, by the word that their IDs begin
    /// with.
    created: BTreeMap<String, usize>,
}

impl Workplace {
    fn new(number: usize) -> Workplace {
        let top = PathBuf::from(format!("/tmp/o{:08x}{number:02x}", process::id()));
        for folder in ["door", "bin", "home/.config/agent-clockwork"] {
            fs::create_dir_all(top.join(folder)).unwrap();
        }
        let engine = format!("#!/bin/sh\nexec {} \"$@\"\n", env!("CARGO_BIN_EXE_cwk"));
        for (name, script) in [
            ("cwk", engine.as_str()),
            ("hc", "#!/bin/sh\necho 'no server' >&2\nexit 1\n"),
            ("notify-send", "#!/bin/sh\n"),
            ("claude", AGENT),
            ("agy", AGENT),
            ("opencode", AGENT),
        ] {
            let path = top.join("bin").join(name);
            fs::write(&path, script).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let settings = top.join("home/.config/agent-clockwork/settings.toml");
        fs::write(settings, "[host]\nuse = \"process\"\n").unwrap();
        Workplace { top, created: BTreeMap::new() }
    }

    /// Return the lines a command prints, and how it ended if that was not well.
    fn run(&mut self, line: &str) -> Vec<String> {
        let path = env::var("PATH").unwrap();
        let mut command = Command::new("timeout");
        command
            .args(["60", "bash", "-c", &format!("exec 2>&1\n{line}")])
            .current_dir(self.top.join("door"))
            .stdin(Stdio::null())
            .env_clear()
            .env("PATH", format!("{}:{path}", self.top.join("bin").display()))
            .env("HOME", self.top.join("home"))
            .env("XDG_CONFIG_HOME", self.top.join("home/.config"))
            .envs([("USER", "ann"), ("LANG", "C.UTF-8"), ("TZ", "UTC")])
            .envs([("COLUMNS", "100"), ("GIT_CONFIG_NOSYSTEM", "1")])
            .env("GIT_PAGER", "cat");
        for role in ["AUTHOR", "COMMITTER"] {
            command
                .env(format!("GIT_{role}_NAME"), "Ann")
                .env(format!("GIT_{role}_EMAIL"), "ann@example.com")
                .env(format!("GIT_{role}_DATE"), "2026-01-01T12:00:00+0000");
        }
        let today = today();
        let output = command.output().unwrap();
        let printed = String::from_utf8(output.stdout).unwrap();
        let printed = self.with_numbers(printed);
        let mut printed = printed
            .replace(&self.top.display().to_string(), HERE)
            .replace(&today, TODAY);
        for (pattern, name) in CHANGING.into_iter().chain([(COMMIT, "")]) {
            let pattern = Regex::new(pattern).unwrap();
            printed = pattern.replace_all(&printed, name).into_owned();
        }
        let mut lines: Vec<String> =
            printed.lines().map(|line| line.trim_end().to_string()).collect();
        if !output.status.success() {
            lines.push(format!("[{}]", output.status.code().unwrap_or(-1)));
        }
        lines
    }

    /// Give what was created the next number for its ID, on the board too. Lists are
    /// sorted by the ID, so with a random one their order would change.
    fn with_numbers(&mut self, mut printed: String) -> String {
        let id = Regex::new(r"\b(doo|prop)-([0-9a-f]{4})\b").unwrap();
        let named: Vec<(String, String, String)> = id
            .captures_iter(&printed)
            .map(|id| (id[0].to_string(), id[1].to_string(), id[2].to_string()))
            .collect();
        for (old, kind, number) in named {
            let count = self.created.entry(kind.clone()).or_default();
            if (1..=*count).any(|used| format!("{used:04}") == number) {
                continue;
            }
            let files = files_under(&self.top.join("door/.agent-clockwork"));
            let is_named = |path: &PathBuf| last_part(path).starts_with(&old);
            if !files.iter().any(is_named) {
                // Nothing has it: a script named it, or what was to have it was
                // refused.
                if !number.starts_with("000") {
                    printed = printed.replace(&old, &format!("{kind}-none"));
                }
                continue;
            }
            *count += 1;
            let new = format!("{kind}-{count:04}");
            for path in files.iter().filter(|path| path.is_file()) {
                let text = fs::read_to_string(path).unwrap_or_default();
                if text.contains(&old) {
                    fs::write(path, text.replace(&old, &new)).unwrap();
                }
            }
            for path in files.iter().filter(|path| is_named(path)) {
                let name = last_part(path).replace(&old, &new);
                fs::rename(path, path.with_file_name(name)).unwrap();
            }
            printed = printed.replace(&old, &new);
        }
        printed
    }
}

impl Drop for Workplace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.top);
    }
}

fn last_part(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Return what is in a folder, the innermost first, so that each can be renamed.
fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            paths.append(&mut files_under(&entry.path()));
        }
        paths.push(entry.path());
    }
    paths
}

fn today() -> String {
    let output = Command::new("date").args(["-u", "+%F"]).output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Return the script with what its commands print now.
///
/// A command begins with `$ `, and a line that begins with `> ` goes on with it. A line
/// of explanation begins with `#`. Everything else is what was printed.
fn replay(script: &str, workplace: &mut Workplace) -> Vec<String> {
    let mut shown = Vec::new();
    let mut lines = script.lines().peekable();
    while let Some(line) = lines.next() {
        shown.push(line.to_string());
        let Some(first) = line.strip_prefix("$ ") else {
            continue;
        };
        let mut typed = first.to_string();
        while let Some(line) = lines.next_if(|line| line.starts_with("> ")) {
            shown.push(line.to_string());
            typed = format!("{typed}\n{}", &line[2..]);
        }
        let is_output = |line: &&str| !line.is_empty() && !line.starts_with(['$', '#']);
        while lines.next_if(is_output).is_some() {}
        for line in workplace.run(&typed) {
            shown.push(if line.is_empty() {
                "  .".into()
            } else {
                format!("  {line}")
            });
        }
    }
    shown
}

/// Return the first lines that differ, with their numbers.
fn difference(expected: &str, shown: &[String]) -> Option<String> {
    let expected: Vec<&str> = expected.lines().collect();
    let count = expected.len().max(shown.len());
    let place = (0..count).find(|place| {
        expected.get(*place).copied() != shown.get(*place).map(String::as_str)
    })?;
    let from = |lines: Vec<&str>| {
        lines.into_iter().skip(place).take(6).collect::<Vec<_>>().join("\n")
    };
    let shown = shown.iter().map(String::as_str).collect();
    let number = place + 1;
    Some(format!("line {number}\n{}\nis now\n{}", from(expected), from(shown)))
}

#[test]
fn every_script_prints_what_it_says() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/outside");
    let mut paths = files_under(&folder);
    paths.sort();
    assert!(!paths.is_empty());
    let is_recorded = env::var_os("CWK_RECORD").is_some();
    let replay_file = |number: usize, path: &Path| {
        let script = fs::read_to_string(path).unwrap();
        let shown = replay(&script, &mut Workplace::new(number));
        if is_recorded {
            fs::write(path, shown.join("\n") + "\n").unwrap();
        }
        let differs = difference(&script, &shown).filter(|_| !is_recorded);
        differs.map(|text| format!("{}: {text}", last_part(path)))
    };
    let differences: Vec<String> = thread::scope(|scope| {
        let replay_file = &replay_file;
        let running: Vec<_> = paths
            .iter()
            .enumerate()
            .map(|(number, path)| scope.spawn(move || replay_file(number, path)))
            .collect();
        running.into_iter().filter_map(|script| script.join().unwrap()).collect()
    });
    assert!(differences.is_empty(), "{}", differences.join("\n\n"));
}
