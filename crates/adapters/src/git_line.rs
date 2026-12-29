//! Tell what a line for the shell would do with git.
//!
//! An agent program shows the line before it runs it, and acts that the role has no
//! permission for are refused then. The line is only read, never run, so git inside a
//! script is not seen.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use cwk_domain::git_action::GitAction;
use cwk_domain::merge::{Branches, Merge};
use cwk_domain::names::BranchName;

use crate::shell::{self, ShellCommand};
use crate::store::without_dots;

/// Options of `git` itself whose value is the next word.
const GIT_OPTIONS_WITH_VALUE: [&str; 5] =
    ["-C", "-c", "--git-dir", "--work-tree", "--namespace"];

/// Stands for a folder that cannot be told from the line.
const UNKNOWN_FOLDER: &str = "?";

/// How the words begin that put git into another folder from outside: variables, and
/// options of `env` and `sudo`.
const FOLDER_SETTERS: [&str; 6] =
    ["GIT_DIR=", "GIT_WORK_TREE=", "GIT_COMMON_DIR=", "-C", "-D", "--chdir"];

/// Options of `git merge` and `git rebase` that go on with one or undo it.
const FINISHING_OPTIONS: [&str; 5] =
    ["--abort", "--continue", "--quit", "--skip", "--edit-todo"];

/// Options of `git merge` whose value is the next word.
const MERGE_OPTIONS_WITH_VALUE: [&str; 9] = [
    "-m",
    "-F",
    "--file",
    "-s",
    "--strategy",
    "-X",
    "--strategy-option",
    "--into-name",
    "--cleanup",
];

/// Options of `git rebase` whose value is the next word.
const REBASE_OPTIONS_WITH_VALUE: [&str; 8] =
    ["--onto", "-s", "--strategy", "-X", "--strategy-option", "-x", "--exec", "-C"];

/// Options of `git switch` and `git checkout` that make the branch they name.
const NEW_BRANCH_OPTIONS: [&str; 6] =
    ["-c", "-C", "-b", "-B", "--create", "--force-create"];

/// Return what a line does with git that needs permission, in order.
pub fn git_actions(line: &str) -> Vec<GitAction> {
    let commands = commands_of(line);
    commands.iter().filter_map(|words| GitCall::of(words)?.action()).collect()
}

/// Return what is typed after each `git` of a line, or an empty text where only options
/// are.
pub fn subcommands(line: &str) -> Vec<String> {
    let commands = commands_of(line);
    let calls = commands.iter().filter_map(GitCall::of);
    calls.map(|call| call.name.to_string()).collect()
}

/// Return the merges and rebases in a line, with the branches they can change.
///
/// `branch_in` returns the branch that a folder is on before the line runs, or `None`
/// if it is on none. The line starts in `folder`.
pub fn merges(
    line: &str,
    folder: &str,
    branch_in: impl Fn(&Path) -> Option<BranchName>,
) -> Vec<Merge> {
    let mut merges = Vec::new();
    let mut folders = ShellFolders::new(folder, branch_in);
    for command in commands_of(line) {
        if !command.is_after_success {
            folders.allow_for_failure();
        }
        let program = command.program();
        if matches!(program, "cd" | "pushd") {
            folders.enter(operands(&command.words[1..], &[]).first().copied());
            continue;
        }
        if moves_git(&command) && matches!(program, "" | "export" | "declare") {
            folders.enter(None);
            continue;
        }
        let Some(call) = GitCall::of(&command) else {
            continue;
        };
        let places = folders.seen_from(other_folder(&command));
        let is_finishing = call
            .options
            .iter()
            .any(|option| FINISHING_OPTIONS.contains(&option.as_str()));
        match call.name {
            "switch" | "checkout" => {
                for place in places {
                    let after = call.branches_after(folders.branches(&place));
                    folders.switch(place, after);
                }
            }
            "merge" | "rebase" if !is_finishing => {
                let rebased = operands(call.options, &REBASE_OPTIONS_WITH_VALUE);
                if let ("rebase", Some(branch)) = (call.name, rebased.get(1)) {
                    // `git rebase <upstream> <branch>` switches to the branch first.
                    for place in &places {
                        folders.switch(place.clone(), only_name(branch));
                    }
                }
                merges.push(Merge {
                    source: call.merged_branch(),
                    into: all_known(places.iter().map(|place| folders.branches(place))),
                });
            }
            _ => {}
        }
    }
    merges
}

