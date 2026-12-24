//! The real questions over a real bus, to services that only pretend.

mod fake;
mod world;

use fake::{SESSION, SYSTEM, Shared, State, signal};
use hale_center::{
    app::{Center, Page},
    bus::{Heard, Service},
    model::{Change, Mode, Status, Trouble, Verdict},
    work::{Ask, Backend, Computer, Deed, Source, Told},
};
use hale_ui::{Mood, Options, headless::Stage};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
use zbus::{Connection, connection::Builder, interface};

/// A bus nobody else is on.
struct Daemon {
    process: Child,
    folder: PathBuf,
    address: String,
}

impl Daemon {
    fn start(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("hale-center-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let config = folder.join("bus.conf");
        let rules = format!(
            "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
             \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\"><busconfig><listen>unix:path={}/bus</listen>\
             <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/>\
             <allow own=\"*\"/></policy></busconfig>",
            folder.display()
        );
        fs::write(&config, rules).unwrap();
        let mut process = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon is needed for this test");
        let mut address = String::new();
        BufReader::new(process.stdout.as_mut().unwrap()).read_line(&mut address).unwrap();
        Self { process, folder, address: address.trim().to_owned() }
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = (self.process.kill(), self.process.wait(), fs::remove_dir_all(&self.folder));
    }
}

/// The program's side of the line, without a window.
struct Side {
    computer: Computer,
    told: mpsc::Receiver<Told>,
}

impl Side {
    fn at(address: &str) -> Self {
        let (tell, told) = mpsc::channel();
        let tell = std::sync::Mutex::new(tell);
        let mut computer = Computer::at(address, address);
        computer.begin(Arc::new(move |t| {
            let _ = tell.lock().unwrap().send(t);
        }));
        Self { computer, told }
    }

    /// The answer; what was said by the way is dropped.
    fn ask(&mut self, ask: Ask) -> Told {
        self.computer.ask(ask);
        self.next(|t| !matches!(t, Told::Heard(_)))
    }

    #[track_caller]
    fn act(&mut self, deed: Deed) -> Result<hale_center::model::Answer, Trouble> {
        let Told::Did(7, answer) = self.ask(Ask::Do(7, deed)) else { panic!("another answer") };
        answer
    }

    #[track_caller]
    fn next(&self, wanted: impl Fn(&Told) -> bool) -> Told {
        let end = Instant::now() + Duration::from_secs(15);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let told = self.told.recv_timeout(left).expect("nobody says anything");
            if wanted(&told) {
                return told;
            }
        }
    }

    #[track_caller]
    fn hears(&self, wanted: Heard) {
        self.next(|t| matches!(t, Told::Heard(h) if *h == wanted));
    }
}

fn usual() -> Shared {
    let event = |id: &str, ago: i64, actor: &str, state: &str| {
        json!({"id": id, "time": fake::now() - ago, "actor": actor, "tool": "sys_systemd_manage", "action": "restart",
               "title": {"tr": "Bluetooth yeniden başlatıldı", "en": "Bluetooth restarted"},
               "detail": {"tr": "", "en": ""}, "state": state, "undo": "yes", "reason": ""})
    };
    let assistant = [
        ("State", json!("idle")),
        ("Word", json!("Hazır")),
        ("Ready", json!(true)),
        ("Configured", json!(true)),
        ("Mood", json!("day")),
        ("ModelKind", json!("local")),
        ("ModelName", json!("Qwen3 8B")),
    ];
    Shared::new(State {
        mode: "hybrid".into(),
        events: vec![event("2", 60_000, "memo", "done"), event("1", 120_000, "user", "done")],
        own: vec![event("own", 90_000, "memo", "failed")],
        images: json!({"running": {"version": "0.2", "time": "2026-12-23T18:04:11Z", "digest": "sha256:aa"}}),
        newer: Some(json!({"version": "0.3", "time": "2026-12-24T18:04:11Z", "digest": "sha256:bb"})),
        rules: Some(json!({"updates": "auto", "kinds": [{"title": {"tr": "Servisler", "en": "Services"},
                           "locked": "refuse", "hybrid": "hold", "autonomous": "run"}]})),
        can_check: true,
        assistant: assistant.into_iter().collect(),
        ..State::default()
    })
}

