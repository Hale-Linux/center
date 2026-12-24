//! haled and hale-session as others see them on the bus, without anything behind them. What they do
//! follows CONTRACTS.md of core and the way haled answers: within three seconds, and with `running`
//! while it still finds out what there is to do. From then on there is an event, but none for what only
//! looks.

#![allow(dead_code)] // the example and the tests use different parts of it

pub mod line;

use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use zbus::{Connection, connection::Builder, interface, wire::OwnedVariant};

pub const SYSTEM: (&str, &str) = ("org.halelinux.System1", "/org/halelinux/System1");
pub const SESSION: (&str, &str) = ("org.halelinux.Session1", "/org/halelinux/Session1");

/// What both of them know.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub mode: String,
    pub events: Vec<Value>,
    pub pending: Vec<Value>,
    /// The answer of `bootc_status`.
    pub images: Value,
    /// A version that comes to light when somebody looks for one.
    pub newer: Option<Value>,
    /// The answer of `GetRules`; an older haled has none.
    pub rules: Option<Value>,
    /// The answer of `GetWidgetGrants`; an older haled has none.
    pub grants: Option<Value>,
    /// An older haled: it does not know `bootc_check`, and writes nothing down before it knows what
    /// there is to do.
    pub old: bool,
    /// So many answers are `running` before a look is over, or an older haled knows what there is to do.
    pub thinking: u32,
    /// It takes long to find out what there is to do; [`Shared::planned`] ends it.
    pub slow: bool,
    /// An error for every call: the last part of its name.
    pub trouble: Option<&'static str>,
    /// The properties of the session.
    pub assistant: HashMap<&'static str, Value>,
    /// What only the session knows.
    pub own: Vec<Value>,
    /// Every call that changes something.
    pub calls: Vec<String>,
}

/// The state, with the services that share it.
#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<State>>);

impl Shared {
    pub fn new(state: State) -> Self {
        Self(Arc::new(Mutex::new(state)))
    }

    pub fn now(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The calls since the last time.
    pub fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.now().calls)
    }

    /// haled has found out what there is to do, and asks the person.
    pub fn planned(&self) {
        let mut s = self.now();
        let Some(i) = s.events.iter().position(|e| e["state"] == "running" && !e["will"].is_null()) else { return };
        s.events[i]["title"] = s.events[i]["will"].take();
        s.events[i]["state"] = "waiting".into();
        let (id, title) = (s.events[i]["id"].clone(), s.events[i]["title"].clone());
        s.pending
            .insert(0, json!({"id": id, "title": title, "asked": {"who": "Hale Merkezi", "known": true, "quote": ""}}));
    }

    /// haled on this bus. It is gone when the connection is dropped.
    pub fn system(&self, address: &str) -> Connection {
        let service = System(self.clone());
        zbus::block_on(Builder::address(address).name(SYSTEM.0).serve_at(SYSTEM.1, service).build()).unwrap()
    }

    /// hale-session on this bus.
    pub fn session(&self, address: &str) -> Connection {
        let service = Session(self.clone());
        zbus::block_on(Builder::address(address).name(SESSION.0).serve_at(SESSION.1, service).build()).unwrap()
    }
}

/// Says something without a question.
pub fn signal(from: &Connection, service: (&str, &str), name: &str) {
    zbus::block_on(from.emit_signal(None::<&str>, service.1, service.0, name, &())).unwrap();
}

/// Tells about properties that changed.
pub fn properties(from: &Connection, changed: &[(&str, Value)]) {
    let changed: HashMap<&str, OwnedVariant> = changed.iter().map(|(k, v)| (*k, variant(v))).collect();
    let body = (SESSION.0, changed, Vec::<&str>::new());
    let what = zbus::block_on(from.emit_signal(
        None::<&str>,
        SESSION.1,
        "org.freedesktop.DBus.Properties",
        "PropertiesChanged",
        &body,
    ));
    what.unwrap();
}

