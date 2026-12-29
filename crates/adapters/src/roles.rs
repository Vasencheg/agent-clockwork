//! Read the roles: those that come with the engine and those of a board.
//!
//! A role is a file with fields above and its instructions beneath. A role of the board
//! takes the place of one of the engine with the same name.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::git_action::GitAction;
use cwk_domain::names::{DocumentName, PromptName, RoleName, SkillName};
use cwk_domain::role::{Role, RoleMap, RoleSource};
use cwk_domain::role_offer::RoleOffer;
use serde_json::Value;

use crate::assets;
use crate::fenced::{self, Fields};
use crate::store::{file_failure, files_in, read_text, write_in_folder, write_text};

/// The roles of a board, each with where it comes from.
pub type SourcedRoles = BTreeMap<RoleName, (Role, RoleSource)>;

/// Return the roles of a board.
pub fn read(root: &Path) -> Result<RoleMap> {
    let roles = read_with_sources(root)?.into_iter();
    Ok(roles.map(|(name, (role, _))| (name, role)).collect())
}

/// Return the roles of a board, and where each comes from.
pub fn read_with_sources(root: &Path) -> Result<SourcedRoles> {
    let mut roles = SourcedRoles::new();
    for (name, text) in assets::roles() {
        let role = read_named(&name, text)?;
        roles.insert(role.name.clone(), (role, RoleSource::Engine));
    }
    for role in read_folder(&root.join("roles"))? {
        roles.insert(role.name.clone(), (role, RoleSource::Board));
    }
    Ok(roles)
}

fn read_folder(folder: &Path) -> Result<Vec<Role>> {
    let files = files_in(folder)?.into_iter();
    let role = |path: PathBuf| read_named(&path_name(&path), &read_text(&path)?);
    files.map(role).collect()
}

/// Write the files of these roles to a board, all or none. Each takes the place of the
/// file that describes the role there, whatever its name is.
pub fn save(root: &Path, offers: &[RoleOffer]) -> Result<()> {
    let folder = root.join("roles");
    let mut files = BTreeMap::new();
    for path in files_in(&folder)? {
        files.insert(read_named(&path_name(&path), &read_text(&path)?)?.name, path);
    }
    let mut changes = Vec::new();
    for RoleOffer { role, text, .. } in offers {
        let new_file = folder.join(format!("{}.md", role.name));
        let path = files.get(&role.name).unwrap_or(&new_file).clone();
        let described =
            files.iter().find(|(name, file)| **file == path && **name != role.name);
        if let Some((name, _)) = described {
            return fail(format!(
                "the role {} was not written: {} describes the role {name}.",
                role.name,
                path.display()
            ));
        }
        let previous = path.exists().then(|| read_text(&path)).transpose()?;
        changes.push((path, text, previous));
    }
    for (position, (path, text, _)) in changes.iter().enumerate() {
        if let Err(failure) = write_in_folder(path, text) {
            for (path, _, previous) in &changes[..position] {
                match previous {
                    Some(previous) => write_text(path, previous)?,
                    None => fs::remove_file(path)
                        .map_err(|error| file_failure(path, &error))?,
                }
            }
            return Err(failure);
        }
    }
    Ok(())
}

fn path_name(path: &Path) -> String {
    path.with_extension("").display().to_string()
}

/// Read a role, and say in a refusal which file is wrong.
pub(crate) fn read_named(name: &str, text: &str) -> Result<Role> {
    read_role(text).map_err(|failure| Failure::new(format!("{name}: {failure}")))
}

fn read_role(text: &str) -> Result<Role> {
    let (header, instructions) = fenced::read(text)?;
    let name = RoleName::new(header.text("name")?)?;
    if header.get("reads").is_some() {
        return fail(format!("{name} uses `reads`, which is called `documents` now"));
    }
    let mut unknown = names(&header, "git")?;
    let git_actions =
        unknown.iter().filter_map(|word| GitAction::from_text(word)).collect();
    unknown.retain(|action| GitAction::from_text(action).is_none());
    if !unknown.is_empty() {
        return fail(format!(
            "`git` of {name} lists {}. It can list: {}",
            unknown.join(", "),
            GitAction::ALL.map(GitAction::as_text).join(", ")
        ));
    }
    let description = header.optional_text("description")?.unwrap_or_default().trim();
    if description.lines().count() > 1 {
        return fail(format!("the description of {name} has to be one line"));
    }
    let skills = names(&header, "skills")?;
    let documents = names(&header, "documents")?;
    Ok(Role {
        name,
        flow: header.optional_text("flow")?.map(SkillName::new).transpose()?,
        skills: skills
            .iter()
            .map(|name| SkillName::new(name))
            .collect::<Result<_>>()?,
        documents: documents
            .iter()
            .map(|name| DocumentName::new(name))
            .collect::<Result<_>>()?,
        git_actions,
        plans: header.flag("plans")?,
        instructions,
        prompt: header.optional_text("prompt")?.map(PromptName::new).transpose()?,
        description: description.to_string(),
    })
}

/// Return the names in the list under `key`.
fn names(header: &Fields, key: &str) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for value in header.list(key)? {
        match value {
            Value::String(name) => names.push(name.clone()),
            _ => return fail(format!("`{key}` lists {value}, which is not a name")),
        }
    }
    Ok(names)
}
