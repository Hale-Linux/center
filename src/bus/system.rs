//! haled: the only one that changes the computer. Section 3.3 of CONTRACTS.md.

use super::{Bus, Peer, Service};
use crate::model::{
    Answer, Event, Grant, Mode, Pending, Rules, Status, Trouble, answer, events, grants, pending, rules,
};
use std::{
    thread,
    time::{Duration, Instant},
};

pub(super) const PEER: Peer =
    Peer { name: Service::System.name(), path: "/org/halelinux/System1", interface: "org.halelinux.System1" };

/// haled gives up before that: a minute and a half for finding out what there is to do, and two more
/// for a look at a server.
const SETTLE: Duration = Duration::from_secs(240);
/// Never ask more often than this.
const ROUND: Duration = Duration::from_secs(2);

/// What haled can be asked for.
#[derive(Clone)]
pub struct System(Bus);

impl System {
    /// Speaks to haled over this bus.
    pub fn new(bus: Bus) -> Self {
        Self(bus)
    }

    fn json(&self, method: &str) -> Result<String, Trouble> {
        self.0.call(&PEER, method, &())
    }

    fn answer(&self, method: &str, of: &str) -> Result<Answer, Trouble> {
        answer(&self.0.call::<_, String>(&PEER, method, &of)?)
    }

    /// What was done, newest first.
    pub fn events(&self, most: u32) -> Result<Vec<Event>, Trouble> {
        events(&self.0.call::<_, String>(&PEER, "ListEvents", &(most, 0i64))?)
    }

    /// What waits for the person.
    pub fn pending(&self) -> Result<Vec<Pending>, Trouble> {
        pending(&self.json("ListPending")?)
    }

    /// How much the assistant may do alone.
    pub fn mode(&self) -> Result<Mode, Trouble> {
        let code = self.json("GetMode")?;
        Mode::from_code(&code).ok_or(Trouble::Unknown)
    }

    /// What the rules in force say about every kind of action.
    pub fn rules(&self) -> Result<Rules, Trouble> {
        rules(&self.json("GetRules")?)
    }

    /// What the person allowed to their widgets.
    pub fn grants(&self) -> Result<Vec<Grant>, Trouble> {
        grants(&self.json("GetWidgetGrants")?)
    }

    /// Asks for an action without arguments. The answer comes as soon as there is something to say:
    /// the end, the question for the person, or an event that can be followed.
    pub fn execute(&self, tool: &str, action: &str) -> Result<Answer, Trouble> {
        let request = serde_json::json!({ "tool": tool, "action": action }).to_string();
        self.settled(|| self.answer("Execute", &request))
    }

    /// The same with arguments.
    pub fn execute_with(&self, tool: &str, action: &str, args: &[(&str, &str)]) -> Result<Answer, Trouble> {
        let args: serde_json::Map<_, _> = args.iter().map(|(k, v)| ((*k).to_owned(), (*v).into())).collect();
        let request = serde_json::json!({ "tool": tool, "action": action, "args": args }).to_string();
        self.settled(|| self.answer("Execute", &request))
    }

    /// An answer `running` is worth something only if haled has written an event down that can be
    /// followed. It never does for what only looks, and older ones not before they know what there is
    /// to do. An identical request joins the one that is under way, so it is safe to ask again.
    fn settled(&self, ask: impl Fn() -> Result<Answer, Trouble>) -> Result<Answer, Trouble> {
        let begin = Instant::now();
        loop {
            let round = Instant::now();
            let answer = ask()?;
            if answer.status != Status::Running || self.events(20)?.iter().any(|e| e.id == answer.snapshot_id) {
                return Ok(answer);
            }
            if begin.elapsed() > SETTLE {
                return Err(Trouble::Silent);
            }
            thread::sleep(ROUND.saturating_sub(round.elapsed()));
        }
    }

    /// Takes something back.
    pub fn undo(&self, event: &str) -> Result<Answer, Trouble> {
        self.answer("Undo", event)
    }

    /// Asks once more for something that did not work.
    pub fn retry(&self, event: &str) -> Result<Answer, Trouble> {
        self.answer("Retry", event)
    }

    /// Withdraws something that waits, or stops something that runs.
    pub fn cancel(&self, event: &str) -> Result<(), Trouble> {
        self.0.call(&PEER, "Cancel", &event)
    }

    /// Lets the assistant do more or less alone.
    pub fn set_mode(&self, mode: Mode) -> Result<Answer, Trouble> {
        self.answer("SetMode", mode.code())
    }

    /// Stops the assistant at once.
    pub fn lockdown(&self) -> Result<(), Trouble> {
        self.0.call(&PEER, "Lockdown", &())
    }

    /// Opens the approval screen, if something waits.
    pub fn show_approval(&self) -> Result<(), Trouble> {
        self.0.call(&PEER, "ShowApproval", &())
    }

    /// Whether the firewall runs.
    pub fn firewall(&self) -> Result<bool, Trouble> {
        self.0.is_there(Service::Firewall)
    }
}
