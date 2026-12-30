//! Roles, skills, prompts and documents name only what the engine has. An agent copies
//! what it reads, so a command or a file that does not exist costs it a turn.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::{env, fs};

use cwk_domain::failure::{Failure, Remedy};
use cwk_domain::names::{ResourceId, TaskId};
use cwk_presenters::refusal;
use regex::Regex;

use project::{Project, isolated};

/// Commands of the person that a text for an agent may talk about.
const COMMANDS_OF_PERSON: [&str; 4] =
    ["motor start", "answer", "resource hold", "resource release"];

/// What a skill ends with, so that the agent goes on with its own order of work.
const WAY_BACK: &str = "\nNext: go back to the step that sent you here.\n";

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

/// Return the names and texts of the Markdown files in a folder of the assets.
fn texts_in(folder: &str) -> BTreeMap<String, String> {
    let mut texts = BTreeMap::new();
    for entry in fs::read_dir(assets().join(folder)).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let file = if path.is_dir() { path.join("SKILL.md") } else { path };
        texts.insert(name, fs::read_to_string(file).unwrap());
    }
    assert!(!texts.is_empty());
    texts
}

/// Return the texts of all kinds, by names such as `roles/reviewer`.
fn all_texts() -> BTreeMap<String, String> {
    let mut texts = BTreeMap::new();
    for folder in ["roles", "prompts", "documents", "skills"] {
        for (name, text) in texts_in(folder) {
            texts.insert(format!("{folder}/{name}"), text);
        }
    }
    texts
}

/// Return the commands of agents with the line that shows their options.
fn commands_of_agents() -> BTreeMap<String, String> {
    let mut cwk = isolated(env!("CARGO_BIN_EXE_cwk"), &env::temp_dir());
    let output = cwk.arg("ipc").output().unwrap();
    let listed = String::from_utf8(output.stdout).unwrap();
    let mut commands = BTreeMap::new();
    for line in listed.lines().filter_map(|line| line.strip_prefix("cwk ipc ")) {
        let words: Vec<&str> = line
            .split(' ')
            .take(2)
            .take_while(|word| !word.starts_with(['[', '-']))
            .collect();
        commands.insert(words.join(" "), line.to_string());
    }
    assert!(commands.contains_key("task hand-off"), "{listed}");
    commands
}

#[test]
fn a_command_that_a_text_names_exists_and_takes_its_options() {
    let commands = commands_of_agents();
    let of_agent = regex(r"cwk ipc ([a-z-]+(?: [a-z-]+)?)([^`\n]*)");
    let of_person = regex(r"`cwk ([a-z][a-z -]*?)(?:`| <| -)");
    let option = regex(r"(?:^|\s)(--[a-z]+)");
    for (name, text) in all_texts() {
        let text = text.replace("\\\n", " ");
        for quote in of_agent.captures_iter(&text) {
            let first = quote[1].split(' ').next().unwrap();
            let usage = commands.get(&quote[1]).or_else(|| commands.get(first));
            let usage = usage.unwrap_or_else(|| panic!("{name}: {}", &quote[0]));
            for typed in option.captures_iter(&quote[2]) {
                assert!(usage.contains(&typed[1]), "{name}: {}", &quote[0]);
            }
        }
        for quote in of_person.captures_iter(&text) {
            let is_known =
                quote[1].starts_with("ipc") || COMMANDS_OF_PERSON.contains(&&quote[1]);
            assert!(is_known, "{name}: {}", &quote[0]);
        }
    }
}

#[test]
fn a_command_stands_only_in_a_skill() {
    let command = regex(r"\bcwk +[a-z<]");
    assert!(command.is_match("type cwk board"));
    for (name, text) in all_texts() {
        if !name.starts_with("skills/") {
            assert!(!command.is_match(&text), "{name}: {:?}", command.find(&text));
        }
    }
}

#[test]
fn every_command_of_an_agent_is_in_a_skill() {
    let taught: String = texts_in("skills").into_values().collect();
    for command in commands_of_agents().into_keys() {
        let named = regex(&format!(r"cwk ipc {command}(?:[^a-z-]|$)"));
        assert!(named.is_match(&taught), "{command}");
    }
}

#[test]
fn a_role_names_only_what_there_is_and_has_an_order_of_work() {
    let project = Project::new("assets-roles");
    for (name, text) in texts_in("roles") {
        let output = project.run(&["role", "check", "--id", &name]);
        assert!(output.status.success(), "{output:?}");
        let header = text.split("---").nth(1).unwrap();
        let fields: serde_json::Value = serde_json::from_str(header).unwrap();
        assert!(fields["flow"].is_string(), "{name}");
        assert!(!fields["description"].as_str().unwrap().is_empty(), "{name}");
        assert!(!text.splitn(3, "---").nth(2).unwrap().trim().is_empty(), "{name}");
    }
}

