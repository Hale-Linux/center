//! What was done, what waits, and the answers to requests.

use super::{Asked, IMAGE_TOOL, Trouble, cut, list, read, shorten, title};
use hale_ui::Words;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use std::collections::HashSet;

/// The tool of the restore points.
pub const POINTS_TOOL: &str = "sys_btrfs_snapshot";
/// haled lists no more events than this at once. More of them would only make the window slow.
pub const MOST_EVENTS: usize = 500;
/// More than anybody reads of a title, and of what there is to say about it.
const TITLE: usize = 300;
const DETAIL: usize = 2_000;
/// haled takes no longer reason than this.
const REASON: usize = 4_096;

/// Who did something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Actor {
    /// The assistant.
    Memo,
    /// The person.
    User,
    /// The computer by itself.
    System,
    /// Somebody this version does not know.
    #[default]
    #[serde(other)]
    Other,
}

/// How far something is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// It is being done.
    Running,
    /// The person is being asked.
    Waiting,
    /// It was done.
    Done,
    /// It did not work.
    Failed,
    /// It was not allowed.
    Refused,
    /// It was done and taken back.
    Undone,
    /// Something this version does not know.
    #[default]
    #[serde(other)]
    Other,
}

/// Whether something can be taken back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Undo {
    /// It can.
    Yes,
    /// It was.
    Done,
    /// It cannot.
    #[default]
    #[serde(other)]
    No,
}

/// One thing that was done, tried or asked for: 3.3 of the contract.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Event {
    /// Names it.
    pub id: String,
    /// When, in milliseconds since 1970.
    pub time: i64,
    /// Who.
    pub actor: Actor,
    /// The kind of tool.
    pub tool: String,
    /// What the tool did.
    pub action: String,
    /// What was done.
    pub title: Words,
    /// More about it.
    pub detail: Words,
    /// How far it is.
    pub state: State,
    /// Whether it can be taken back.
    pub undo: Undo,
    /// Why, in the words of the program that asked.
    pub reason: String,
    /// Who asked; missing when the service does not say.
    #[serde(deserialize_with = "leniently")]
    pub asked: Option<Asked>,
    /// How far it is, while it is being done and somebody knows.
    #[serde(deserialize_with = "leniently")]
    pub progress: Option<Progress>,
}

/// How far something is that takes a while. The names are those of the installer's reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// From 0 to 1.
    pub part: f32,
    /// Bytes so far.
    pub bytes: u64,
    /// Bytes in all, 0 when nobody knows.
    pub total: u64,
    /// Bytes per second, 0 when nobody knows.
    pub rate: u64,
    /// Seconds that are left, 0 when nobody knows.
    pub eta: u64,
}

/// What makes no sense is left out; it must not cost the whole list.
fn leniently<'de, D: Deserializer<'de>, T: DeserializeOwned>(from: D) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(from)?).ok())
}

/// Puts newer events in front of the ones that were known already. A window that stays open for weeks
/// forgets the oldest.
pub fn merged(new: Vec<Event>, known: &[Event]) -> Vec<Event> {
    let Some(oldest) = new.last().map(|e| e.time) else { return known.to_vec() };
    let mut all = new;
    let fresh = all.len();
    for e in known {
        if e.time <= oldest && !all[..fresh].iter().any(|n| n.id == e.id) {
            all.push(e.clone());
        }
    }
    all.truncate(MOST_EVENTS);
    all
}

