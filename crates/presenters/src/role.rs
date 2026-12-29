//! The roles: a table of them, and what the prompt of a role says about it. The
//! template of that prompt is a file, and here are the values for it.

use std::path::Path;

use cwk_domain::document::DocumentMap;
use cwk_domain::names::TopicName;
use cwk_domain::role::{Role, RoleCheck, RoleSource};
use cwk_domain::role_offer::RoleInstallation;

use crate::block::Block;
use crate::knowledge;
use crate::text::Text;
use crate::theme::{self, ACTIVE, QUIET, WAITS, section, table};

/// Frame all roles with what each does and where it comes from. Beneath them is said
/// what is wrong with their files.
pub fn as_table<'a>(
    roles: impl Iterator<Item = &'a (Role, RoleSource)>,
    checks: &[RoleCheck],
) -> Block {
    let mut rows = Vec::new();
    for (role, source) in roles {
        let description = if role.description.is_empty() {
            Text::styled("no description", WAITS)
        } else {
            Text::plain(&role.description)
        };
        let origin = match source {
            RoleSource::Engine => Text::styled("engine", QUIET),
            RoleSource::Board => Text::styled("this board", ACTIVE),
        };
        rows.push(vec![Text::plain(role.name.to_string()), description, origin]);
    }
    let table = table(&["role", "what it does", "from"], &[], rows);
    let mut parts =
        vec![section("Roles", Block::Table(table), "cwk role prompt --id ...")];
    for check in checks {
        if let Err(failure) = check.check_usable() {
            parts.push(Block::Text(theme::refused(&failure.to_string())));
        }
        let warnings = check.warnings.iter();
        parts.extend(warnings.map(|text| Block::Text(theme::warning(text))));
    }
    Block::Group(parts)
}

/// Say which roles were taken onto the board, and what each may do that not every role
/// may.
pub fn as_installed(installation: &RoleInstallation) -> Vec<Text> {
    let mut lines = Vec::new();
    for role in installation.taken.iter().map(|offer| &offer.role) {
        lines.push(theme::success(&if role.description.is_empty() {
            role.name.to_string()
        } else {
            format!("{}: {}", role.name, role.description)
        }));
        let plans = role.plans.then(|| "plan the work".to_string());
        let git = role.git_actions.iter().map(|act| format!("git {}", act.as_text()));
        let rights: Vec<String> = plans.into_iter().chain(git).collect();
        if !rights.is_empty() {
            let rights = format!("{} may: {}", role.name, rights.join(", "));
            lines.push(theme::warning(&rights));
        }
    }
    let same = installation.unchanged.iter();
    lines.extend(same.map(|name| theme::note(&format!("{name} is there already"))));
    let warnings = installation.warnings.iter();
    lines.extend(warnings.map(|text| theme::warning(text)));
    if !installation.taken.is_empty() {
        lines.push(theme::note("read one before it works: cwk role prompt --id ..."));
    }
    lines
}

/// Frame a prompt, and name the file it was made from.
pub fn as_prompt(title: &str, text: &str, source: &Path) -> Block {
    Block::Group(vec![
        section(title, Block::Markdown(text.to_string()), ""),
        Block::Text(theme::note(&format!("Assembled from {}", source.display()))),
    ])
}

/// Return the values that a prompt takes from a role.
pub fn prompt_values(
    role: &Role,
    documents: &DocumentMap,
    topics: &[TopicName],
) -> Vec<(&'static str, String)> {
    let planning_right = if role.plans {
        "You decide what work exists: you may create, accept, send back and abandon \
         tasks."
    } else {
        "You do not create tasks. Report missing work to the role that plans."
    };
    let instructions = match role.instructions.trim() {
        "" => "This role has no instructions of its own.",
        instructions => instructions,
    };
    vec![
        ("ROLE", role.name.to_string()),
        ("PLANNING_RIGHT", planning_right.to_string()),
        ("ROLE_INSTRUCTIONS", instructions.to_string()),
        ("PROCEDURES", procedures(role)),
        ("DOCUMENTS", documents_of(role, documents)),
        ("KNOWLEDGE", knowledge::as_prompt_text(topics)),
    ]
}

/// Return the part about the flow and the skills of a role.
fn procedures(role: &Role) -> String {
    if role.flow.is_none() && role.skills.is_empty() {
        return String::new();
    }
    let mut parts = vec!["## Your workflow and skills".to_string()];
    if let Some(flow) = &role.flow {
        parts.push(format!(
            "**Your workflow is `{flow}`.** Follow it: it gives the order of steps, the \
             decisions, and where your turn ends."
        ));
    }
    if !role.skills.is_empty() {
        let skills: Vec<String> =
            role.skills.iter().map(|skill| format!("`{skill}`")).collect();
        parts.push(format!("**Skills you may use:** {}.", skills.join(", ")));
        parts.push(
            "No others: they belong to other roles. If you need what one does, say so \
             and stop."
                .to_string(),
        );
    }
    parts.push(
        "Open a skill by its name and follow it to its end. Then go back to the step \
         that sent you there. A skill name is not a command, and the engine refuses it \
         as one."
            .to_string(),
    );
    parts.join("\n\n")
}

/// Return the part about the documents of a role. One that does not exist is named too.
fn documents_of(role: &Role, documents: &DocumentMap) -> String {
    if role.documents.is_empty() {
        return String::new();
    }
    let mut lines = vec![
        "## Reference documents\n".to_string(),
        "Open one when you need an exact rule. The rules are not repeated in this \
         prompt.\n"
            .to_string(),
    ];
    for name in &role.documents {
        lines.push(match documents.get(name) {
            Some(document) => {
                format!("- **{}**\n  `{}`", document.title, document.location)
            }
            None => format!(
                "- {name} — this document does not exist. Its name in the role file may \
                 be misspelt."
            ),
        });
    }
    lines.join("\n")
}
