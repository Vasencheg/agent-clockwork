//! Which agent program a role gets, with which model, and how hard it is to think. What
//! is not named is left out, so that the program takes its own default.

use crate::conversation::Provider;
use crate::names::ModelName;

/// How hard an agent is asked to think. Not every program has such an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

impl Effort {
    pub const ALL: [Effort; 5] =
        [Effort::Low, Effort::Medium, Effort::High, Effort::XHigh, Effort::Max];

    /// Return the word for it in the settings.
    pub fn as_text(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::XHigh => "xhigh",
            Effort::Max => "max",
        }
    }
}

/// How the agent of one role is started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Setup {
    pub provider: Provider,
    /// `None` leaves the choice to the program.
    pub model: Option<ModelName>,
    pub effort: Option<Effort>,
    /// Whether the settings say it, and it is not the default of the engine.
    pub is_from_settings: bool,
}

impl Setup {
    /// Return it in a few words: `claude, haiku, low`.
    pub fn as_text(&self) -> String {
        let model = self.model.as_ref().map(ToString::to_string);
        let effort = self.effort.map(|effort| effort.as_text().to_string());
        let program = self.provider.as_text().to_string();
        let words: Vec<String> =
            [Some(program), model, effort].into_iter().flatten().collect();
        words.join(", ")
    }
}