fn variant(v: &Value) -> OwnedVariant {
    use zbus::wire::Variant;
    let v = match v {
        Value::Bool(b) => Variant::from(*b),
        Value::Number(n) => Variant::from(n.as_i64().unwrap_or_default() as i32),
        other => Variant::from(other.as_str().unwrap_or_default().to_owned()),
    };
    v.try_into().unwrap()
}

/// The errors of haled.
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.halelinux.System1.Error")]
pub enum Trouble {
    #[zbus(error)]
    Bus(zbus::Error),
    Unknown(String),
    NotAllowed(String),
    Invalid(String),
    Failed(String),
}

fn check(state: &State) -> Result<(), Trouble> {
    match state.trouble {
        None => Ok(()),
        Some("NotAllowed") => Err(Trouble::NotAllowed("you have no session at this computer".into())),
        Some("Unknown") => Err(Trouble::Unknown("no such event".into())),
        Some(other) => Err(Trouble::Failed(other.into())),
    }
}

fn answer(status: &str, id: &str, output: &Value) -> String {
    let output = if output.is_null() { String::new() } else { output.to_string() };
    json!({"status": status, "ring": 1, "output": output, "reason": "", "snapshot_id": id, "undo_available": false,
           "text": {"tr": "", "en": ""}})
    .to_string()
}

fn list(all: &[Value], most: usize) -> String {
    let some: Vec<&Value> = all.iter().take(most).collect();
    // Go writes nothing at all as null.
    if some.is_empty() { "null".into() } else { serde_json::to_string(&some).unwrap() }
}

struct System(Shared);

impl System {
    /// What needs approval: first haled finds out what there is to do, then the person is asked.
    fn ask(shared: &Shared, will: (&str, &str), tool: &str, action: &str) -> String {
        let mut s = shared.now();
        if let Some(open) = s.events.iter().find(|e| e["state"] == "waiting" || !e["will"].is_null()) {
            let status = if open["state"] == "waiting" { "pending_approval" } else { "running" };
            return answer(status, open["id"].as_str().unwrap(), &Value::Null);
        }
        let id = format!("new{}", s.events.len());
        if s.old && s.is_thinking() {
            return answer("running", &id, &Value::Null);
        }
        let looking = json!({"tr": "Yeni sürüm aranıyor", "en": "Looking for a new version"});
        s.events.insert(
            0,
            json!({"id": id, "time": now(), "actor": "user", "uid": 1000, "tool": tool, "action": action,
                   "title": looking, "detail": {"tr": "", "en": ""}, "state": "running", "undo": "no", "reason": "",
                   "will": {"tr": will.0, "en": will.1}}),
        );
        if s.slow {
            return answer("running", &id, &Value::Null);
        }
        drop(s);
        shared.planned();
        answer("pending_approval", &id, &Value::Null)
    }
}

impl State {
    fn is_thinking(&mut self) -> bool {
        let still = self.thinking > 0;
        self.thinking = self.thinking.saturating_sub(1);
        still
    }
}

#[interface(name = "org.halelinux.System1")]
impl System {
    fn get_mode(&self) -> Result<String, Trouble> {
        check(&self.0.now())?;
        Ok(self.0.now().mode.clone())
    }

    async fn set_mode(&self, mode: &str, #[zbus(connection)] c: &Connection) -> Result<String, Trouble> {
        const STRICT: [&str; 3] = ["locked", "hybrid", "autonomous"];
        let at = |m: &str| STRICT.iter().position(|x| *x == m).unwrap_or_default();
        let raises = {
            let mut s = self.0.now();
            check(&s)?;
            s.calls.push(format!("SetMode {mode}"));
            let raises = at(mode) > at(&s.mode);
            if !raises {
                s.mode = mode.to_owned();
            }
            raises
        };
        let answer = if raises {
            System::ask(&self.0, ("Memo’nun yetkisi artacak", "Memo will be allowed to do more"), "hale", "mode")
        } else {
            answer("ok", "", &Value::Null)
        };
        tell(c, &["ModeChanged", "PendingChanged", "EventsChanged"]).await?;
        Ok(answer)
    }

