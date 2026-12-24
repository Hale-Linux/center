//! What the services say, in the shapes of CONTRACTS.md. Everything that comes from outside is read
//! here, once; the pages can rely on it. Values this program does not know become `Other`, so that a
//! newer service never makes a page fail.

mod asked;
mod assistant;
mod design;
mod event;
mod grants;
mod image;
mod rules;

pub use asked::{Asked, reason_title};
pub use assistant::{Assistant, Change, Helper, Standing, helpers};
pub use design::{Design, Hours, Ready, Restyled, Sketch, restyled};
pub use event::{
    Actor, Answer, Event, MOST_EVENTS, POINTS_TOOL, Pending, Progress, State, Status, Undo, answer, events, merged,
    pending,
};
pub use grants::{Grant, grants};
pub use image::{IMAGE_TOOL, Image, Images};
pub use rules::{Kind, Mode, Rules, Updates, Verdict, rules};

use hale_ui::{Words, t};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A longer answer is not read: nothing a person looks at is this large.
const MOST: usize = 8 << 20;

/// Why something could not be learned or done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The service is not there and cannot be started.
    Missing,
    /// It did not answer in time.
    Silent,
    /// Only somebody who sits at this computer may ask.
    Away,
    /// The service does not know what it was asked for; an older one, perhaps.
    Unknown,
    /// What it was asked about is no longer there.
    Gone,
    /// The service said why, in words for the person.
    Said(Words),
    /// Anything else, in the words of the service, for the log.
    Failed(String),
}

impl Trouble {
    /// What to tell the person: why it is so, and what helps.
    pub fn words(&self) -> Words {
        match self {
            Trouble::Missing => t(
                "Sistemin bu işi yapan parçası çalışmıyor. Bilgisayarı yeniden başlatmak çoğu zaman yeter.",
                "The part of the system that does this is not running. Restarting the computer usually helps.",
            ),
            Trouble::Silent => t(
                "Sistem yanıt vermedi. Biraz sonra yeniden dene.",
                "The system did not answer. Try again in a moment.",
            ),
            Trouble::Away => t(
                "Bunu yalnızca bilgisayarın başındaki kişi yapabilir.",
                "Only somebody who sits at this computer can do this.",
            ),
            Trouble::Unknown => t("Sistemin bu sürümü bunu yapamıyor.", "This version of the system cannot do that."),
            Trouble::Gone => t("Bu iş artık geçmişte yok.", "This is no longer in the history."),
            Trouble::Said(words) => words.clone(),
            Trouble::Failed(_) => t(
                "Beklenmeyen bir hata oldu. Biraz sonra yeniden dene.",
                "Something unexpected went wrong. Try again in a moment.",
            ),
        }
    }
}

/// Something a service has to be asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Known<T> {
    /// There is no answer yet.
    Asked,
    /// The answer.
    Yes(T),
    /// There is none, and why.
    No(Trouble),
}

impl<T> Known<T> {
    /// The answer, if there is one.
    pub fn get(&self) -> Option<&T> {
        if let Known::Yes(v) = self { Some(v) } else { None }
    }

    /// Why there is none.
    pub fn trouble(&self) -> Option<&Trouble> {
        if let Known::No(t) = self { Some(t) } else { None }
    }
}

impl<T> From<Result<T, Trouble>> for Known<T> {
    fn from(r: Result<T, Trouble>) -> Self {
        r.map_or_else(Known::No, Known::Yes)
    }
}

/// Cuts a text that is longer than anything a person reads: laying it out would hold up the window.
pub(crate) fn cut(text: &mut String, most: usize) {
    if let Some((end, _)) = text.char_indices().nth(most) {
        text.truncate(end);
        text.push('…');
    }
}

/// The same for a text in both languages.
pub(crate) fn shorten(words: &mut Words, most: usize) {
    cut(words.tr.to_mut(), most);
    cut(words.en.to_mut(), most);
}

/// The same for a name or a title, which also has to stay on its line: a program could end the line in its own
/// name and go on with words that look like those of the window. What does not belong there is seen as `\u{fffd}`.
pub(crate) fn one_line(text: &mut String, most: usize) {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    if text.contains(breaks) {
        *text = text.replace(breaks, "\u{fffd}");
    }
    cut(text, most);
}

/// The same for a title in both languages.
pub(crate) fn title(words: &mut Words, most: usize) {
    one_line(words.tr.to_mut(), most);
    one_line(words.en.to_mut(), most);
}

/// Reads a list, which a service without anything to say may write as `null`. An entry without sense is left
/// out: it shall not cost all the others.
pub(crate) fn list<T: DeserializeOwned>(all: Option<Vec<Value>>) -> Vec<T> {
    let read = |v| serde_json::from_value(v).inspect_err(|e| eprintln!("hale-center: an entry of a list: {e}")).ok();
    all.unwrap_or_default().into_iter().filter_map(read).collect()
}

/// Reads the JSON of a service.
pub fn read<T: DeserializeOwned>(json: &str) -> Result<T, Trouble> {
    if json.len() > MOST {
        return Err(Trouble::Failed(format!("an answer of {} bytes", json.len())));
    }
    serde_json::from_str(json).map_err(|e| Trouble::Failed(e.to_string()))
}
