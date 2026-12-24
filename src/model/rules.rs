//! What the assistant may do.

use super::{Trouble, list, read, title};
use hale_ui::Words;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// How much the assistant may do alone, from strict to free.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// It cannot touch the system.
    Locked,
    /// It asks before it touches the system.
    Hybrid,
    /// It asks only about what cannot be undone.
    Autonomous,
}

impl Mode {
    /// All of them, from strict to free.
    pub const ALL: [Mode; 3] = [Mode::Locked, Mode::Hybrid, Mode::Autonomous];

    /// The name in the contract.
    pub fn code(self) -> &'static str {
        match self {
            Mode::Locked => "locked",
            Mode::Hybrid => "hybrid",
            Mode::Autonomous => "autonomous",
        }
    }

    /// The mode with a name of the contract.
    pub fn from_code(code: &str) -> Option<Self> {
        Mode::ALL.into_iter().find(|m| m.code() == code)
    }

    /// Whether `next` gives the assistant more freedom.
    pub fn raises(self, next: Mode) -> bool {
        next as u8 > self as u8
    }
}

/// What happens when the assistant wants something of one kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// It just does it.
    Run,
    /// It asks, the person holds a key.
    Hold,
    /// It asks, the person types the password.
    Password,
    /// It may not.
    Refuse,
    /// Something this version does not know.
    #[default]
    #[serde(other)]
    Other,
}

/// One kind of action and what the rules in force say about it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Kind {
    /// What it is: installing apps, services.
    pub title: Words,
    /// While the assistant is locked.
    pub locked: Verdict,
    /// While it works with the person's approval.
    pub hybrid: Verdict,
    /// While it works on its own.
    pub autonomous: Verdict,
}

impl Kind {
    /// What the rules say in one mode.
    pub fn verdict(&self, mode: Mode) -> Verdict {
        match mode {
            Mode::Locked => self.locked,
            Mode::Hybrid => self.hybrid,
            Mode::Autonomous => self.autonomous,
        }
    }
}

/// Whether new versions of the system come by themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Updates {
    /// They are downloaded by themselves and start with the next restart.
    Auto,
    /// Somebody has to ask for them.
    Off,
    /// The service did not say.
    #[default]
    #[serde(other)]
    Unknown,
}

/// The rules in force on this computer.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// Whether new versions come by themselves.
    pub updates: Updates,
    /// The kinds of action, in the order to show them.
    #[serde(deserialize_with = "kinds")]
    pub kinds: Vec<Kind>,
}

/// Reads the rules in force.
pub fn rules(json: &str) -> Result<Rules, Trouble> {
    let mut rules: Rules = read(json)?;
    rules.kinds.truncate(MOST_KINDS);
    rules.kinds.iter_mut().for_each(|k| title(&mut k.title, TITLE));
    Ok(rules)
}

/// Far more kinds of action than there are, and a longer name than any of them has.
const MOST_KINDS: usize = 60;
const TITLE: usize = 120;

fn kinds<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Kind>, D::Error> {
    Option::<Vec<Value>>::deserialize(d).map(list)
}

impl Rules {
    /// Whether they are those of somebody who does not administer the computer: something is out of reach
    /// at every level, and nothing can be had for the password.
    pub fn is_for_guest(&self) -> bool {
        self.kinds.iter().any(|k| Mode::ALL.iter().all(|m| k.verdict(*m) == Verdict::Refuse))
            && !self.kinds.iter().any(|k| Mode::ALL.iter().any(|m| k.verdict(*m) == Verdict::Password))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_go_from_strict_to_free() {
        assert_eq!(Mode::from_code("hybrid"), Some(Mode::Hybrid));
        assert_eq!(Mode::from_code("root"), None);
        assert!(Mode::Locked.raises(Mode::Hybrid) && !Mode::Autonomous.raises(Mode::Hybrid));
        assert!(!Mode::Hybrid.raises(Mode::Hybrid));
    }

    #[test]
    fn rules_tell_who_administers_the_computer() {
        let kind = |hybrid, autonomous| Kind { locked: Verdict::Refuse, hybrid, autonomous, ..Kind::default() };
        let rules = |kinds: &[Kind]| Rules { kinds: kinds.to_vec(), ..Rules::default() };
        let never = kind(Verdict::Refuse, Verdict::Refuse);
        assert!(rules(std::slice::from_ref(&never)).is_for_guest());
        assert!(!rules(&[kind(Verdict::Hold, Verdict::Run)]).is_for_guest());
        // This computer allows something to nobody, but its administrator still has a password to give.
        assert!(!rules(&[never, kind(Verdict::Password, Verdict::Password)]).is_for_guest());
        assert!(!Rules::default().is_for_guest());
    }
}