impl Event {
    /// Whether it is still going on.
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Running | State::Waiting)
    }

    /// Whether it changes the version of the system.
    pub fn is_about_image(&self) -> bool {
        self.tool == IMAGE_TOOL && self.action.starts_with("bootc_")
    }

    /// Whether it brought or wanted to bring a new version.
    pub fn is_upgrade(&self) -> bool {
        self.tool == IMAGE_TOOL && self.action == "bootc_upgrade"
    }

    /// What is known about the program that asked, if nobody checked its name.
    pub fn stranger(&self) -> Option<Words> {
        self.asked.as_ref()?.stranger()
    }

    /// Whether it is about a restore point of the person's files.
    pub fn is_about_point(&self) -> bool {
        self.tool == POINTS_TOOL
    }

    /// Whether it did bring one. When there was none, that is also done, but there is nothing to take
    /// back.
    pub fn brought_version(&self) -> bool {
        self.is_upgrade() && self.state == State::Done && self.undo != Undo::No
    }

    /// Whether the computer looked for a new version by itself and found none, which it does several
    /// times a day.
    pub fn found_nothing(&self) -> bool {
        self.actor == Actor::System && self.is_upgrade() && self.state == State::Done && !self.brought_version()
    }
}

/// Reads a list of events; a service without any may say `null`. Of two with one name the first stays: a press
/// on the second would open the first.
pub fn events(json: &str) -> Result<Vec<Event>, Trouble> {
    let mut all: Vec<Event> = list(read(json)?);
    let mut seen = HashSet::new();
    all.retain(|e| !e.id.is_empty() && !e.title.is_empty() && seen.insert(e.id.clone()));
    all.truncate(MOST_EVENTS);
    for e in &mut all {
        title(&mut e.title, TITLE);
        shorten(&mut e.detail, DETAIL);
        cut(&mut e.reason, REASON);
        e.asked.iter_mut().for_each(Asked::shorten);
    }
    Ok(all)
}

/// Something that waits for the person: 3.4 of the contract.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Pending {
    /// The event it belongs to.
    pub id: String,
    /// What would happen.
    pub title: Words,
    /// Who asks; missing when the service does not say.
    #[serde(deserialize_with = "leniently")]
    pub asked: Option<Asked>,
}

/// Reads the list of what waits.
pub fn pending(json: &str) -> Result<Vec<Pending>, Trouble> {
    let mut all: Vec<Pending> = list(read(json)?);
    all.truncate(MOST_EVENTS);
    for p in &mut all {
        title(&mut p.title, TITLE);
        p.asked.iter_mut().for_each(Asked::shorten);
    }
    Ok(all)
}

/// What became of a request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// It is done, or there was nothing to do.
    Ok,
    /// It was not allowed.
    Denied,
    /// The person is being asked.
    PendingApproval,
    /// It is still going on.
    Running,
    /// It did not work.
    #[default]
    #[serde(other)]
    Failed,
}

/// The answer to a request: 3.1 of the contract.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Answer {
    /// What became of it.
    pub status: Status,
    /// What the action found out, for programs.
    pub output: String,
    /// The event to follow; empty when nothing was written down.
    pub snapshot_id: String,
    /// What to tell the person.
    pub text: Words,
}

/// Reads the answer to a request.
pub fn answer(json: &str) -> Result<Answer, Trouble> {
    let mut answer: Answer = read(json)?;
    shorten(&mut answer.text, DETAIL);
    Ok(answer)
}

impl Answer {
    /// The answer of something that is simply done.
    pub fn done() -> Self {
        Answer { status: Status::Ok, ..Answer::default() }
    }