/// Return the commands of a line. In the place of one that `-c alias.x=!…` names stand
/// the commands that git gives to the shell for it.
fn commands_of(line: &str) -> Vec<ShellCommand> {
    let mut commands = Vec::new();
    for command in shell::commands(line) {
        match GitCall::of(&command).and_then(|call| call.shell_line) {
            Some(line) => commands.extend(commands_of(line)),
            None => commands.push(command),
        }
    }
    commands
}

/// The folders a line can be in, and the branches they can be on by then.
///
/// A `cd` or a switch holds as long as commands are joined with `&&`. After that it may
/// have failed, or have ended with its brackets, and both states count.
struct ShellFolders<F> {
    branch_in: F,
    folders: Vec<PathBuf>,
    entered: Vec<PathBuf>,
    switched: BTreeMap<PathBuf, Branches>,
    /// The same, before the switches that may have failed.
    before: BTreeMap<PathBuf, Branches>,
}

impl<F: Fn(&Path) -> Option<BranchName>> ShellFolders<F> {
    fn new(start: &str, branch_in: F) -> ShellFolders<F> {
        let folders = vec![without_dots(Path::new(start))];
        ShellFolders {
            branch_in,
            entered: folders.clone(),
            folders,
            switched: BTreeMap::new(),
            before: BTreeMap::new(),
        }
    }

    /// Take note of a `cd`. Without a name it goes to a folder not known here.
    fn enter(&mut self, name: Option<&str>) {
        self.folders = self.seen_from(Some(name.unwrap_or(UNKNOWN_FOLDER).into()));
        self.entered.extend(self.folders.clone());
    }

    /// Return the folders that `other` can be, or those the line can be in by now.
    fn seen_from(&self, other: Option<PathBuf>) -> Vec<PathBuf> {
        let other = other.unwrap_or_default();
        without_repeats(
            self.folders.iter().map(|folder| without_dots(&folder.join(&other))),
        )
    }

    fn switch(&mut self, folder: PathBuf, branches: Branches) {
        if !self.before.contains_key(&folder) {
            self.before.insert(folder.clone(), self.branches(&folder));
        }
        self.switched.insert(folder, branches);
    }

    /// Take note that what was done so far may have failed.
    fn allow_for_failure(&mut self) {
        self.folders = without_repeats(self.entered.iter().cloned());
        for (folder, branches) in &mut self.switched {
            let before = self.before.get(folder).cloned().flatten();
            *branches = all_known([before, branches.take()]);
        }
        self.before = self.switched.clone();
    }

    /// Return the branches a folder can be on.
    ///
    /// One that was switched can be the same folder by another name.
    fn branches(&self, folder: &Path) -> Branches {
        if let Some(branches) = self.switched.get(folder) {
            return branches.clone();
        }
        let name = folder.to_string_lossy();
        if name.contains(['$', '`', '*', '?', '~']) {
            return None;
        }
        let branch = (self.branch_in)(folder)?.to_string();
        let own = Some(BTreeSet::from([branch]));
        all_known(self.switched.values().cloned().chain([own]))
    }
}

/// What is typed after `git` and its options.
struct GitCall<'a> {
    /// Empty if there are only options. For a name that `-c alias.x=…` gives to another
    /// command, it is that command.
    name: &'a str,
    options: &'a [String],
    /// What an alias gives to the shell, if the name is one of that kind.
    shell_line: Option<&'a str>,
}