    async fn lockdown(&self, #[zbus(connection)] c: &Connection) -> Result<(), Trouble> {
        {
            let mut s = self.0.now();
            check(&s)?;
            s.calls.push("Lockdown".into());
            s.mode = "locked".into();
            s.pending.clear();
        }
        tell(c, &["ModeChanged", "PendingChanged"]).await
    }

    fn get_rules(&self) -> Result<String, zbus::fdo::Error> {
        let rules = self.0.now().rules.clone();
        rules.map(|r| r.to_string()).ok_or_else(|| zbus::fdo::Error::UnknownMethod("no such method".into()))
    }

    fn get_widget_grants(&self) -> Result<String, zbus::fdo::Error> {
        let grants = self.0.now().grants.clone();
        grants.map(|g| g.to_string()).ok_or_else(|| zbus::fdo::Error::UnknownMethod("no such method".into()))
    }

    fn list_events(&self, limit: u32, _before: i64) -> Result<String, Trouble> {
        let s = self.0.now();
        check(&s)?;
        Ok(list(&s.events, limit as usize))
    }

    fn list_pending(&self) -> Result<String, Trouble> {
        let s = self.0.now();
        check(&s)?;
        Ok(list(&s.pending, 100))
    }

    async fn execute(&self, request: &str, #[zbus(connection)] c: &Connection) -> Result<String, Trouble> {
        let asked: Value = serde_json::from_str(request).map_err(|e| Trouble::Invalid(e.to_string()))?;
        let (tool, action) = (asked["tool"].as_str().unwrap_or_default(), asked["action"].as_str().unwrap_or_default());
        let (old, newer) = {
            let mut s = self.0.now();
            check(&s)?;
            if action != "bootc_status" {
                s.calls.push(format!("{tool}.{action} {}", asked["args"]).replace(" null", ""));
            }
            if s.mode == "locked" && !matches!(action, "bootc_status" | "bootc_check") {
                let text = json!({"tr": "Memo kilitli, sisteme dokunamaz.", "en": "Memo is locked and cannot touch the system."});
                return Ok(json!({"status": "denied", "ring": 0, "snapshot_id": "", "undo_available": false,
                                 "text": text})
                .to_string());
            }
            (s.old, s.newer.is_some())
        };
        let look = || {
            let mut s = self.0.now();
            // It has a name, but nobody will ever find an event with it.
            if s.is_thinking() {
                return answer("running", "a look", &Value::Null);
            }
            if let Some(newer) = s.newer.clone() {
                s.images["available"] = newer;
            }
            answer("ok", "", &s.images)
        };
        let answer = match action {
            "bootc_status" => answer("ok", "", &self.0.now().images),
            "bootc_check" if !old => look(),
            "bootc_upgrade" if !newer => answer("ok", "", &self.0.now().images),
            "bootc_upgrade" => {
                System::ask(&self.0, ("Yeni sürüm indirilecek", "The new version will be downloaded"), tool, action)
            }
            "bootc_rollback" => {
                System::ask(&self.0, ("Önceki sürüme dönülecek", "The previous version will be used"), tool, action)
            }
            "start" => answer("ok", "", &Value::Null),
            "design_widget_revoke" => {
                if let Some(all) = self.0.now().grants.as_mut().and_then(Value::as_object_mut) {
                    all.remove(asked["args"]["name"].as_str().unwrap_or_default());
                }
                answer("ok", "", &Value::Null)
            }
            _ => return Err(Trouble::Invalid(format!("there is no action {tool}.{action}"))),
        };
        if action != "bootc_status" {
            tell(c, &["PendingChanged", "EventsChanged"]).await?;
        }
        Ok(answer)
    }

