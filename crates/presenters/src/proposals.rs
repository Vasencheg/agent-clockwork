//! Proposals: those that wait for a decision, and what became of those of a task. How a
//! planner reads them is in `ipc.rs`.

use cwk_domain::proposal::{Proposal, ProposalMap, Resolution};

use crate::block::Block;
use crate::text::Text;
use crate::theme::{
    ACTIVE, GOOD, QUIET, empty_line, empty_placeholder, facts, panel, section, table,
};

/// Frame all proposals, the undecided first.
pub fn as_list(proposals: &ProposalMap) -> Block {
    if proposals.is_empty() {
        return section("Proposals", empty_placeholder(), "");
    }
    let mut ordered: Vec<&Proposal> = proposals.values().collect();
    ordered.sort_by_key(|proposal| proposal.resolution != Resolution::Open);
    let row = |proposal: &Proposal| {
        vec![
            Text::plain(proposal.id.to_string()),
            Text::plain(proposal.author.to_string()),
            state_of(proposal),
            Text::plain(&proposal.title),
        ]
    };
    let rows = ordered.into_iter().map(row).collect();
    let table = table(&["proposal", "by", "state", "title"], &[], rows);
    section("Proposals", Block::Table(table), "cwk proposal show --id ...")
}

/// Frame one proposal in full.
pub fn as_panel(proposal: &Proposal) -> Block {
    let mut rows = vec![
        ("state", Block::Text(state_of(proposal))),
        ("by", Block::Text(Text::plain(proposal.author.to_string()))),
    ];
    if let Some(task) = &proposal.task {
        rows.push(("task", Block::Text(Text::plain(task.to_string()))));
    }
    let mut parts = vec![facts(rows)];
    if !proposal.why.is_empty() {
        parts.extend([empty_line(), Block::Markdown(proposal.why.clone())]);
    }
    panel(&proposal.id.to_string(), &proposal.title, parts, QUIET)
}

/// Return what was decided about a proposal.
pub fn state_of(proposal: &Proposal) -> Text {
    match &proposal.resolution {
        Resolution::Open => Text::styled("open", ACTIVE),
        Resolution::Accepted(task) => Text::styled(format!("became {task}"), GOOD),
        Resolution::Rejected(reason) => {
            Text::styled(format!("turned down: {reason}"), QUIET)
        }
    }
}

/// Return a proposal, who filed it and on which task it came up.
pub fn as_line(proposal: &Proposal) -> String {
    let Proposal { id, title, author, task, .. } = proposal;
    let source = task.as_ref().map(|task| format!(", from {task}"));
    format!("{id} {title} ({author}{})", source.unwrap_or_default())
}

/// Return what a planner is told about undecided proposals.
pub fn as_prompt_text(proposals: &[Proposal]) -> String {
    let lines: Vec<String> =
        proposals.iter().map(|proposal| format!("- {}\n", as_line(proposal))).collect();
    format!(
        "These proposals were filed during the work and are yours to decide:\n{}Read and \
         decide each with `cwk-proposal-triage`.",
        lines.concat()
    )
}

/// Frame the undecided proposals of the board.
pub fn as_section(proposals: &[Proposal]) -> Block {
    let mut lines = Vec::new();
    for proposal in proposals {
        lines.push(Block::Text(Text::plain(format!("• {}", as_line(proposal)))));
    }
    section(
        "Proposed, and not decided",
        Block::Group(lines),
        "cwk proposal show --id ...",
    )
}

/// Frame the proposals that came up on a task and what became of each.
pub fn as_outcomes(proposals: &[Proposal]) -> Block {
    let row = |proposal: &Proposal| {
        let id = Text::plain(proposal.id.to_string());
        vec![id, state_of(proposal), Text::plain(&proposal.title)]
    };
    let rows = proposals.iter().map(row).collect();
    let table = table(&["proposal", "state", "title"], &[], rows);
    section("Proposed along the way", Block::Table(table), "")
}