impl GitCall<'_> {
    /// Return the call, or `None` for another program.
    fn of(command: &ShellCommand) -> Option<GitCall<'_>> {
        let program = command.program();
        if let Some(name) = program.strip_prefix("git-") {
            // The programs of git can be called without it.
            let options = &command.words[1..];
            return Some(GitCall { name, options, shell_line: None });
        }
        if program != "git" {
            return None;
        }
        let mut place = 1;
        let mut aliases = BTreeMap::new();
        while let Some(word) = command.words.get(place) {
            if GIT_OPTIONS_WITH_VALUE.contains(&word.as_str()) {
                place += 1;
                let value = command.words.get(place).map_or("", String::as_str);
                aliases.extend(alias(value));
            } else if !word.starts_with('-') {
                let meant = aliases.get(&word.to_lowercase()).copied().unwrap_or(word);
                return Some(GitCall {
                    name: meant.split_whitespace().next().unwrap_or_default(),
                    options: &command.words[place + 1..],
                    shell_line: meant.trim_start().strip_prefix('!'),
                });
            }
            place += 1;
        }
        Some(GitCall { name: "", options: &[], shell_line: None })
    }

    fn has_any(&self, options: &[&str]) -> bool {
        self.options.iter().any(|option| options.contains(&option.as_str()))
    }

    /// Return whether one of these letters is given as an option, also as in `-df` or
    /// `-Bmain`. After a letter `with_value` the rest of the word is its value.
    fn has_letter(&self, letters: &str, with_value: &str) -> bool {
        let words = self.options.iter().take_while(|word| *word != "--");
        let mut groups = words
            .filter(|word| !word.starts_with("--"))
            .filter_map(|word| word.strip_prefix('-'));
        groups.any(|group| {
            let end = group.find(|letter| with_value.contains(letter));
            let own = end.map_or(group, |end| &group[..=end]);
            own.contains(|letter| letters.contains(letter))
        })
    }

    fn action(&self) -> Option<GitAction> {
        if matches!(self.options.first().map(String::as_str), Some("-h" | "--help")) {
            return None;
        }
        match self.name {
            "commit" => Some(GitAction::Commit),
            "push" if self.has_any(&["-n", "--dry-run"]) => None,
            "push" => Some(GitAction::Push),
            "pull" => Some(GitAction::Pull),
            "merge" => Some(GitAction::Merge),
            "rebase" => Some(GitAction::Rebase),
            "reset" => Some(GitAction::Reset),
            "switch" | "checkout" => {
                let is_forced =
                    self.has_letter("BC", "bBcC") || self.has_any(&["--force-create"]);
                is_forced.then_some(GitAction::Reset)
            }
            "stash" => match self.options.first().map(String::as_str) {
                Some("list" | "show") => None,
                _ => Some(GitAction::Stash),
            },
            "branch" => {
                let deletes = self.has_letter("d", "u") || self.has_any(&["--delete"]);
                let is_forced = self.has_letter("f", "u") || self.has_any(&["--force"]);
                if self.has_letter("MC", "u") || (is_forced && !deletes) {
                    Some(GitAction::Reset)
                } else if self.has_letter("D", "u") || is_forced {
                    Some(GitAction::ForceDeleteBranch)
                } else {
                    deletes.then_some(GitAction::DeleteBranch)
                }
            }
            _ => None,
        }
    }

    /// Return the one branch that is merged, or `None` if the line does not name it.
    fn merged_branch(&self) -> Option<String> {
        if self.name != "merge" {
            return None;
        }
        match operands(self.options, &MERGE_OPTIONS_WITH_VALUE)[..] {
            [only] => literal_name(only),
            _ => None,
        }
    }

    /// Return the branches the folder can be on after a switch.
    fn branches_after(&self, before: Branches) -> Branches {
        for pair in self.options.windows(2) {
            if NEW_BRANCH_OPTIONS.contains(&pair[0].as_str()) {
                return only_name(&pair[1]);
            }
        }
        for option in self.options {
            let name = NEW_BRANCH_OPTIONS.iter().filter(|new| new.len() == 2);
            let mut names = name.filter_map(|new| option.strip_prefix(new));
            if let Some(name) = names.find(|name| !name.is_empty()) {
                return only_name(name);
            }
        }
        let all_but_last = self.options.split_last().map_or(&[][..], |(_, rest)| rest);
        if all_but_last.iter().any(|option| option == "--") {
            // Files are named after it, and the branch stays.
            return before;
        }
        let named = operands(self.options, &[]);
        if named.iter().any(|word| literal_name(word).is_none()) {
            return None;
        }
        match named[..] {
            // `git checkout x` takes a branch or a file.
            [only] if self.name == "checkout" => all_known([before, only_name(only)]),
            [only] => only_name(only),
            // None, or files of another commit, which `git switch` does not take.
            _ => before,
        }
    }
}

