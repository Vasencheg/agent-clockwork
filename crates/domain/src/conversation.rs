//! The conversation of an agent, by which its program can go on with it later. The
//! program is kept with it, because another one cannot go on with it.

/// A program that agents run in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Provider {
    /// The one that a role gets where the settings name none.
    #[default]
    Claude,
    Agy,
    Opencode,
}

impl Provider {
    pub const ALL: [Provider; 3] =
        [Provider::Claude, Provider::Agy, Provider::Opencode];

    /// Return the program of that name, or `None`.
    pub fn from_text(word: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|provider| provider.as_text() == word)
    }

    /// Return the name of the program.
    pub fn as_text(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Agy => "agy",
            Provider::Opencode => "opencode",
        }
    }
}

/// The conversation that an agent is started in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub name: String,
    /// Whether it goes on, and does not begin.
    pub is_resumed: bool,
}

/// After so many agents were lost in one conversation a new one is begun: the
/// conversation itself may be what fails.
const MAX_LOSSES: u64 = 2;

/// One conversation with one program. No other program can go on with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    /// The name that the program gave it.
    pub name: String,
    pub provider: Provider,
    /// How many agents the task had lost when it began.
    pub losses_at_start: u64,
    /// The digest of the rules given in it, or an empty text.
    pub rules: String,
}

impl Conversation {
    /// Return whether an agent in that program can go on with it, after the task has
    /// lost so many agents.
    pub fn can_go_on(&self, provider: Provider, agents_lost: u64) -> bool {
        self.provider == provider
            && agents_lost.saturating_sub(self.losses_at_start) < MAX_LOSSES
    }

    /// Return whether an agent in that program that reports `name` is in it.
    pub fn is_same(&self, name: &str, provider: Provider) -> bool {
        self.name == name && self.provider == provider
    }
}
