//! What differs between the programs that agents run in: how each is started, and what
//! it can do. How they call the engine back is in `hook_format.rs`.

use std::fs;
use std::path::Path;

use cwk_domain::conversation::{Provider, Session};
use cwk_domain::failure::Result;
use cwk_domain::setup::Setup;
use serde_json::{Value, json};

use crate::{environment, random};

/// Return the name of the program as the system lists it.
pub fn binary(provider: Provider) -> &'static str {
    provider.as_text()
}

/// Return the folder in a project where the program looks for the skills of its people.
pub fn skills_folder(provider: Provider) -> &'static str {
    match provider {
        Provider::Claude => ".claude/skills",
        Provider::Agy => ".agents/skills",
        Provider::Opencode => ".opencode/skills",
    }
}

/// Return the folder in the home of the person where the program looks for skills too.
pub fn skills_folder_of_person(provider: Provider) -> &'static str {
    match provider {
        Provider::Claude => ".claude/skills",
        Provider::Agy => ".gemini/config/skills",
        Provider::Opencode => ".config/opencode/skills",
    }
}

/// Return a name for a new conversation, or `None` if the program names it itself. Then
/// the engine learns the name only from its hook.
pub fn new_session_name(provider: Provider) -> Result<Option<String>> {
    match provider {
        Provider::Claude => random::uuid().map(Some),
        // OpenCode takes a name too, but its own service refuses its free models in a
        // conversation that OpenCode has not named.
        Provider::Agy | Provider::Opencode => Ok(None),
    }
}

/// Return the words that the program is started with. No one is there to allow each of
/// its steps, so it is told not to ask. `trusted` is a folder that it need not ask
/// about either. `assets` is the folder with the files of the engine, where its skills
/// are. Only in the room a person sits in front of it, whom it may ask there.
pub fn start_words(
    setup: &Setup,
    assets: &Path,
    prompt: &str,
    session: Option<&Session>,
    is_in_room: bool,
    has_terminal: bool,
    trusted: Option<&Path>,
) -> Vec<String> {
    let resumed = session.filter(|session| session.is_resumed);
    let model = setup.model.as_ref().map(ToString::to_string);
    let effort = setup.effort.map(|effort| effort.as_text().to_string());
    let does_not_ask = match setup.provider {
        Provider::Claude | Provider::Agy => "--dangerously-skip-permissions",
        Provider::Opencode => "--auto",
    };
    let mut words = vec![does_not_ask.to_string()];
    let mut add = |option: &str, value: Option<String>| {
        if let Some(value) = value {
            words.extend([option.to_string(), value]);
        }
    };
    let named = |session: Option<&Session>| session.map(|session| session.name.clone());
    match setup.provider {
        Provider::Claude => {
            // More than one tool may follow, so the prompt must not.
            let questions = (!is_in_room).then(|| "AskUserQuestion".to_string());
            add("--disallowed-tools", questions);
            // It would ask the person about a folder of `--add-dir`, and wait.
            add("--plugin-dir", Some(assets.display().to_string()));
            add("--resume", named(resumed));
            add("--session-id", named(session.filter(|session| !session.is_resumed)));
            add("--model", model);
            add("--effort", effort);
            words.push(prompt.to_string());
        }
        Provider::Agy => {
            add("--add-dir", Some(assets.display().to_string()));
            add("--conversation", named(resumed));
            add("--model", model);
            add("--effort", effort);
            let settings = |folder: &Path| {
                json!({ TRUSTED_FOLDERS: [folder.display().to_string()] }).to_string()
            };
            add("--settings", trusted.map(settings));
            // It refuses to talk where there is no terminal.
            let option = if has_terminal { "-i" } else { "-p" };
            add(option, Some(prompt.to_string()));
        }
        Provider::Opencode => {
            add("--session", named(resumed));
            // The plugin sends it where the conversation is an earlier one. The window
            // tries that once, and gives up if the models are not loaded by then.
            add("--prompt", resumed.is_none().then(|| prompt.to_string()));
            // The server that it shares with other windows has their environment, and
            // not the one of this agent.
            words.push("--standalone".to_string());
        }
    }
    words
}

/// Return the variable with the settings of the engine for a program that has no options
/// for them: its skills, its plugin with the hooks, the model, and the prompt for a
/// conversation that goes on.
pub fn settings_variable(
    setup: &Setup,
    assets: &Path,
    prompt: &str,
    session: Option<&Session>,
    is_in_room: bool,
) -> Option<(&'static str, String)> {
    match setup.provider {
        Provider::Claude | Provider::Agy => None,
        // These are added to the settings of the person. A folder in
        // `OPENCODE_CONFIG_DIR` would take the place of theirs.
        Provider::Opencode => {
            let mut settings = json!({
                "skills": [assets.join("skills")],
                "plugins": [{ "package": assets.join("plugins/opencode") }],
                // They run shell commands later, and no plugin is asked then.
                "automations": false,
            });
            if !is_in_room {
                // The person does not see a question in its window, and a yes given there is
                // not recorded as the answer about a merge. The agent asks on the task.
                settings["permissions"] = json!([
                    { "action": "question", "resource": "*", "effect": "deny" }
                ]);
            }
            let mut options = json!({});
            if let Some(model) = &setup.model {
                let model = model.to_string();
                let (provider, id) = model.split_once('/').unwrap_or_default();
                options["model"] = json!({ "providerID": provider, "id": id });
                settings["model"] = json!(model);
            }
            if let Some(effort) = setup.effort {
                options["effort"] = json!(effort.as_text());
            }
            if let Some(session) = session.filter(|session| session.is_resumed) {
                options["resumed"] =
                    json!({ "sessionID": session.name, "text": prompt });
            }
            settings["plugins"][0]["options"] = options;
            Some(("OPENCODE_CONFIG_CONTENT", settings.to_string()))
        }
    }
}

/// The setting of `agy` with the folders that it works in without asking.
const TRUSTED_FOLDERS: &str = "trustedWorkspaces";

/// Return whether the person told the program to trust that folder, and it would ask
/// about another one. A folder above does not count.
pub fn trusts(provider: Provider, folder: &Path) -> bool {
    if provider != Provider::Agy {
        return false;
    }
    let Ok(home) = environment::home() else {
        return false;
    };
    let path = home.join(".gemini/antigravity-cli/settings.json");
    let settings = fs::read_to_string(path).unwrap_or_default();
    let settings: Value = serde_json::from_str(&settings).unwrap_or_default();
    let folders = settings[TRUSTED_FOLDERS].as_array().into_iter().flatten();
    folders.filter_map(Value::as_str).any(|trusted| Path::new(trusted) == folder)
}

/// Return what a setup asks for that the program cannot do, or `None`.
pub fn unsupported(setup: &Setup) -> Option<&'static str> {
    let model =
        setup.model.as_ref().filter(|_| setup.provider == Provider::Opencode)?;
    let because = "a model of opencode is written as `provider/model`";
    (!is_model_of_opencode(&model.to_string())).then_some(because)
}

/// Return whether a name is `provider/model`. What follows a `#` there is the effort,
/// and that has a setting of its own.
fn is_model_of_opencode(name: &str) -> bool {
    let parts = name.split_once('/');
    parts.is_some_and(|(provider, id)| !provider.is_empty() && !id.is_empty())
        && !name.contains('#')
}
