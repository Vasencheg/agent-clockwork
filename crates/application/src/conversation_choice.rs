//! Choose between going on in a conversation and beginning a new one.
//!
//! An agent goes on where the same program had it before. It begins anew after its
//! agent was lost too often, because the conversation itself may be what fails.

use cwk_adapters::providers;
use cwk_domain::conversation::{Conversation, Provider, Session};
use cwk_domain::failure::Result;

/// Return how the program is started, and the conversation to write down. There is
/// neither where the program names a new one itself. `rules` is the digest of what the
/// agent is given now.
pub fn choose_conversation(
    earlier: Option<&Conversation>,
    provider: Provider,
    agents_lost: u64,
    rules: &str,
) -> Result<(Option<Session>, Option<Conversation>)> {
    let earlier =
        earlier.filter(|conversation| conversation.can_go_on(provider, agents_lost));
    let rules = rules.to_string();
    if let Some(earlier) = earlier {
        let session = Session { name: earlier.name.clone(), is_resumed: true };
        return Ok((Some(session), Some(Conversation { rules, ..earlier.clone() })));
    }
    if providers::names_own_sessions(provider) {
        return Ok((None, None));
    }
    let name = providers::new_session_name(provider)?;
    let session = Session { name: name.clone(), is_resumed: false };
    let losses_at_start = agents_lost;
    Ok((Some(session), Some(Conversation { name, provider, losses_at_start, rules })))
}