#[test]
fn everything_is_read_from_the_services() {
    let bus = Daemon::start("read");
    let shared = usual();
    let _services = (shared.system(&bus.address), shared.session(&bus.address));
    let mut side = Side::at(&bus.address);
    assert!(matches!(side.ask(Ask::Mode), Told::Mode(Ok(Mode::Hybrid))));
    let Told::Rules(Ok(rules)) = side.ask(Ask::Rules) else { panic!("no rules") };
    assert_eq!(rules.kinds[0].verdict(Mode::Hybrid), Verdict::Hold);
    let Told::Images(Ok(images)) = side.ask(Ask::Images) else { panic!("no versions") };
    assert_eq!(images.running.version, "0.2");
    let Told::Events(Ok(events)) = side.ask(Ask::Events(1)) else { panic!("no events") };
    assert_eq!(events.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["2"]);
    let Told::Flow(Source::Session, Ok(flow)) = side.ask(Ask::Flow(10)) else { panic!("no flow") };
    assert_eq!(flow.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["2", "own", "1"]);
    assert!(matches!(side.ask(Ask::Pending), Told::Pending(Ok(p)) if p.is_empty()));
    assert!(matches!(side.ask(Ask::Firewall), Told::Firewall(Ok(false))));
    let Told::Assistant(Ok(a)) = side.ask(Ask::Assistant) else { panic!("no assistant") };
    assert!(a.ready && a.configured);
    assert_eq!((a.mood, a.model_kind.as_str(), a.model_name.as_str()), (Some(Mood::Day), "local", "Qwen3 8B"));
}

#[test]
fn what_the_services_say_by_themselves_is_heard() {
    let bus = Daemon::start("hear");
    let shared = usual();
    let mut side = Side::at(&bus.address);
    // Nothing is there yet, which is said at once.
    assert!(matches!(side.ask(Ask::Mode), Told::Mode(Err(Trouble::Missing))));
    assert!(matches!(side.ask(Ask::Assistant), Told::Assistant(Err(Trouble::Missing))));
    let system = shared.system(&bus.address);
    side.hears(Heard::Owner(Service::System, true));
    for (name, heard) in
        [("EventsChanged", Heard::Events), ("ModeChanged", Heard::Mode), ("PendingChanged", Heard::Pending)]
    {
        signal(&system, SYSTEM, name);
        side.hears(heard);
    }
    let session = shared.session(&bus.address);
    side.hears(Heard::Owner(Service::Session, true));
    signal(&session, SESSION, "FlowChanged");
    side.hears(Heard::Flow);
    fake::properties(&session, &[("State", json!("working")), ("Steps", json!(4))]);
    side.hears(Heard::Assistant(vec![Change::State("working".into())]));
    let firewall =
        zbus::block_on(Builder::address(&*bus.address).name("org.fedoraproject.FirewallD1").build()).unwrap();
    side.hears(Heard::Owner(Service::Firewall, true));
    drop(firewall);
    side.hears(Heard::Owner(Service::Firewall, false));
}

#[test]
fn a_request_is_followed_until_there_is_something_to_say() {
    let bus = Daemon::start("follow");
    let shared = usual();
    shared.now().planning = 2;
    let _system = shared.system(&bus.address);
    let mut side = Side::at(&bus.address);
    let answer = side.act(Deed::Upgrade).unwrap();
    assert_eq!(answer.status, Status::PendingApproval, "`running` with nothing written down is no answer");
    assert_eq!(shared.calls().len(), 3);
    let Told::Pending(Ok(pending)) = side.ask(Ask::Pending) else { panic!("nothing waits") };
    assert_eq!(pending[0].id, answer.snapshot_id);
    side.act(Deed::Cancel(Source::System, answer.snapshot_id.clone())).unwrap();
    assert_eq!(shared.calls(), [format!("Cancel {}", answer.snapshot_id)]);
}

