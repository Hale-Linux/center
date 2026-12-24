//! What the session says about the assistant.

use super::{list, one_line, read};
use hale_ui::Mood;
use serde::Deserialize;

/// Longer than any word, sentence or name the session has for the assistant.
const LONGEST: usize = 300;

/// More assistants than anybody has.
const MOST_HELPERS: usize = 12;

/// Whether an assistant can be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    /// It can.
    Ready,
    /// Somebody has to sign in first; for Memo: it has no model.
    SignIn,
    /// It is not installed.
    Missing,
}

/// Somebody who can answer: Memo, or another assistant that Memo runs.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Helper {
    /// `memo`, `claude-code`, …
    pub id: String,
    /// As a person knows it.
    pub name: String,
    /// Whether it can be asked.
    pub state: Standing,
    /// It answers in every new chat.
    #[serde(default)]
    pub main: bool,
}

/// Reads the list of the session. What cannot be read is left out.
pub fn helpers(json: &str) -> Vec<Helper> {
    let mut all: Vec<Helper> = list(read(json).ok());
    let fine = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    all.retain(|h| !h.name.trim().is_empty() && (1..=64).contains(&h.id.len()) && h.id.chars().all(fine));
    all.truncate(MOST_HELPERS);
    all.iter_mut().for_each(|h| one_line(&mut h.name, 40));
    all
}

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
    /// `local`, `key`, `free`, or `other` while another assistant answers; empty when the service does not say.
    pub model_kind: String,
    /// The name of the model or of the other assistant, may be empty.
    pub model_name: String,
    /// Everybody who can answer, Memo first. Empty when the service knows no others.
    pub helpers: Vec<Helper>,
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
    /// See [`Assistant::helpers`].
    Helpers(Vec<Helper>),
}

impl Assistant {
    /// The name of the other assistant that answers instead of Memo.
    pub fn other(&self) -> Option<&str> {
        let main = self.helpers.iter().find(|h| h.main && h.id != "memo").map(|h| h.name.as_str());
        main.or((self.model_kind == "other" && !self.model_name.is_empty()).then_some(self.model_name.as_str()))
    }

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
                Change::Helpers(v) => self.helpers = v,
            }
        }
    }
}
