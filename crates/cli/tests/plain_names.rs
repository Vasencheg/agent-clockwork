//! Names and texts in the source say what they mean. What a compiler cannot see is
//! looked for here: a name that says nothing, and a module without an explanation.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

/// Names of variables, parameters and fields that do not say what they hold.
const VAGUE_NAMES: &str = "said one there whose whom theirs those yours wrong kept \
    came_to found left told what now was again about here way it more around away beside awaited stuck doubt lend only";

/// Words that the glossary refuses for our things, and that have an ordinary meaning.
const ORDINARY_WORDS: [&str; 8] =
    ["container", "port", "blocked", "done", "card", "worker", "specialist", "motor"];

/// The top of the repository.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn add_sources(folder: &Path, files: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            add_sources(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "rs" || extension == "md")
        {
            let top = repository();
            let name = path.strip_prefix(top.join("crates"));
            let name = name.or(path.strip_prefix(&top)).unwrap();
            files
                .push((name.display().to_string(), fs::read_to_string(&path).unwrap()));
        }
    }
}

/// Return the names and the texts of all files in the `src` or `tests` of each crate.
fn sources(folder: &str) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for layer in
        ["domain", "operations", "adapters", "application", "presenters", "cli"]
    {
        let folder = repository().join("crates").join(layer).join(folder);
        if folder.is_dir() {
            add_sources(&folder, &mut files);
        }
    }
    assert!(!files.is_empty());
    files
}