#[test]
fn looking_for_a_version_downloads_nothing_where_that_is_possible() {
    let bus = Daemon::start("look");
    let shared = usual();
    let _system = shared.system(&bus.address);
    let mut side = Side::at(&bus.address);
    assert_eq!(side.act(Deed::Look).unwrap().status, Status::Ok);
    assert_eq!(shared.calls(), ["sys_package_env.bootc_check"]);
    // An older haled knows only the whole way.
    shared.now().can_check = false;
    assert_eq!(side.act(Deed::Look).unwrap().status, Status::PendingApproval);
    assert_eq!(shared.calls(), ["sys_package_env.bootc_check", "sys_package_env.bootc_upgrade"]);
}

#[test]
fn every_deed_reaches_the_right_service() {
    let bus = Daemon::start("deeds");
    let shared = usual();
    let _services = (shared.system(&bus.address), shared.session(&bus.address));
    let mut side = Side::at(&bus.address);
    let id = || "2".to_owned();
    for (deed, call) in [
        (Deed::Protect, "sys_systemd_manage.start {\"unit\":\"firewalld.service\"}"),
        (Deed::Undo(Source::System, id()), "Undo 2"),
        (Deed::Undo(Source::Session, id()), "session Undo 2"),
        (Deed::Retry(Source::System, id()), "Retry 2"),
        (Deed::Retry(Source::Session, id()), "session Retry 2"),
        (Deed::Cancel(Source::Session, id()), "session Cancel 2"),
        (Deed::Mode(Mode::Locked), "SetMode locked"),
        (Deed::Stop, "Lockdown"),
        (Deed::ShowApproval, "ShowApproval"),
        (Deed::OpenAssistant, "OpenAssistant"),
    ] {
        side.act(deed.clone()).unwrap_or_else(|e| panic!("{deed:?}: {e:?}"));
        assert_eq!(shared.calls(), [call]);
    }
    assert!(matches!(side.act(Deed::Undo(Source::System, "99".into())), Err(Trouble::Gone)));
}

#[test]
fn errors_have_a_meaning() {
    let bus = Daemon::start("errors");
    let shared = usual();
    shared.now().rules = None;
    let _system = shared.system(&bus.address);
    let mut side = Side::at(&bus.address);
    assert!(matches!(side.ask(Ask::Rules), Told::Rules(Err(Trouble::Unknown))), "an older haled has no such method");
    shared.now().trouble = Some("NotAllowed");
    assert!(matches!(side.ask(Ask::Mode), Told::Mode(Err(Trouble::Away))));
    shared.now().trouble = Some("disk");
    assert!(matches!(side.ask(Ask::Events(5)), Told::Events(Err(Trouble::Failed(why))) if why == "disk"));
    // Without the session the history still comes from haled.
    shared.now().trouble = None;
    assert!(matches!(side.ask(Ask::Flow(5)), Told::Flow(Source::System, Ok(all)) if all.len() == 2));
    // Without a bus nothing hangs either.
    let mut alone = Side::at("unix:path=/nonexistent/bus");
    let begin = Instant::now();
    assert!(matches!(alone.ask(Ask::Mode), Told::Mode(Err(Trouble::Missing))));
    assert!(matches!(alone.act(Deed::Restart), Err(Trouble::Missing)));
    assert!(begin.elapsed() < Duration::from_secs(2));
}

struct Prompt(mpsc::Sender<String>);

#[interface(name = "org.kde.LogoutPrompt")]
impl Prompt {
    #[zbus(name = "promptReboot")]
    fn prompt_reboot(&self) {
        self.0.send("prompt".into()).unwrap();
    }
}

struct Login(mpsc::Sender<String>);

#[interface(name = "org.freedesktop.login1.Manager")]
impl Login {
    fn reboot(&self, interactive: bool) {
        self.0.send(format!("reboot {interactive}")).unwrap();
    }
}

