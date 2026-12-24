//! haled and hale-session on the session bus, with nothing behind them: to look at the window without a
//! Hale around it.
//!
//!     DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS hale-center & cargo run --example fake-hale
//!
//! Whatever needs approval is approved six seconds after the approval screen would have opened, and a
//! download takes eighteen: long enough to look at both, or to take a picture on a busy machine.

#[path = "../tests/fake/mod.rs"]
mod fake;
#[path = "../tests/world/mod.rs"]
mod world;

use fake::{SESSION, SYSTEM, Shared, State, now, signal};
use serde_json::{Value, json};
use std::{thread::sleep, time::Duration};

const TOTAL: u64 = 1_240_000_000;

fn main() {
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("there is no session bus");
    let shift = now() - world::NOW;
    let mut events: Vec<Value> = world::evening().iter().map(|e| serde_json::from_str(e).unwrap()).collect();
    for e in &mut events {
        e["time"] = (e["time"].as_i64().unwrap() + shift).into();
    }
    events[1]["reason"] = "wifi sürekli kopuyor, bak bakalım".into();
    let (own, events) = events.into_iter().partition(|e| ["7", "4", "3"].contains(&e["id"].as_str().unwrap()));
    let assistant = [
        ("State", json!("idle")),
        ("Word", json!("Hazır")),
        ("Ready", json!(true)),
        ("Configured", json!(true)),
        ("Mood", json!(std::env::var("FAKE_MOOD").unwrap_or_else(|_| "night".into()))),
        ("ModelKind", json!("free")),
        ("ModelName", json!("Llama 3.3 70B")),
    ];
    let shared = Shared::new(State {
        mode: "hybrid".into(),
        events,
        own,
        images: serde_json::from_str(&world::versions("")).unwrap(),
        newer: Some(json!({"version": "0.3", "time": "2026-12-24T17:30:00Z", "digest": "sha256:aa"})),
        rules: serde_json::from_str(world::RULES).ok(),
        grants: serde_json::from_str(world::GRANTS).ok(),
        thinking: 1,
        slow: true,
        assistant: assistant.into_iter().collect(),
        ..State::default()
    });
    let system = shared.system(&address);
    let session = shared.session(&address);
    println!("ready");
    loop {
        sleep(Duration::from_millis(100));
        let calls = shared.calls();
        for call in &calls {
            println!("{call}");
        }
        if calls.iter().any(|c| c.contains("bootc_upgrade")) {
            sleep(Duration::from_secs(3));
            shared.planned();
            for name in ["PendingChanged", "EventsChanged"] {
                signal(&system, SYSTEM, name);
            }
        }
        if !calls.iter().any(|c| c == "ShowApproval") {
            continue;
        }
        sleep(Duration::from_secs(6));
        let Some(action) = approved(&shared) else { continue };
        for name in ["PendingChanged", "EventsChanged"] {
            signal(&system, SYSTEM, name);
        }
        if action == "bootc_upgrade" {
            for i in 1..20u64 {
                sleep(Duration::from_millis(900));
                let bytes = TOTAL / 20 * i;
                shared.now().events[0]["progress"] = json!({"part": i as f64 / 20.0, "bytes": bytes, "total": TOTAL, "rate": 69_000_000, "eta": (20 - i) * 9 / 10});
                signal(&system, SYSTEM, "EventsChanged");
            }
        }
        done(&shared, &action);
        println!("{}", if action == "bootc_upgrade" { "downloaded" } else { "done" });
        for name in ["EventsChanged", "ModeChanged"] {
            signal(&system, SYSTEM, name);
        }
        signal(&session, SESSION, "FlowChanged");
    }
}

/// The person approves what waits.
fn approved(shared: &Shared) -> Option<String> {
    let mut s = shared.now();
    let id = s.pending.pop()?["id"].clone();
    let event = s.events.iter_mut().find(|e| e["id"] == id)?;
    event["state"] = "running".into();
    if event["action"] == "bootc_upgrade" {
        event["title"] = json!({"tr": "Yeni sürüm indiriliyor", "en": "Downloading the new version"});
    }
    Some(event["action"].as_str()?.to_owned())
}

fn done(shared: &Shared, action: &str) {
    let mut s = shared.now();
    let newer = s.newer.take();
    let event = &mut s.events[0];
    (event["state"], event["undo"], event["progress"]) = ("done".into(), "yes".into(), Value::Null);
    match action {
        "bootc_upgrade" => {
            event["title"] = json!({"tr": "Yeni sürüm indirildi", "en": "The new version was downloaded"});
            if let (Some(newer), Some(images)) = (newer, s.images.as_object_mut()) {
                images.remove("available");
                images.insert("next".into(), newer);
            }
        }
        "bootc_rollback" => s.images["goes_back"] = true.into(),
        "mode" => s.mode = "autonomous".into(),
        _ => {}
    }
}
