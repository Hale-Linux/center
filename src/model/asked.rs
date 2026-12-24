//! Who asked for something, and whose words the reason is.

use super::{Actor, one_line};
use hale_ui::{Words, same, t};
use serde::Deserialize;

/// Who asked, as haled found out by itself: 3.4 of the contract.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// The name. It is worth something only when it is `known`.
    pub who: String,
    /// haled has checked the name. A program that merely calls itself Memo is not known.
    pub known: bool,
    /// Where the program is.
    pub path: String,
    /// The login name, when more than one person is logged in.
    pub account: String,
}

impl Asked {
    /// Cuts names nobody can read, and keeps them on one line. A path is never longer than this.
    pub(super) fn shorten(&mut self) {
        for (text, most) in [(&mut self.who, 100), (&mut self.path, 4_096), (&mut self.account, 100)] {
            one_line(text, most);
        }
    }

    /// What is known about a program that only gave itself a name: where it is, else that name in
    /// quotes. Nothing for a name that was checked, and for a service that does not say who asked.
    pub fn stranger(&self) -> Option<Words> {
        match (self.known, self.path.is_empty(), self.who.is_empty()) {
            (true, ..) | (_, true, true) => None,
            (_, false, _) => Some(same(self.path.clone())),
            _ => Some(t(format!("“{}”", self.who), format!("“{}”", self.who))),
        }
    }

    /// Whether it was the assistant, and not something that calls itself so.
    pub fn is_memo(&self) -> bool {
        self.known && self.who == "Memo"
    }
}

/// What to call the reason of a request. It is always what the program says; nobody knows whether the
/// person said so. Without `asked` the service found out by itself that it was the assistant.
pub fn reason_title(asked: Option<&Asked>, actor: Actor) -> Words {
    if asked.map_or(actor == Actor::Memo, Asked::is_memo) {
        t("Memo’nun verdiği gerekçe", "The reason Memo gave")
    } else {
        t("Programın verdiği gerekçe", "The reason the program gave")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(who: &str, known: bool, path: &str) -> Asked {
        Asked { who: who.into(), known, path: path.into(), account: String::new() }
    }

    #[test]
    fn a_name_nobody_checked_is_never_shown_as_one() {
        assert_eq!(asked("Memo", true, "/usr/lib/memo/memo").stranger(), None);
        assert_eq!(asked("Memo", false, "/home/a/Memo").stranger(), Some(same("/home/a/Memo")));
        assert_eq!(asked("Memo", false, "").stranger(), Some(same("“Memo”")));
        assert_eq!(Asked::default().stranger(), None, "a service that says nothing accuses nobody");
        // A missing `known` counts as false.
        let bare: Asked = serde_json::from_str(r#"{"who":"Memo","path":"/tmp/Memo"}"#).unwrap();
        assert!(bare.stranger().is_some());
    }

    #[test]
    fn the_reason_is_always_that_of_the_program() {
        let memo = t("Memo’nun verdiği gerekçe", "The reason Memo gave");
        let program = t("Programın verdiği gerekçe", "The reason the program gave");
        assert_eq!(reason_title(Some(&asked("Memo", true, "")), Actor::Memo), memo);
        assert_eq!(reason_title(None, Actor::Memo), memo);
        assert_eq!(reason_title(Some(&asked("Memo", false, "/tmp/Memo")), Actor::Memo), program);
        assert_eq!(reason_title(Some(&asked("Hale", true, "")), Actor::User), program);
        assert_eq!(reason_title(None, Actor::User), program);
    }
}
