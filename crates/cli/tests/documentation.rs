//! The documentation names what the program has: all of it, and nothing else. What a page
//! says beyond that is for a reader to check.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use cwk_domain::conversation::Provider;
use regex::Regex;

use project::Project;

/// Options of other programs that the pages tell of, and the one that every command has.
const OTHER_OPTIONS: [&str; 10] = [
    "--help",
    "--dangerously-skip-permissions",
    "--auto",
    "--disallowed-tools",
    "--plugin-dir",
    "--add-dir",
    "--settings",
    "--force",
    "--no-verify",
    "--standalone",
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn page(path: &str) -> String {
    fs::read_to_string(repository().join(path)).unwrap()
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

/// Return the Markdown files in a folder and beneath it, by their path from the top of
/// the repository.
fn pages_in(folder: &str) -> Vec<String> {
    let mut pages = Vec::new();
    for entry in fs::read_dir(repository().join(folder)).unwrap() {
        let path = entry.unwrap().path();
        let name = path.strip_prefix(repository()).unwrap().display().to_string();
        if path.is_dir() {
            pages.extend(pages_in(&name));
        } else if name.ends_with(".md") {
            pages.push(name);
        }
    }
    pages.sort();
    pages
}

/// Return the pages for those who use the program.
fn pages_for_users() -> Vec<String> {
    let pages = pages_in("docs").into_iter();
    let pages = pages.filter(|page| !page.starts_with("docs/architecture/"));
    let others = ["README.md".to_string(), "llms.txt".to_string()];
    pages.chain(pages_in("examples")).chain(others).collect()
}

/// Return the first cells of the rows of all tables in a text.
fn first_cells(text: &str) -> Vec<String> {
    let rows = text.lines().filter_map(|line| line.strip_prefix("| "));
    rows.map(|row| row.split(" | ").next().unwrap().to_string()).collect()
}

/// Return the names that a list explains, one at the beginning of each point.
fn listed_names(text: &str) -> Vec<String> {
    let name = regex(r"(?m)^- `([^`]+)`: ");
    name.captures_iter(text).map(|captures| captures[1].to_string()).collect()
}

/// Return what stands between backticks.
fn code_in(text: &str) -> Vec<String> {
    let code = regex("`([^`]+)`");
    code.captures_iter(text).map(|captures| captures[1].to_string()).collect()
}

/// Return the names of the files in a folder of the assets, without their endings.
fn asset_names(folder: &str) -> BTreeSet<String> {
    let entries = fs::read_dir(repository().join("assets").join(folder)).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths.map(|path| path.file_stem().unwrap().to_string_lossy().into_owned()).collect()
}

fn help(project: &Project, words: &[&str]) -> String {
    let output = project.run(&[words, &["--help"]].concat());
    assert!(output.status.success(), "{words:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Return all commands with their help, by names such as `task new` or `board`.
fn commands(project: &Project) -> BTreeMap<String, String> {
    let subject = regex(r"^│ ([a-z]+) {2,}\S");
    let acts = regex(r"^│ {5,}((?:[a-z-]+ {2,})*[a-z-]+) *│$");
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut last = String::new();
    for line in help(project, &[]).lines() {
        if let Some(captures) = subject.captures(line) {
            last = captures[1].to_string();
            names.insert(last.clone(), Vec::new());
        } else if let Some(captures) = acts.captures(line) {
            let acts = captures[1].split_whitespace().map(str::to_string);
            names.get_mut(&last).unwrap().extend(acts);
        }
    }
    let mut commands = BTreeMap::new();
    for (subject, acts) in names {
        if acts.is_empty() {
            commands.insert(subject.clone(), help(project, &[&subject]));
        }
        for act in acts {
            let text = help(project, &[&subject, &act]);
            commands.insert(format!("{subject} {act}"), text);
        }
    }
    assert!(commands.contains_key("board") && commands.contains_key("task new"));
    commands
}

#[test]
fn every_command_is_in_the_reference() {
    let project = Project::new("docs-commands");
    let names = listed_names(&page("docs/reference/commands.md"));
    let described: BTreeSet<String> = names
        .iter()
        .filter_map(|name| name.strip_prefix("cwk ").map(str::to_string))
        .collect();
    let mut commands: BTreeSet<String> = commands(&project).into_keys().collect();
    // It has a section of its own.
    assert!(commands.remove("ipc"));
    assert_eq!(described, commands);
}

#[test]
fn a_command_that_a_page_shows_exists_with_its_options() {
    let project = Project::new("docs-options");
    let commands = commands(&project);
    let subjects: BTreeSet<&str> =
        commands.keys().map(|name| name.split(' ').next().unwrap()).collect();
    let shown =
        regex(r"(?m)(?:^|[`$ ])cwk (?:ipc )?([a-z]+)(?: ([a-z][a-z-]+))?([^`\n]*)");
    let option = regex(r"(?:^| )--([a-z][a-z-]*)");
    let mut count = 0;
    for name in pages_for_users() {
        let text = page(&name);
        // Commands stand in blocks and between backticks. A drawing is no command.
        let blocks = regex(r"(?s)```(?:sh|console)\n(.*?)```");
        let blocks = blocks.captures_iter(&text).map(|block| block[1].to_string());
        let prose = regex(r"(?s)```.*?```").replace_all(&text, "").into_owned();
        for code in blocks.chain(code_in(&prose).into_iter()) {
            let lines = code.lines().filter(|line| !line.contains(['│', '╭', '╰']));
            for line in lines {
                let line = line.split("  #").next().unwrap();
                for captures in shown.captures_iter(line) {
                    let act = captures.get(2).map_or("", |act| act.as_str());
                    let full = format!("{} {act}", &captures[1]);
                    let help =
                        commands.get(&full).or_else(|| commands.get(&captures[1]));
                    let is_subject = act.is_empty() && subjects.contains(&captures[1]);
                    assert!(help.is_some() || is_subject, "{name}: {line}");
                    for option in option.captures_iter(&captures[3]) {
                        let written = format!("--{}", &option[1]);
                        let as_word = regex(&format!("{written}(?:[^a-z-]|$)"));
                        let is_known = written == "--help"
                            || help.is_some_and(|help| as_word.is_match(help));
                        assert!(is_known, "{name}: {written} in {line}");
                    }
                    count += 1;
                }
            }
        }
    }
    assert!(count > 50, "{count}");
}

#[test]
fn an_option_that_stands_alone_in_a_page_is_one_of_some_command() {
    let project = Project::new("docs-lone-options");
    let help: String = commands(&project).into_values().collect();
    let option = regex(r"^--[a-z][a-z-]*");
    let mut count = 0;
    for name in pages_for_users() {
        let prose = regex(r"(?s)```.*?```").replace_all(&page(&name), "").into_owned();
        for code in code_in(&prose) {
            let Some(written) = option.find(&code).map(|option| option.as_str()) else {
                continue;
            };
            let as_word = regex(&format!("{written}(?:[^a-z-]|$)"));
            let is_known = OTHER_OPTIONS.contains(&written) || as_word.is_match(&help);
            assert!(is_known, "{name}: {code}");
            count += 1;
        }
    }
    assert!(count > 10, "{count}");
}

#[test]
fn every_setting_is_in_the_reference_with_its_default() {
    let mut settings = BTreeMap::new();
    let mut section = String::new();
    let (heading, value) = (
        regex(r"^#?\[([a-z]+)[^\]]*\]$"),
        regex(r"^(#?)([a-z_]+) = (.*?)(?: {2,}#.*)?$"),
    );
    for line in page("assets/settings.example.toml").lines() {
        if let Some(captures) = heading.captures(line) {
            section = captures[1].to_string();
        } else if let Some(captures) = value.captures(line) {
            let default = captures[1].is_empty().then(|| captures[3].to_string());
            settings.insert(format!("[{section}] {}", &captures[2]), default);
        }
    }
    let mut described = BTreeSet::new();
    let heading = regex(r"^#+ `\[([a-z]+)[^\]]*\]`$");
    let default = regex(r" Default: `([^`]+)`\.$");
    let mut section = String::new();
    for line in page("docs/reference/settings.md").lines() {
        if let Some(captures) = heading.captures(line) {
            section = captures[1].to_string();
        } else if line.starts_with("## ") {
            section.clear();
        } else if let Some(name) =
            listed_names(line).pop().filter(|_| !section.is_empty())
        {
            let name = format!("[{section}] {name}");
            // A setting that the example only shows in a comment has no default there.
            if let Some(Some(known)) = settings.get(&name) {
                let written =
                    default.captures(line).map(|captures| captures[1].to_string());
                let is_explained = line.contains("y default");
                assert!(
                    is_explained || written.as_ref() == Some(known),
                    "{name}: {known}"
                );
            }
            described.insert(name);
        }
    }
    let settings: BTreeSet<String> = settings.into_keys().collect();
    assert_eq!(described, settings);
}

#[test]
fn every_role_skill_and_document_of_the_engine_is_in_the_reference() {
    let text = page("docs/reference/shipped-roles.md");
    let cells = first_cells(&text);
    let mut described: BTreeSet<String> =
        cells.iter().flat_map(|cell| code_in(cell)).collect();
    described.extend(listed_names(&text));
    let shipped = ["roles", "skills", "documents"].map(asset_names);
    assert_eq!(described, shipped.into_iter().flatten().collect());
}

#[test]
fn a_skill_that_the_reference_gives_to_every_role_is_in_every_role() {
    let text = page("docs/reference/shipped-roles.md");
    let table = text.split("| For every role | Use |").nth(1).unwrap();
    let table = table.split("\n\n").next().unwrap();
    let skills: Vec<String> =
        first_cells(table).iter().flat_map(|cell| code_in(cell)).collect();
    assert!(!skills.is_empty());
    for role in asset_names("roles") {
        let text = page(&format!("assets/roles/{role}.md"));
        for skill in &skills {
            assert!(text.contains(&format!("\"{skill}\"")), "{role}: {skill}");
        }
    }
}

/// Return the text of all modules of the program.
fn source_code() -> String {
    let mut folders = vec![repository().join("crates")];
    let mut code = String::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() && !path.ends_with("tests") {
                folders.push(path);
            } else if path.extension().is_some_and(|ending| ending == "rs") {
                code += &fs::read_to_string(path).unwrap();
            }
        }
    }
    code
}

#[test]
fn what_the_map_names_in_a_module_is_in_the_code() {
    let code = source_code();
    let defined = regex(
        r"\b(?:fn|struct|enum|trait|type|const|static|mod|macro_rules!) (?:r#)?(\w+)",
    );
    let defined: BTreeSet<&str> = defined
        .captures_iter(&code)
        .map(|captures| captures.get(1).unwrap().as_str())
        .collect();
    let text = page("docs/architecture/what-calls-what.md");
    let method = regex(r"\b[A-Z]\w+::([a-z_]+)");
    let mut names: Vec<String> =
        method.captures_iter(&text).map(|captures| captures[1].to_string()).collect();
    let (module, name) = (regex(r"^`[a-z_/]+\.rs`$"), regex(r"^\w+$"));
    for line in text.lines() {
        let cells: Vec<&str> =
            line.trim_matches('|').split(" | ").map(str::trim).collect();
        if cells.len() > 2 && module.is_match(cells[0]) {
            names.extend(
                code_in(cells[1]).into_iter().filter(|code| name.is_match(code)),
            );
        }
    }
    assert!(names.len() > 100, "{}", names.len());
    let missing: Vec<&String> =
        names.iter().filter(|name| !defined.contains(name.as_str())).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_readme_says_how_each_agent_program_is_supported() {
    let cells = first_cells(&page("README.md"));
    let described: BTreeSet<String> =
        cells.iter().flat_map(|cell| code_in(cell)).collect();
    for provider in Provider::ALL.map(Provider::as_text) {
        assert!(described.contains(provider), "{provider}");
    }
}

#[test]
fn a_paragraph_is_one_line() {
    let begins_a_block = regex(r"^\s*(?:\||#|<|>|[-*] |\d+\. |---|$)");
    let has_no_end = regex(r"^\s*(?:\||#|<|---|$)|^> ?(?:\[!.*)?$");
    for name in [
        pages_in("docs"),
        ["README.md", "CONTRIBUTING.md", "AGENTS.md", "llms.txt"]
            .map(String::from)
            .to_vec(),
    ]
    .concat()
    {
        let mut is_code = false;
        let text = page(&name);
        let mut before = "";
        for line in text.lines() {
            let is_fence = line.trim_start().starts_with("```");
            is_code ^= is_fence;
            if is_code || is_fence {
                before = "";
                continue;
            }
            let is_quoted = before.starts_with("> ") && line.starts_with("> ");
            let part = if is_quoted { &line[2..] } else { line };
            let goes_on =
                !begins_a_block.is_match(part) && !has_no_end.is_match(before);
            assert!(!goes_on, "{name}: \"{line}\" belongs to the line before it");
            before = line;
        }
    }
}

/// A narrow window squeezes the first column, and a command breaks at its spaces.
#[test]
fn a_command_stands_in_no_table() {
    for name in pages_for_users() {
        let text = page(&name);
        let row =
            text.lines().find(|line| line.starts_with('|') && line.contains("`cwk "));
        assert!(row.is_none(), "{name}: make it a list: {row:?}");
    }
}

/// GitHub joins the words of a heading with hyphens. Other programs look for the heading
/// itself, and such a link does nothing there.
#[test]
fn a_link_inside_a_page_works_outside_of_github() {
    let link = regex(r"\]\(#[^)]*-[^)]*\)");
    for name in [pages_in("docs"), vec!["README.md".into()]].concat() {
        let text = page(&name);
        let dead: Vec<&str> = link.find_iter(&text).map(|part| part.as_str()).collect();
        assert!(dead.is_empty(), "{name}: {dead:?}");
    }
}

/// A narrow window breaks the lines of a frame, and nobody compares it with the program.
#[test]
fn what_the_program_prints_in_a_frame_is_a_picture() {
    for name in [pages_in("docs"), vec!["README.md".into()]].concat() {
        assert!(!page(&name).contains(['╭', '╰']), "{name}: see picture.rs");
    }
}

/// GitHub shows a page without a way to the list that it belongs to.
#[test]
fn a_page_begins_with_the_way_back() {
    let sections = regex(r"(?m)^## (.+)$");
    let contents = page("docs/README.md");
    for name in pages_in("docs") {
        let way_back = match name.split('/').nth(2) {
            None => "[Agent Clockwork](../README.md) / Documentation".to_string(),
            Some(_) => {
                let folder = name.split('/').nth(1).unwrap().replace('-', " ");
                let section = sections
                    .captures_iter(&contents)
                    .map(|captures| captures[1].to_string())
                    .find(|section| section.to_lowercase() == folder);
                let section = section.unwrap();
                format!(
                    "[Agent Clockwork](../../README.md) / \
                     [Documentation](../README.md) / {section}"
                )
            }
        };
        assert_eq!(page(&name).lines().next(), Some(way_back.as_str()), "{name}");
    }
}

/// Return the names by which links lead to the headings of a page.
fn anchors(text: &str) -> BTreeSet<String> {
    let text = regex(r"(?s)```.*?```").replace_all(text, "").into_owned();
    let headings = text.lines().filter(|line| line.starts_with('#'));
    let anchor = |heading: &str| {
        let words = heading.trim_start_matches('#').trim().to_lowercase();
        let is_kept =
            |letter: &char| letter.is_alphanumeric() || " -_".contains(*letter);
        words.chars().filter(is_kept).collect::<String>().replace(' ', "-")
    };
    headings.map(anchor).collect()
}

#[test]
fn a_link_leads_to_a_page_and_a_heading_that_exist() {
    let link = regex(r"\]\(([^)\s]+)\)");
    let mut linked = BTreeSet::new();
    for name in [
        pages_in("docs"),
        ["README.md", "CONTRIBUTING.md", "AGENTS.md", "llms.txt"]
            .map(String::from)
            .to_vec(),
    ]
    .concat()
    {
        let text = regex(r"(?s)```.*?```").replace_all(&page(&name), "").into_owned();
        for captures in link.captures_iter(&text) {
            if captures[1].starts_with("http") {
                continue;
            }
            let (file, anchor) =
                captures[1].split_once('#').unwrap_or((&captures[1], ""));
            let own = repository().join(&name);
            let target =
                if file.is_empty() { own } else { own.parent().unwrap().join(file) };
            let target = target.canonicalize();
            assert!(target.is_ok(), "{name}: {}", &captures[1]);
            let target = target.unwrap();
            if !anchor.is_empty() {
                let text = fs::read_to_string(&target).unwrap();
                assert!(anchors(&text).contains(anchor), "{name}: {}", &captures[1]);
            }
            if name == "docs/README.md" {
                linked.insert(target);
            }
        }
    }
    for name in pages_in("docs").iter().filter(|name| *name != "docs/README.md") {
        assert!(linked.contains(&repository().join(name)), "{name} is in no list");
    }
}

#[test]
fn the_landing_page_shows_commands_and_files_that_exist() {
    let project = Project::new("docs-landing-page");
    let commands = commands(&project);
    let html = page("site/index.html");

    let shown = regex("<code>cwk ([^<]+)</code>");
    let shown: Vec<&str> = shown
        .captures_iter(&html)
        .map(|captures| captures.extract::<1>().1[0])
        .collect();
    assert!(shown.len() >= 4, "{shown:?}");
    for name in shown {
        assert!(commands.contains_key(name), "cwk {name}");
    }

    let install = regex(r#"(?s)<code id="line">(.*?)</code>"#);
    let install = &install.captures(&html).unwrap()[1];
    assert!(page("README.md").contains(&format!("```sh\n{install}\n```")), "{install}");

    let target = regex(r#"(?:href|src)="([^"]+)"|url\(([^)]+)\)"#);
    let in_repository =
        regex("^https://github.com/Vasencheg/agent-clockwork/[a-z]+/main/");
    let mut count = 0;
    for captures in target.captures_iter(&html) {
        let target = captures.get(1).or(captures.get(2)).unwrap().as_str();
        let target = target.trim_matches(['"', '\'']);
        if let Some(id) = target.strip_prefix('#') {
            assert!(html.contains(&format!("id=\"{id}\"")), "{target}");
        } else if let Some(start) = in_repository.find(target) {
            let path = target[start.end()..].split('#').next().unwrap();
            assert!(repository().join(path).exists(), "{target}");
        } else if !target.starts_with("https://") {
            assert!(repository().join("site").join(target).exists(), "{target}");
        }
        count += 1;
    }
    assert!(count > 10, "{count}");
}
