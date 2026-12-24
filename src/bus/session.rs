//! hale-session: what the desktop knows about the assistant. Section 4 of CONTRACTS.md.

use super::{Bus, Peer, Service};
use crate::model::{Answer, Assistant, Change, Event, Trouble, answer, events, helpers};
use hale_ui::Mood;
use std::collections::HashMap;
use zbus::wire::OwnedVariant;

pub(super) const PEER: Peer =
    Peer { name: Service::Session.name(), path: "/org/halelinux/Session1", interface: "org.halelinux.Session1" };
const PROPERTIES: Peer = Peer { interface: "org.freedesktop.DBus.Properties", ..PEER };

/// What hale-session can be asked for.
#[derive(Clone)]
pub struct Session(Bus);

impl Session {
    /// Speaks to hale-session over this bus.
    pub fn new(bus: Bus) -> Self {
        Self(bus)
    }

    /// Everything about the assistant.
    pub fn assistant(&self) -> Result<Assistant, Trouble> {
        let all: HashMap<String, OwnedVariant> = self.0.call(&PROPERTIES, "GetAll", &PEER.interface)?;
        let mut assistant = Assistant::default();
        assistant.apply(changes(all));
        Ok(assistant)
    }

    /// What was done, the assistant's own work included, newest first.
    pub fn flow(&self, most: u32) -> Result<Vec<Event>, Trouble> {
        let most = i32::try_from(most).unwrap_or(i32::MAX);
        events(&self.0.call::<_, String>(&PEER, "Flow", &(most, 0i64))?)
    }

    /// Takes something back.
    pub fn undo(&self, event: &str) -> Result<Answer, Trouble> {
        answer(&self.0.call::<_, String>(&PEER, "Undo", &event)?)
    }

    /// Asks once more for something that did not work.
    pub fn retry(&self, event: &str) -> Result<(), Trouble> {
        self.0.call(&PEER, "Retry", &event)
    }

    /// Stops something that is being done.
    pub fn cancel(&self, event: &str) -> Result<(), Trouble> {
        self.0.call(&PEER, "Cancel", &event)
    }

    /// Opens the assistant.
    pub fn open_assistant(&self) -> Result<(), Trouble> {
        self.0.call(&PEER, "OpenAssistant", &())
    }

    /// Lets this one answer in every new chat.
    pub fn choose(&self, helper: &str) -> Result<(), Trouble> {
        self.0.call(&PEER, "SetAssistant", &helper)
    }

    /// Opens the place where this one is installed or signed in.
    pub fn prepare(&self, helper: &str) -> Result<(), Trouble> {
        self.0.call(&PEER, "PrepareAssistant", &helper)
    }
}

/// Reads properties; what this program does not know is left out.
pub(super) fn changes(all: HashMap<String, OwnedVariant>) -> Vec<Change> {
    let read = |(name, value): (String, OwnedVariant)| {
        let text = || String::try_from(value.clone()).ok();
        let flag = || bool::try_from(value.clone()).ok();
        Some(match name.as_str() {
            "State" => Change::State(text()?),
            "Word" => Change::Word(text()?),
            "Detail" => Change::Detail(text()?),
            "Ready" => Change::Ready(flag()?),
            "Configured" => Change::Configured(flag()?),
            "Mood" => Change::Mood(if text()? == "day" { Mood::Day } else { Mood::Night }),
            "ModelKind" => Change::ModelKind(text()?),
            "ModelName" => Change::ModelName(text()?),
            "Assistants" => Change::Helpers(helpers(&text()?)),
            _ => return None,
        })
    };
    all.into_iter().filter_map(read).collect()
}