struct Files(mpsc::Sender<String>);

#[interface(name = "org.freedesktop.FileManager1")]
impl Files {
    fn show_items(&self, items: Vec<String>, _startup: &str) {
        self.0.send(items.join(" ")).unwrap();
    }
}

#[test]
fn the_desktop_asks_before_a_restart_and_shows_files() {
    let bus = Daemon::start("desktop");
    let (tell, told) = mpsc::channel();
    let serve = |name: &str, add: &dyn Fn(Builder<'static>) -> Builder<'static>| -> Connection {
        zbus::block_on(add(Builder::address(&*bus.address)).name(name.to_owned()).build()).unwrap()
    };
    let to = tell.clone();
    let _login = serve("org.freedesktop.login1", &move |b| b.serve_at("/org/freedesktop/login1", Login(to.clone())));
    let mut side = Side::at(&bus.address);
    side.act(Deed::Restart).unwrap();
    assert_eq!(told.recv().unwrap(), "reboot true", "without Plasma the system is asked");
    let to = tell.clone();
    let _prompt = serve("org.kde.LogoutPrompt", &move |b| b.serve_at("/LogoutPrompt", Prompt(to.clone())));
    side.act(Deed::Restart).unwrap();
    assert_eq!(told.recv().unwrap(), "prompt");
    let to = tell.clone();
    let _files =
        serve("org.freedesktop.FileManager1", &move |b| b.serve_at("/org/freedesktop/FileManager1", Files(to.clone())));
    side.act(Deed::ShowFile("/home/deniz/Belgeler/Hale raporu 1.txt".into())).unwrap();
    assert_eq!(told.recv().unwrap(), "file:///home/deniz/Belgeler/Hale%20raporu%201.txt");
}

/// The window and the bus together, in real time.
#[test]
fn the_window_follows_an_update_over_the_bus() {
    let bus = Daemon::start("window");
    let shared = usual();
    let system = shared.system(&bus.address);
    let _session = shared.session(&bus.address);
    let app = Center::new(Box::new(Computer::at(&bus.address, &bus.address)), Page::Updates);
    let mut stage = Stage::new(app, 1000, 720, 1.0, Options::default());
    let until = |stage: &mut Stage<Center>, text: &str| {
        let end = Instant::now() + Duration::from_secs(10);
        while !stage.words().iter().any(|w| w.contains(text)) {
            assert!(Instant::now() < end, "{text:?} never comes: {:#?}", stage.words());
            thread::sleep(Duration::from_millis(10));
            stage.advance(10.0);
        }
    };
    until(&mut stage, "Bilinen yeni sürüm yok.");
    assert!(stage.click("action"));
    until(&mut stage, "Hale 0.3");
    until(&mut stage, "Yeni bir sürüm var.");
    assert!(stage.click("action"));
    until(&mut stage, "Yeni sürüm için onayın bekleniyor.");
    let set = |state: &str, more: &[(&str, Value)]| {
        let mut s = shared.now();
        s.pending.clear();
        s.events[0]["state"] = state.into();
        for (k, v) in more {
            s.events[0][*k] = v.clone();
        }
    };
    set("running", &[("progress", json!({"part": 0.42, "bytes": 180_000_000, "total": 412_000_000}))]);
    signal(&system, SYSTEM, "PendingChanged");
    signal(&system, SYSTEM, "EventsChanged");
    until(&mut stage, "Yeni sürüm indiriliyor.");
    until(&mut stage, "%42");
    set("done", &[("undo", json!("yes"))]);
    shared.now().images["next"] = json!({"version": "0.3", "time": "2026-12-24T18:04:11Z", "digest": "sha256:bb"});
    signal(&system, SYSTEM, "EventsChanged");
    until(&mut stage, "Hale 0.3 hazır.");
    assert_eq!(shared.calls().iter().filter(|c| *c == "ShowApproval").count(), 1, "it opens once, by itself");
}