#[test]
fn a_prompt_of_a_role_says_once_whether_it_plans() {
    let project = Project::new("assets-prompts");
    for name in texts_in("roles").into_keys() {
        let output = project.run(&["role", "prompt", "--id", &name, "--raw"]);
        assert!(output.status.success(), "{output:?}");
        let prompt = String::from_utf8(output.stdout).unwrap();
        let count = prompt.matches("decide what work exists").count()
            + prompt.matches("do not create tasks").count();
        assert_eq!(count, 1, "{name}");
    }
}

#[test]
fn a_role_that_is_shown_as_an_example_can_be_used() {
    let project = Project::new("assets-examples");
    fs::create_dir_all(project.door.join(".agent-clockwork/roles")).unwrap();
    let block = regex(r"(?s)```[a-z]*\n(---\n.*?)```");
    let field = regex(r#""name": "([^"]+)""#);
    let guide = assets().join("../docs/guides/write-a-role.md");
    for path in [guide, assets().join("documents/cwk-role-template.md")] {
        let text = fs::read_to_string(&path).unwrap();
        let examples: Vec<_> = block.captures_iter(&text).collect();
        assert!(!examples.is_empty(), "{}", path.display());
        for example in examples {
            let name = &field.captures(&example[1]).unwrap()[1];
            project
                .write(&format!("door/.agent-clockwork/roles/{name}.md"), &example[1]);
            let output = project.run(&["role", "check", "--id", name]);
            assert!(output.status.success(), "{output:?}");
        }
    }
}

#[test]
fn a_skill_says_when_it_is_for_and_what_comes_after_it() {
    for (name, text) in texts_in("skills") {
        let header = text.split("---").nth(1).unwrap();
        let description = header.split("description:").nth(1).unwrap().trim_start();
        assert!(description.starts_with("Use "), "{name}");
        // A strict reader of YAML takes a colon and a space for a new key.
        assert!(!description.lines().next().unwrap().contains(": "), "{name}");
        let is_flow = name.starts_with("cwk-flow-");
        let has_way_on = text.ends_with(WAY_BACK) || text.contains("Your turn ends ");
        assert!(is_flow || has_way_on, "{name}");
    }
}

#[test]
fn a_skill_or_document_that_a_text_names_exists() {
    let named = regex(r"\bcwk-[a-z0-9-]*[a-z0-9]");
    let (skills, documents) = (texts_in("skills"), texts_in("documents"));
    assert!(skills.keys().chain(documents.keys()).all(|name| named.is_match(name)));
    for (text_name, text) in all_texts() {
        for name in named.find_iter(&text).map(|name| name.as_str()) {
            let exists = skills.contains_key(name) || documents.contains_key(name);
            assert!(exists, "{text_name}: {name}");
        }
    }
}

#[test]
fn every_role_has_the_skills_that_the_common_prompt_names() {
    let named = regex(r"cwk-[a-z-]+");
    let common = &texts_in("prompts")["everybody"];
    for (name, text) in texts_in("roles") {
        for skill in named.find_iter(common).map(|skill| skill.as_str()) {
            // Not every role changes files, and the planner answers for itself.
            if name != "architect" && skill != "cwk-task-checkpoint" {
                assert!(text.contains(&format!("\"{skill}\"")), "{name}: {skill}");
            }
        }
    }
}

#[test]
fn a_document_has_a_title_and_is_not_pasted_into_every_prompt() {
    let common = &texts_in("prompts")["everybody"];
    for (name, text) in texts_in("documents") {
        let title = text.lines().find_map(|line| line.strip_prefix("# ")).unwrap();
        assert!(!common.contains(title), "{name}");
    }
}

#[test]
fn a_prompt_of_a_task_does_not_name_its_stage() {
    // The prompt is written before the task moves, so the stage would be wrong.
    assert!(!texts_in("prompts")["task"].contains("${STAGE}"));
}

fn task() -> TaskId {
    TaskId::new("peb-1").unwrap()
}

/// Return a refusal with each remedy that there is.
fn refusals() -> Vec<Failure> {
    let task = task();
    let bench = ResourceId::new("bench").unwrap();
    let remedies = [
        Remedy::ListTasks,
        Remedy::ShowTask(task.clone()),
        Remedy::LiftTask(task.clone()),
        Remedy::OpenRoom,
        Remedy::ChooseRoomRole,
        Remedy::ReadAgain(task.clone()),
        Remedy::NameBranch(task.clone()),
        Remedy::WaitForLift(task.clone()),
        Remedy::ListProposals,
        Remedy::DecideProposals,
        Remedy::DeclareResource(bench.clone()),
        Remedy::ListResources,
        Remedy::ReleaseResource(bench),
        Remedy::ListNotes,
        Remedy::AskToMerge(task),
        Remedy::ShowMotor,
        Remedy::RecordBaseBranch,
        Remedy::SetUpBoard,
    ];
    let refused = |remedy| Failure::new("It is so.").with(remedy);
    remedies.into_iter().map(refused).collect()
}

/// Return the commands that a refusal gives the person, without `cwk`.
fn commands_in(text: &str) -> Vec<String> {
    let command = regex(r"`cwk ([^`]*)`");
    command.captures_iter(text).map(|line| line[1].to_string()).collect()
}

#[test]
fn a_refusal_gives_the_person_a_command_that_exists() {
    let option = regex(r"--[a-z-]+");
    for failure in refusals() {
        let lines = commands_in(&refusal::for_person(&failure));
        assert!(!lines.is_empty(), "{:?}", failure.remedy);
        for line in lines {
            let command = line.split(" --").next().unwrap();
            let mut cwk = isolated(env!("CARGO_BIN_EXE_cwk"), &env::temp_dir());
            cwk.args(command.split(' ')).arg("--help").env("COLUMNS", "200");
            let output = cwk.output().unwrap();
            assert!(output.status.success(), "{line}");
            let help = String::from_utf8(output.stdout).unwrap();
            for typed in option.find_iter(&line) {
                assert!(help.contains(typed.as_str()), "{line}: {help}");
            }
        }
    }
}

#[test]
fn a_refusal_names_options_that_the_command_has() {
    let option = regex(r"--[a-z]+");
    let skill = regex(r"`(cwk-[a-z-]+)`");
    let skills = texts_in("skills");
    for (remedy, command) in [
        (Remedy::NameNewBranch, "task new"),
        (Remedy::NameRole, "knowledge write"),
        (Remedy::NameProvenance, "task hand-off"),
        (Remedy::GiveReason, "task accept"),
        (Remedy::GiveReason, "task hand-off"),
    ] {
        let mut cwk = isolated(env!("CARGO_BIN_EXE_cwk"), &env::temp_dir());
        let output = cwk.args(command.split(' ')).arg("--help").output().unwrap();
        let help = String::from_utf8(output.stdout).unwrap();
        let failure = Failure::new("It is so.").with(remedy);
        let (person, agent) =
            (refusal::for_person(&failure), refusal::for_agent(&failure));
        assert!(option.is_match(&person), "{person}");
        for typed in option.find_iter(&person) {
            assert!(help.contains(typed.as_str()), "{person}: {help}");
        }
        for name in skill.captures_iter(&agent) {
            let taught = &skills[&name[1]];
            for typed in option.find_iter(&person) {
                assert!(taught.contains(typed.as_str()), "{}: {person}", &name[1]);
            }
        }
    }
}

#[test]
fn a_refusal_gives_an_agent_a_skill_that_has_the_command() {
    let skill = regex(r"`(cwk-[a-z-]+)`");
    let skills = texts_in("skills");
    for failure in refusals() {
        let text = refusal::for_agent(&failure);
        assert!(!text.contains("cwk "), "{text}");
        for name in skill.captures_iter(&text) {
            let taught =
                skills.get(&name[1]).unwrap_or_else(|| panic!("no skill: {text}"));
            // An agent asks for a merge or waits, and the person agrees or lifts the
            // task with another command.
            let of_both = [Remedy::AskToMerge, Remedy::WaitForLift];
            if of_both.iter().any(|act| failure.remedy == Some(act(task()))) {
                continue;
            }
            for line in commands_in(&refusal::for_person(&failure)) {
                let command = line.split(" --").next().unwrap();
                assert!(taught.contains(command), "{}: {command}", &name[1]);
            }
        }
    }
}

#[test]
fn the_plugin_for_opencode_asks_only_what_the_engine_answers() {
    let project = Project::new("plugin");
    let plugin =
        fs::read_to_string(assets().join("plugins/opencode/index.js")).unwrap();
    let mut moments = BTreeSet::new();
    for captures in regex(r#"\bask\("([a-z-]+)""#).captures_iter(&plugin) {
        let line = ["hook", &captures[1], "--agent", "opencode"];
        let cwk = project
            .command(env!("CARGO_BIN_EXE_cwk"))
            .args(line)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(cwk.status.success(), "{line:?}: {cwk:?}");
        moments.insert(captures[1].to_string());
    }
    let expected = ["before-command", "started"].map(str::to_string);
    assert_eq!(moments, BTreeSet::from(expected));
}