    async fn undo(&self, event: &str, #[zbus(connection)] c: &Connection) -> Result<String, Trouble> {
        {
            let mut s = self.0.now();
            check(&s)?;
            s.calls.push(format!("Undo {event}"));
            let found = s.events.iter_mut().find(|e| e["id"] == event);
            let found = found.ok_or_else(|| Trouble::Unknown("no such event".into()))?;
            (found["state"], found["undo"]) = ("undone".into(), "done".into());
        }
        tell(c, &["EventsChanged"]).await?;
        Ok(answer("ok", event, &Value::Null))
    }

    fn retry(&self, event: &str) -> Result<String, Trouble> {
        let mut s = self.0.now();
        check(&s)?;
        s.calls.push(format!("Retry {event}"));
        Ok(answer("failed", event, &Value::Null))
    }

    async fn cancel(&self, event: &str, #[zbus(connection)] c: &Connection) -> Result<(), Trouble> {
        {
            let mut s = self.0.now();
            check(&s)?;
            s.calls.push(format!("Cancel {event}"));
            s.pending.retain(|p| p["id"] != event);
            for e in s.events.iter_mut().filter(|e| e["id"] == event) {
                e["state"] = "refused".into();
                e["detail"] =
                    json!({"tr": "Vazgeçtin, hiçbir şey değişmedi.", "en": "You called it off. Nothing was changed."});
            }
        }
        tell(c, &["PendingChanged", "EventsChanged"]).await
    }

    fn show_approval(&self) {
        self.0.now().calls.push("ShowApproval".into());
    }
}

async fn tell(c: &Connection, signals: &[&str]) -> Result<(), Trouble> {
    for name in signals {
        c.emit_signal(None::<&str>, SYSTEM.1, SYSTEM.0, *name, &()).await?;
    }
    Ok(())
}

struct Session(Shared);

#[interface(name = "org.halelinux.Session1")]
impl Session {
    fn flow(&self, limit: i32, _before: i64) -> String {
        let s = self.0.now();
        let mut all: Vec<Value> = s.own.iter().chain(&s.events).cloned().collect();
        all.sort_by_key(|e| std::cmp::Reverse(e["time"].as_i64()));
        list(&all, limit as usize)
    }

    fn undo(&self, event: &str) -> String {
        self.0.now().calls.push(format!("session Undo {event}"));
        answer("ok", event, &Value::Null)
    }

    fn retry(&self, event: &str) {
        self.0.now().calls.push(format!("session Retry {event}"));
    }

    fn cancel(&self, event: &str) {
        self.0.now().calls.push(format!("session Cancel {event}"));
    }

    fn open_assistant(&self) {
        self.0.now().calls.push("OpenAssistant".into());
    }

    fn set_assistant(&self, id: &str) {
        self.0.now().calls.push(format!("SetAssistant {id}"));
    }

    fn prepare_assistant(&self, id: &str) {
        self.0.now().calls.push(format!("PrepareAssistant {id}"));
    }

    #[zbus(property)]
    fn assistants(&self) -> String {
        self.text("Assistants")
    }

    #[zbus(property)]
    fn state(&self) -> String {
        self.text("State")
    }

    #[zbus(property)]
    fn word(&self) -> String {
        self.text("Word")
    }

    #[zbus(property)]
    fn detail(&self) -> String {
        self.text("Detail")
    }

    #[zbus(property)]
    fn mood(&self) -> String {
        self.text("Mood")
    }

    #[zbus(property)]
    fn model_kind(&self) -> String {
        self.text("ModelKind")
    }

    #[zbus(property)]
    fn model_name(&self) -> String {
        self.text("ModelName")
    }

    #[zbus(property)]
    fn ready(&self) -> bool {
        self.0.now().assistant.get("Ready").is_some_and(|v| v == true)
    }

    #[zbus(property)]
    fn configured(&self) -> bool {
        self.0.now().assistant.get("Configured").is_some_and(|v| v == true)
    }

    #[zbus(property)]
    fn steps(&self) -> i32 {
        0
    }
}

impl Session {
    fn text(&self, name: &str) -> String {
        self.0.now().assistant.get(name).and_then(Value::as_str).unwrap_or_default().to_owned()
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}
