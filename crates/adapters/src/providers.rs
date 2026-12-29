//! What differs between the programs that agents run in: how each is started, and what
//! it can do. How they call the engine back is in `hook_format.rs`.

use std::fs;
use std::path::Path;

use cwk_domain::conversation::{Provider, Session};
use cwk_domain::setup::Setup;
use serde_json::{Value, json};

use crate::environment;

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

/// Return whether the program names its conversations itself, so that the engine learns
/// the name only from its hook.
pub fn names_own_sessions(provider: Provider) -> bool {
    match provider {
        Provider::Claude => false,
        Provider::Agy | Provider::Opencode => true,
    }
}

/// Return the words that the program is started with. No one is there to allow each of
/// its steps, so it is told not to ask. `trusted` is a folder that it need not ask
/// about either. `assets` is the folder with the files of the engine, where its skills
/// are.
pub fn start_words(
    setup: &Setup,
    assets: &Path,
    prompt: &str,
    session: Option<&Session>,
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
            add("-s", named(resumed));
            add("-m", model);
            add("--prompt", Some(prompt.to_string()));
        }
    }
    words
}

/// Return the variable that gives the program the skills of the engine, for one that has
/// no option for it.
pub fn skills_variable(
    provider: Provider,
    assets: &Path,
) -> Option<(&'static str, String)> {
    match provider {
        Provider::Claude | Provider::Agy => None,
        // It is read besides the settings of the person. A list of skills in
        // `OPENCODE_CONFIG_CONTENT` would take the place of theirs.
        Provider::Opencode => {
            Some(("OPENCODE_CONFIG_DIR", assets.display().to_string()))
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

/// Return whether the program asks the engine before each shell command, so that the
/// agent learns there that its task was stopped.
pub fn asks_before_commands(provider: Provider) -> bool {
    match provider {
        Provider::Claude | Provider::Agy => true,
        Provider::Opencode => false,
    }
}

/// Return what a setup asks for that the program cannot do, or `None`.
pub fn unsupported(setup: &Setup) -> Option<String> {
    match (setup.provider, setup.effort) {
        (Provider::Opencode, Some(effort)) => Some(format!(
            "{} has no effort setting, and the settings ask for {}",
            binary(setup.provider),
            effort.as_text()
        )),
        _ => None,
    }
}