    /// Whether there is more to come.
    pub fn is_open(&self) -> bool {
        matches!(self.status, Status::Running | Status::PendingApproval)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_read_and_strange_values_do_no_harm() {
        let all = events(
            r#"[{"id":"1","time":5,"actor":"memo","title":{"tr":"Bluetooth yeniden başlatıldı","en":"Bluetooth restarted"},
                 "state":"done","undo":"yes","new":true},
                {"id":"2","actor":"cat","title":{"tr":"Bir iş"},"state":"resting","undo":"maybe"},
                {"id":"","title":{"tr":"Adsız"}}, {"id":"4"}]"#,
        )
        .unwrap();
        assert_eq!(all.len(), 2, "an event without a name or a title is none");
        assert_eq!((all[0].actor, all[0].state, all[0].undo), (Actor::Memo, State::Done, Undo::Yes));
        assert_eq!((all[1].actor, all[1].state, all[1].undo), (Actor::Other, State::Other, Undo::No));
        assert_eq!(events("null").unwrap(), []);
        let twice = r#"[{"id":"1","time":9,"title":{"tr":"a"}}, {"id":"1","time":5,"title":{"tr":"b"}}]"#;
        assert_eq!(events(twice).unwrap().iter().map(|e| e.time).collect::<Vec<_>>(), [9]);
        // Who asked is told since 24 December; what cannot be understood costs nothing.
        let who = r#"[{"id":"1","title":{"tr":"a"},"asked":{"who":"Memo","known":true}},
                      {"id":"2","title":{"tr":"b"},"asked":"Memo"}, {"id":"3","title":{"tr":"c"}}]"#;
        let who: Vec<_> = events(who).unwrap().into_iter().map(|e| e.asked.map(|a| (a.who, a.known))).collect();
        assert_eq!(who, [Some(("Memo".to_owned(), true)), None, None]);
        assert!(matches!(events("{"), Err(Trouble::Failed(_))));
    }

    #[test]
    fn progress_is_optional_and_nonsense_costs_nothing() {
        let all = events(
            r#"[{"id":"1","title":{"tr":"a"},"progress":{"part":0.4,"bytes":180,"total":412}},
                {"id":"2","title":{"tr":"b"},"progress":{"part":"half"}},
                {"id":"3","title":{"tr":"c"},"progress":null}]"#,
        )
        .unwrap();
        assert_eq!(all[0].progress, Some(Progress { part: 0.4, bytes: 180, total: 412, rate: 0, eta: 0 }));
        assert_eq!((all[1].progress, all[2].progress), (None, None));
    }

    #[test]
    fn newer_events_replace_the_ones_that_were_known() {
        let e = |id: &str, time, state| Event { id: id.into(), time, state, ..Event::default() };
        let known = [e("3", 30, State::Running), e("2", 20, State::Done), e("1", 10, State::Done)];
        let new = vec![e("4", 40, State::Running), e("3", 30, State::Done)];
        let all = merged(new, &known);
        let short: Vec<_> = all.iter().map(|e| (e.id.as_str(), e.state)).collect();
        assert_eq!(short, [("4", State::Running), ("3", State::Done), ("2", State::Done), ("1", State::Done)]);
        assert_eq!(merged(Vec::new(), &known), known);
    }

    #[test]
    fn a_flood_and_texts_without_an_end_are_cut() {
        let one = |i: usize| {
            format!(
                r#"{{"id":"{i}","time":{},"title":{{"tr":"{}"}},"detail":{{"en":"{}"}},"reason":"{}"}}"#,
                20_000 - i,
                "ş".repeat(600),
                "x".repeat(2_500),
                "y".repeat(5_000)
            )
        };
        let json = format!("[{}]", (0..600).map(one).collect::<Vec<_>>().join(","));
        let all = events(&json).unwrap();
        assert_eq!(all.len(), MOST_EVENTS);
        let long = |w: &str| w.chars().count();
        assert_eq!((long(&all[0].title.tr), long(&all[0].detail.en), long(&all[0].reason)), (301, 2_001, 4_097));
        assert!(all[0].title.tr.ends_with('…') && all[0].title.en.is_empty());
        // What is known already does not pile up either.
        let newer: Vec<Event> = all
            .iter()
            .take(30)
            .cloned()
            .map(|e| Event { id: format!("n{}", e.id), time: e.time + 90_000, ..e })
            .collect();
        assert_eq!(merged(newer, &all).len(), MOST_EVENTS);
    }

    #[test]
    fn an_answer_that_cannot_be_understood_is_a_failure() {
        let a: Answer = read(r#"{"status":"pending_approval","snapshot_id":"7"}"#).unwrap();
        assert_eq!((a.status, &*a.snapshot_id), (Status::PendingApproval, "7"));
        assert_eq!(read::<Answer>(r#"{"status":"exploded"}"#).unwrap().status, Status::Failed);
        assert_eq!(read::<Answer>("{}").unwrap().status, Status::Failed);
    }
}