/// Return the lines of code without their comments and texts.
fn code_of(source: &str) -> impl Iterator<Item = (usize, String)> {
    let text = Regex::new(r#""(?:[^"\\]|\\.)*""#).unwrap();
    source.lines().enumerate().map(move |(number, line)| {
        let line = text.replace_all(line, "\"\"");
        (number + 1, line.split("//").next().unwrap_or_default().to_string())
    })
}

#[test]
fn no_variable_parameter_or_field_has_a_vague_name() {
    let vague: Vec<&str> = VAGUE_NAMES.split_whitespace().collect();
    let vague = vague.join("|");
    // `let name`, `name: Type`, `|name|` and `Some(name) =>`.
    let introduced = Regex::new(&format!(
        r"\blet (?:mut )?(?:{vague})\b|(?:^|[(,|]|\bpub )\s*(?:mut )?(?:{vague}): |\|&*(?:{vague})\||\|&*(?:{vague}), |, &*(?:{vague})\||\((?:{vague})\) =>|\bfor (?:{vague}) in\b"
    ))
    .unwrap();
    let mut found_names = Vec::new();
    for (name, source) in sources("src").into_iter().chain(sources("tests")) {
        for (number, line) in code_of(&source) {
            if introduced.is_match(&line) {
                found_names.push(format!("{name}:{number} {}", line.trim()));
            }
        }
    }
    assert!(found_names.is_empty(), "{}", found_names.join("\n"));
}

#[test]
fn no_function_has_a_vague_name() {
    // `each` and `both` do not say of what, and `about` not what is made.
    let vague = format!("{VAGUE_NAMES} each both about");
    let vague = vague.split_whitespace().collect::<Vec<_>>().join("|");
    let introduced = Regex::new(&format!(r"\bfn (?:{vague})\b")).unwrap();
    let mut lines = Vec::new();
    for (name, source) in sources("src") {
        for (number, line) in code_of(&source) {
            if introduced.is_match(&line) {
                lines.push(format!("{name}:{number} {}", line.trim()));
            }
        }
    }
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

#[test]
fn no_two_types_differ_by_a_last_s() {
    let declared = Regex::new(r"\b(?:struct|enum|trait|type) (\w+)").unwrap();
    let mut types = BTreeSet::new();
    for (_, source) in sources("src") {
        for (_, line) in code_of(&source) {
            types.extend(declared.captures(&line).map(|name| name[1].to_string()));
        }
    }
    let pairs: Vec<_> =
        types.iter().filter(|name| types.contains(&format!("{name}s"))).collect();
    assert!(pairs.is_empty(), "{pairs:?}");
}

#[test]
fn a_text_says_who_it_means() {
    // `somebody told` stays, as the journals that exist have it.
    let vague =
        Regex::new(r"\b(?:[Ww]hoever|[Nn]obody|[Aa]nybody|[Ss]omebody)\b(.{0,5})")
            .unwrap();
    let mut lines = Vec::new();
    for (name, source) in sources("src") {
        for (number, line) in source.lines().enumerate() {
            let is_vague =
                vague.captures_iter(line).any(|word| !word[1].starts_with(" told"));
            if is_vague {
                lines.push(format!("{name}:{} {}", number + 1, line.trim()));
            }
        }
    }
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

#[test]
fn no_text_uses_a_word_that_the_glossary_refuses() {
    let path = repository().join("docs/architecture/domain-language.md");
    let glossary = fs::read_to_string(path).unwrap();
    let section = glossary.split("### Words we do not use").nth(1).unwrap();
    let section = section.split("---").next().unwrap();
    let words = Regex::new(r"`([a-z-]+)`").unwrap();
    // What stands behind the colon is the word to use instead.
    let entries = section.lines().filter_map(|line| line.split(':').next());
    let section = entries.collect::<Vec<_>>().join("\n");
    let refused: Vec<String> = words
        .captures_iter(&section)
        .map(|word| word[1].to_string())
        .filter(|word| !ORDINARY_WORDS.contains(&word.as_str()))
        .collect();
    assert!(refused.contains(&"subtask".to_string()));
    let refused = Regex::new(&format!(r"(?i)\b(?:{})s?\b", refused.join("|"))).unwrap();
    let mut lines = Vec::new();
    let mut texts = sources("src");
    add_sources(&repository().join("assets"), &mut texts);
    assert!(texts.iter().any(|(name, _)| name.starts_with("assets/skills")));
    for (name, text) in texts {
        for (number, line) in text.lines().enumerate() {
            if refused.is_match(line) {
                lines.push(format!("{name}:{} {}", number + 1, line.trim()));
            }
        }
    }
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

#[test]
fn the_glossary_names_only_what_the_code_has() {
    let path = repository().join("docs/architecture/domain-language.md");
    let glossary = fs::read_to_string(path).unwrap();
    let code: String = sources("src").into_iter().map(|(_, source)| source).collect();
    let name = Regex::new(r"`([A-Z][A-Za-z]+|[a-z]+_[a-z_]+)`").unwrap();
    let names: BTreeSet<_> =
        name.captures_iter(&glossary).map(|name| name[1].to_string()).collect();
    assert!(names.contains("Task") && names.contains("in_work_order"));
    let is_missing = |name: &&String| {
        let declared = format!(
            r"(?m)\b(?:struct|enum|trait|type|fn) {name}\b|^    {name}(?:,| \{{|\()"
        );
        // The names in `names.rs` are made by a macro.
        !Regex::new(&declared).unwrap().is_match(&code)
    };
    let missing: Vec<_> = names.iter().filter(is_missing).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn only_the_theme_chooses_a_colour() {
    let (theme, others): (Vec<_>, Vec<_>) = sources("src")
        .into_iter()
        .filter(|(name, _)| name != "presenters/src/text.rs")
        .partition(|(name, _)| name == "presenters/src/theme.rs");
    let colour = Regex::new(r"\b(?:Colour|is_bold)\b").unwrap();
    assert!(colour.is_match(&theme[0].1));
    for (name, source) in others {
        assert!(!colour.is_match(&source), "{name}");
    }
}

#[test]
fn the_head_of_a_module_has_a_title_and_an_explanation() {
    let end_of_sentence = Regex::new(r"[.?!](?:\s|$)").unwrap();
    let mut bare = Vec::new();
    for (name, source) in sources("src") {
        let head: Vec<&str> =
            source.lines().map_while(|line| line.strip_prefix("//!")).collect();
        if end_of_sentence.find_iter(&head.join("\n")).count() < 2 {
            bare.push(name);
        }
    }
    assert!(bare.is_empty(), "{}", bare.join("\n"));
}

/// Return the texts of a source with the number of the line on which each begins. The
/// comments are left out.
fn texts_of(source: &str) -> Vec<(usize, String)> {
    let part =
        Regex::new(r#"(?s)//[^\n]*|'(?:\\.|[^'\\])'|"((?:[^"\\]|\\.)*)""#).unwrap();
    let texts = part.captures_iter(source).filter_map(|parts| parts.get(1));
    let number = |start: usize| source[..start].matches('\n').count() + 1;
    texts.map(|text| (number(text.start()), text.as_str().to_string())).collect()
}

/// Fail if a text matches in a file that is not one of the `exempt`.
fn assert_no_text(refused: &Regex, exempt: &[&str]) {
    // The commands of other programs are the same for a person and an agent.
    let command_of_other = Regex::new(r"`(?:git|hc) [^`]*`").unwrap();
    let mut lines = Vec::new();
    for (name, source) in sources("src") {
        if exempt.iter().any(|start| name.starts_with(start)) {
            continue;
        }
        for (number, text) in texts_of(&source) {
            if refused.is_match(&command_of_other.replace_all(&text, "")) {
                lines.push(format!("{name}:{number} {text}"));
            }
        }
    }
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

#[test]
fn no_text_below_the_presenters_names_a_command_option_or_skill() {
    // An option is refused where it stands in a sentence. Alone it is typed after
    // another program.
    let refused =
        Regex::new(r"\bcwk [a-z]|[ `(]--[a-z]|^--[a-z-]+ [a-z]|\bcwk-[a-z]+-[a-z]+")
            .unwrap();
    for text in ["--how is missing.", "type cwk board", "see cwk-task-ask"] {
        assert!(refused.is_match(text), "{text}");
    }
    // The hooks call the engine, so their command lines are made there.
    assert_no_text(&refused, &["presenters", "cli", "adapters/src/hooks.rs"]);
}

#[test]
fn only_the_presenters_draw_marks() {
    let mark = Regex::new("[\u{2500}-\u{2bff}]").unwrap();
    assert!(mark.is_match("\u{2717} refused"));
    assert_no_text(&mark, &["presenters"]);
}

#[test]
fn no_text_names_a_role_of_the_library() {
    let folder = repository().join("assets/roles");
    let names = fs::read_dir(folder).unwrap().map(|entry| {
        let path = entry.unwrap().path();
        path.file_stem().unwrap().to_str().unwrap().to_string()
    });
    let names = names.collect::<Vec<_>>().join("|");
    assert!(names.contains("architect"));
    assert_no_text(&Regex::new(&format!(r"\b(?:{names})\b")).unwrap(), &[]);
}

#[test]
fn agent_programs_are_told_apart_in_one_place() {
    // Each has a module of its own. A choice elsewhere is one that a new program misses.
    let homes = ["domain/src/conversation.rs", "adapters/src/providers.rs"];
    let named = Regex::new(r"\bProvider::[A-Z][a-z]").unwrap();
    let mut choices = Vec::new();
    for (name, source) in sources("src") {
        let lines = code_of(&source).filter(|(_, line)| named.is_match(line));
        let places =
            lines.map(|(number, line)| format!("{name}:{number} {}", line.trim()));
        choices.extend(places.filter(|_| !homes.contains(&&*name)));
        let matches = source.matches("match provider").count();
        assert!(name != homes[1] || matches == 1, "{name} chooses {matches} times");
    }
    assert!(choices.is_empty(), "{}", choices.join("\n"));
}

#[test]
fn a_presenter_reads_nothing_by_itself() {
    // No file, no variable, no clock and no program: the same values look the same.
    let reading = Regex::new(
        r"\bstd::(?:fs|env|process|io|time)\b|\bis_file\(|\bis_dir\(|\bexists\(|\bLocal\b|\bUtc\b|\bnow\(",
    )
    .unwrap();
    let mut lines = Vec::new();
    for (name, source) in sources("src") {
        for (number, line) in code_of(&source) {
            if name.starts_with("presenters") && reading.is_match(&line) {
                lines.push(format!("{name}:{number} {}", line.trim()));
            }
        }
    }
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

#[test]
fn no_crate_hands_on_a_module_of_another() {
    // `cli` may not use the adapters, and not by another name either.
    let handed_on = Regex::new(r"^\s*pub use cwk_\w+(?:::\w+)?(?:::\*)?;").unwrap();
    for (name, source) in sources("src") {
        for (number, line) in code_of(&source) {
            assert!(!handed_on.is_match(&line), "{name}:{number} {}", line.trim());
        }
    }
}

#[test]
fn the_map_names_every_module() {
    let path = repository().join("docs/architecture/what-calls-what.md");
    let map = fs::read_to_string(path).unwrap();
    let missing: Vec<String> = sources("src")
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| !name.ends_with("/lib.rs"))
        .filter(|name| !map.contains(name.rsplit('/').next().unwrap()))
        .collect();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
