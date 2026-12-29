//! The resources a task can take, and who holds them. The scarcest come first, because
//! that is where work waits.

use std::collections::BTreeSet;

use cwk_domain::board::Board;
use cwk_domain::names::ResourceId;
use cwk_domain::resource::{ExternalUsage, Resource, ResourceMap, as_list};

use crate::block::Block;
use crate::text::Text;
use crate::theme::{self, GOOD, QUIET, STRONG, WAITS, section};

/// Said to an agent above the resources that it holds.
const USED_HEADING: &str = "You use these. Open `cwk-resource-use` before you start:";

/// Said to an agent above the resources that it does not hold.
const FORBIDDEN_HEADING: &str =
    "You must not touch these. If the work needs one, open `cwk-resource-use`:";

/// Frame the declared resources. `overridden` are declared on this board too, where
/// that has no effect.
pub fn as_section(
    declared: &ResourceMap,
    board: &Board,
    external_usage: &ExternalUsage,
    overridden: &BTreeSet<ResourceId>,
) -> Block {
    if declared.is_empty() {
        let nothing = theme::quiet("none are declared");
        return section("Resources", Block::Text(nothing), "");
    }
    let mut ordered: Vec<&Resource> = declared.values().collect();
    ordered.sort_by_key(|resource| board.free_capacity(resource, external_usage));
    let mut lines = Vec::new();
    for resource in ordered {
        lines.extend(entry_of(resource, board, external_usage));
        if overridden.contains(&resource.id) {
            lines.push(theme::note(&format!(
                "  declared on this board too, which has no effect: cwk resource \
                 undeclare --id {}",
                resource.id
            )));
        }
    }
    let lines = lines.into_iter().map(Block::Text);
    section("Resources", Block::Group(lines.collect()), "")
}

/// Return the lines about one resource. A long text has a line of its own, to be
/// copied.
fn entry_of(
    resource: &Resource,
    board: &Board,
    external_usage: &ExternalUsage,
) -> Vec<Text> {
    let free = board.free_capacity(resource, external_usage);
    let shared = if resource.is_of_machine { "  shared by all projects" } else { "" };
    let mut lines = vec![
        Text::styled(resource.id.to_string(), STRONG)
            .and(Text::plain("  "))
            .and(Text::styled(
                format!("{free} free"),
                if free > 0 { GOOD } else { WAITS },
            ))
            .and(Text::plain(format!(" of capacity {}", resource.capacity)))
            .and(Text::styled(shared, QUIET)),
    ];
    let holders = board.holders(&resource.id, external_usage);
    if !holders.is_empty() {
        lines.push(Text::plain(format!("  held by {}", as_list(&holders))));
    }
    if !resource.description.is_empty() {
        lines.push(theme::quiet(&format!("  {}", resource.description)));
    }
    lines
}

/// Return what an agent may use, what it must not touch, and the skill for both.
pub fn as_prompt_text(used: &[ResourceId], declared: &ResourceMap) -> String {
    let mut parts = Vec::new();
    if !used.is_empty() {
        let used: BTreeSet<&ResourceId> = used.iter().collect();
        // A task may still name one that is not declared any more.
        let items = used.into_iter().map(|id| item_of(id, declared.get(id)));
        parts.push(format!("{USED_HEADING}\n\n{}", as_items(items)));
    }
    let others = as_untaken(used, declared);
    if !others.is_empty() {
        if parts.is_empty() {
            parts.push("You use none.".to_string());
        }
        parts.push(format!("{FORBIDDEN_HEADING}\n\n{others}"));
    }
    if parts.is_empty() { "None are declared.".to_string() } else { parts.join("\n\n") }
}

/// Return an item for each declared resource that is not among the `used` ones.
pub fn as_untaken(used: &[ResourceId], declared: &ResourceMap) -> String {
    let others = declared.iter().filter(|(id, _)| !used.contains(id));
    as_items(others.map(|(id, resource)| item_of(id, Some(resource))))
}

fn as_items(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join("\n")
}

fn item_of(id: &ResourceId, resource: Option<&Resource>) -> String {
    match resource.map(|resource| resource.description.as_str()) {
        None | Some("") => format!("- {id}"),
        Some(description) => format!("- {id}: {description}"),
    }
}
