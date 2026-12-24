//! What the session says about the assistant.

use super::one_line;
use hale_ui::Mood;

/// Longer than any word, sentence or name the session has for the assistant.
const LONGEST: usize = 300;

/// What is known about the assistant: 4 of the contract.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Assistant {
    /// `idle`, `working`, `waiting`, `failed` or `off`.
    pub state: String,
    /// The word for it, in the session's language.
    pub word: String,
    /// More about it, in the session's language.
    pub detail: String,
    /// It answers.
    pub ready: bool,
    /// It has a model.
    pub configured: bool,
    /// Night or day.
    pub mood: Option<Mood>,
    /// `local`, `key` or `free`; empty when the service does not say.
    pub model_kind: String,
    /// The name of the model, may be empty.
    pub model_name: String,
}

/// A property of the assistant that has another value now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// See [`Assistant::state`].
    State(String),
    /// See [`Assistant::word`].
    Word(String),
    /// See [`Assistant::detail`].
    Detail(String),
    /// See [`Assistant::ready`].
    Ready(bool),
    /// See [`Assistant::configured`].
    Configured(bool),
    /// See [`Assistant::mood`].
    Mood(Mood),
    /// See [`Assistant::model_kind`].
    ModelKind(String),
    /// See [`Assistant::model_name`].
    ModelName(String),
}

impl Assistant {
    /// Takes over what changed.
    pub fn apply(&mut self, changes: Vec<Change>) {
        let short = |mut text: String| {
            one_line(&mut text, LONGEST);
            text
        };
        for change in changes {
            match change {
                Change::State(v) => self.state = v,
                Change::Word(v) => self.word = short(v),
                Change::Detail(v) => self.detail = short(v),
                Change::Ready(v) => self.ready = v,
                Change::Configured(v) => self.configured = v,
                Change::Mood(v) => self.mood = Some(v),
                Change::ModelKind(v) => self.model_kind = v,
                Change::ModelName(v) => self.model_name = short(v),
            }
        }
    }
}
