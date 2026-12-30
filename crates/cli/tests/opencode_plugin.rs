//! What the plugin for OpenCode does with the answers of the engine. `node` runs it here,
//! with a stand-in for OpenCode and the real `cwk`.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::path::Path;
use std::{env, fs};

use project::Project;
use serde_json::{Value, json};

const TASK: &str = "door/.agent-clockwork/tasks/peb-1.md";

/// Play an act with the plugin for an agent on `peb-1`, and return what came of it.
fn play(project: &Project, act: &str, words: &Value, option: &str) -> Value {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let plugin = tests.join("../../../assets/plugins/opencode/index.js");
    // A module of its own there: the assets have no `package.json`.
    let copy = project.top.join("plugin.mjs");
    fs::copy(plugin, &copy).unwrap();
    let driver = project.top.join("driver.mjs");
    fs::copy(tests.join("opencode_plugin.js"), &driver).unwrap();
    let programs = Path::new(env!("CARGO_BIN_EXE_cwk")).parent().unwrap();
    let path = format!("{}:{}", programs.display(), env::var("PATH").unwrap());
    let output = project
        .command("node")
        .arg(driver)
        .arg(copy)
        .args([act, &words.to_string(), option])
        .env("PATH", path)
        .env("CWK_BOARD", project.door.join(".agent-clockwork"))
        .env("CWK_TASK_ID", "peb-1")
        .env("CWK_ROLE", "integrator")
        .output();
    assert!(output.is_ok(), "these tests need `node`: {output:?}");
    let output = output.unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn a_command_runs_only_if_the_engine_was_asked_and_allows_it() {
    let project = Project::new("plugin-command");
    let calls = json!([
        {"tool": "shell", "input": {"command": "git push"}},
        {"tool": "shell", "input": {"command": "make"}},
        {"tool": "read", "input": {"command": "git push"}},
        {"tool": "shell", "input": {}},
    ]);
    let words = json!({"calls": calls, "session": {"location": {"directory": "/"}}});
    let played = play(&project, "execute.before", &words, "--stdio");
    let answer = |place: usize| played["answers"][place].as_str().unwrap();
    assert!(answer(0).contains("may not run `git push`"), "{played}");
    assert_eq!((answer(1), answer(2)), ("", ""));
    assert!(answer(3).contains("it was not run"), "{played}");

    fs::remove_dir_all(project.door.join(".agent-clockwork")).unwrap();
    let played = play(&project, "execute.before", &words, "--stdio");
    assert!(played["answers"][1].as_str().unwrap().contains("it was not run"));
}

#[test]
fn a_command_is_judged_in_the_folder_where_it_will_run() {
    let project = Project::new("plugin-folder");
    project.change(TASK, "\"reviewer\"", "\"integrator\"");
    project.git(&["switch", "-q", "-c", "feat/one"]);
    project.git(&["commit", "-q", "--allow-empty", "-m", "two"]);
    project.git(&["switch", "-q", "main"]);
    let other = project.top.join("other");
    project.git(&["worktree", "add", "-q", "-b", "feat/b", other.to_str().unwrap()]);
    let merge = |directory: &Path, workdir: Option<&str>| {
        let input = json!({"command": "git merge feat/one", "workdir": workdir});
        let calls = json!([{"tool": "shell", "input": input}]);
        let session = json!({"location": {"directory": directory}});
        let words = json!({"calls": calls, "session": session});
        play(&project, "execute.before", &words, "--stdio")["answers"][0].to_string()
    };
    let because = "before the person agrees";
    for refusal in [merge(&project.door, None), merge(&other, Some("../door"))] {
        assert!(refusal.contains(because), "{refusal}");
    }
    assert_eq!(merge(&other, None), "\"\"");
}

#[test]
fn a_new_conversation_is_reported_until_the_engine_has_heard_it() {
    let project = Project::new("plugin-started");
    project.is_started("peb-1");
    let before = project.read(TASK);
    let calls = json!([{}, {}]);
    let words = json!({"calls": calls});
    let played = play(&project, "experimental.step", &words, "--stdio");
    assert!(played["answers"][0].as_str().unwrap().contains("peb-1"), "{played}");
    assert_eq!(played["answers"][1], "");
    assert!(project.read(TASK).contains("\"ses_one\""));

    project.write(TASK, "damaged");
    let played = play(&project, "experimental.step", &words, "--stdio");
    for answer in played["answers"].as_array().unwrap() {
        assert!(answer.as_str().unwrap().contains("was not told"), "{played}");
    }
    project.write(TASK, &before);
}

#[test]
fn the_model_of_the_settings_is_set_once_it_can_be() {
    let project = Project::new("plugin-model");
    let model = |wanted: Value, session: Value| {
        let options = json!({"fails": wanted["fails"], "model": wanted});
        let words =
            json!({"calls": [{}, {}, {}], "options": options, "session": session});
        play(&project, "prompt", &words, "--stdio")["switched"].clone()
    };
    let wanted = json!({"providerID": "router", "id": "small"});
    assert_eq!(model(wanted.clone(), json!({})), json!([wanted]));
    assert_eq!(model(wanted.clone(), json!({"parentID": "ses_two"})), json!([]));
    assert_eq!(model(wanted.clone(), json!({"model": wanted})), json!([]));
    let low = json!({"providerID": "router", "id": "small", "variant": "low"});
    assert_eq!(model(low.clone(), json!({"model": wanted})), json!([low]));
    let mut failing = wanted.clone();
    failing["fails"] = json!(true);
    let failed = model(failing, json!({}));
    assert_eq!(failed.as_array().unwrap().len(), 2, "{failed}");
}

#[test]
fn a_server_that_windows_share_has_no_rules_of_an_agent() {
    let project = Project::new("plugin-shared");
    let hooks = |option| play(&project, "prompt", &json!({}), option)["hooks"].clone();
    assert_eq!(hooks("--service"), json!([]));
    assert_eq!(hooks("--stdio").as_array().unwrap().len(), 4);
}

#[test]
fn an_earlier_conversation_gets_its_prompt_once_when_its_model_is_loaded() {
    let project = Project::new("plugin-resumed");
    let options = json!({
        "model": {"providerID": "router", "id": "small"},
        "resumed": {"sessionID": "ses_one", "text": "Go on."},
    });
    let played = play(&project, "prompt", &json!({"options": options}), "--stdio");
    let expected = json!([{"sessionID": "ses_one", "text": "Go on.", "asked": 2}]);
    assert_eq!(played["sent"], expected);
}