/// Return the name and the text of an alias, as `alias.p=push origin` sets it. Git does
/// not tell capital letters from small ones there.
fn alias(setting: &str) -> Option<(String, &str)> {
    let (name, text) = setting.split_once('=')?;
    let name = name.to_lowercase().strip_prefix("alias.")?.to_string();
    Some((name, text))
}

/// Return whether something before git, or a variable, names a folder for it.
fn moves_git(command: &ShellCommand) -> bool {
    let is_setting = matches!(command.program(), "export" | "declare");
    let set: &[String] = if is_setting { &command.words } else { &[] };
    let mut words = command.prefixes.iter().chain(set);
    words.any(|word| FOLDER_SETTERS.iter().any(|setter| word.starts_with(setter)))
}

/// Return the folder that git is told to work in, or `None` if it is not told.
fn other_folder(command: &ShellCommand) -> Option<PathBuf> {
    if moves_git(command) {
        return Some(UNKNOWN_FOLDER.into());
    }
    let mut folder: Option<PathBuf> = None;
    let mut rest = command.words[1..].iter();
    while let Some(word) = rest.next().filter(|word| word.starts_with('-')) {
        if word.starts_with("--git-dir") || word.starts_with("--work-tree") {
            return Some(UNKNOWN_FOLDER.into());
        }
        if GIT_OPTIONS_WITH_VALUE.contains(&word.as_str()) {
            let value = rest.next().map_or("", String::as_str);
            if word == "-C" {
                folder = Some(folder.unwrap_or_default().join(value));
            }
        }
    }
    folder
}

/// Return all the branches together, or `None` if some are not known.
fn all_known(several: impl IntoIterator<Item = Branches>) -> Branches {
    let several: Option<Vec<BTreeSet<String>>> = several.into_iter().collect();
    Some(several?.into_iter().flatten().collect())
}

fn only_name(word: &str) -> Branches {
    literal_name(word).map(|name| BTreeSet::from([name]))
}

/// Return a name as it is typed, or `None` if the shell or git still replaces it.
fn literal_name(word: &str) -> Option<String> {
    let is_replaced = word == "-"
        || word.starts_with('@')
        || word.contains(['$', '`', '*', '?', '~', '^', '{']);
    (!is_replaced).then(|| word.to_string())
}

/// Return the words that are neither options nor the value of one.
fn operands<'a>(options: &'a [String], with_value: &[&str]) -> Vec<&'a str> {
    let mut operands = Vec::new();
    let mut rest = options.iter().map(String::as_str);
    while let Some(word) = rest.next() {
        if with_value.contains(&word) {
            rest.next();
        } else if word == "-" || !word.starts_with('-') {
            operands.push(word);
        }
    }
    operands
}

fn without_repeats(paths: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut different = Vec::new();
    for path in paths {
        if !different.contains(&path) {
            different.push(path);
        }
    }
    different
}
