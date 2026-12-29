//! Which skills there are for the agents of a project, and the folder where the agent
//! programs find those of the engine. It is one for the whole machine: a project holds no
//! copies of them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use cwk_domain::conversation::Provider;
use cwk_domain::digest::digest_of;

use cwk_domain::failure::Result;
use cwk_domain::names::SkillName;
use cwk_domain::role::ENGINE_PREFIX;
use serde_json::json;

use crate::store::{entries_of, write_changed};
use crate::{assets, environment, providers, version};

/// Return the skills of the engine, and those that agents find in the project and in the
/// home of the person. Copies of the engine's own do not count: they may be old.
pub fn available(project: &Path) -> Result<BTreeSet<SkillName>> {
    let mut skills = BTreeSet::new();
    for name in assets::skill_names() {
        skills.insert(SkillName::new(&name)?);
    }
    let mut folders = Provider::ALL.map(providers::skills_folder).map(PathBuf::from);
    folders = folders.map(|folder| project.join(folder));
    let home = environment::home().ok();
    let of_person = Provider::ALL.map(providers::skills_folder_of_person);
    let of_person = home.iter().flat_map(|home| of_person.map(|name| home.join(name)));
    for folder in folders.into_iter().chain(of_person) {
        for path in entries_of(&folder)? {
            // Not without a suffix: the name of a folder may have a dot in it.
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path.join("SKILL.md").is_file() && !name.starts_with(ENGINE_PREFIX) {
                // A role cannot name one whose folder has no plain name.
                skills.extend(SkillName::new(&name));
            }
        }
    }
    Ok(skills)
}

/// Write the files of the engine to its own folder, so that the agent programs find the
/// skills in it, and return the folder. Each program is told of it when it is started.
pub fn publish() -> Result<PathBuf> {
    assets::unpack()?;
    let folder = assets::folder()?;
    // `claude` takes the folder as a plugin.
    let plugin = json!({ "name": "cwk", "version": version::NUMBER });
    write_changed(&folder.join(".claude-plugin/plugin.json"), &plugin.to_string())?;
    for name in assets::skill_names() {
        for (file, text) in assets::files_of_skill(&name) {
            let path = folder.join(providers::skills_folder(Provider::Agy));
            write_changed(&path.join(&name).join(file), text)?;
        }
    }
    Ok(folder)
}

/// Return a short digest of each of these skills that is one of the engine.
pub fn digests(skills: &BTreeSet<SkillName>) -> Vec<(String, String)> {
    let mut digests = Vec::new();
    for skill in skills.iter().map(ToString::to_string) {
        let files = assets::files_of_skill(&skill);
        if !files.is_empty() {
            let texts = files.iter().map(|(name, text)| format!("{name}\0{text}\0"));
            let digest = digest_of(&texts.collect::<String>());
            digests.push((skill, digest.chars().take(12).collect()));
        }
    }
    digests
}
