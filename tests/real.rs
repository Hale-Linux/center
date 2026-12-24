//! The real haled and hale-session, on a bus of their own: `HALE_CORE` names a checkout of core where
//! `make build` has run. Without it there is nothing to do here. Only what is harmless is asked for,
//! and haled keeps its files in a folder of the test. A person has to run it, not root: haled listens
//! to nobody else.

mod fake;
mod world;

use fake::line::{Daemon, Side};
use hale_center::{
    app::{Center, Page},
    bus::{Heard, Service},
    model::{Mode, State, Status, Trouble},
    work::{Ask, Computer, Deed, Source, Told},
};
use hale_ui::{Options, headless::Stage};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
use zbus::{Connection, connection::Builder, interface, wire::OwnedObjectPath};

/// Whoever runs the test sits at the computer.
struct Logins(u32);

#[interface(name = "org.freedesktop.login1.Manager")]
impl Logins {
    fn list_sessions(&self) -> Vec<(String, u32, String, String, OwnedObjectPath)> {
        let path = OwnedObjectPath::try_from("/org/freedesktop/login1/session/_31").unwrap();
        vec![("1".into(), self.0, "deniz".into(), "seat0".into(), path)]
    }
}

struct Login;

#[interface(name = "org.freedesktop.login1.Session")]
impl Login {
    #[zbus(property)]
    fn class(&self) -> &str {
        "user"
    }

    #[zbus(property)]
    fn state(&self) -> &str {
        "active"
    }

    #[zbus(property)]
    fn active(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn remote(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn locked_hint(&self) -> bool {
        false
    }
}

/// A program that ends with the test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = (self.0.kill(), self.0.wait());
    }
}

/// Starts one of the services on this bus.
fn run(core: &Path, bus: &Daemon, name: &str, args: &[&str]) -> Running {
    let mut program = Command::new(core.join("build").join(name));
    program.args(args).env("LANG", "tr_TR.UTF-8");
    for (name, folder) in [("HOME", "home"), ("XDG_RUNTIME_DIR", "run")] {
        program.env(name, bus.sub_folder(folder));
    }
    for name in ["DBUS_SYSTEM_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS"] {
        program.env(name, &bus.address);
    }
    Running(program.spawn().unwrap())
}

struct Core {
    haled: Running,
    _session: Running,
    _logins: Connection,
    bus: Daemon,
}

fn start(core: &Path, uid: u32) -> Core {
    let bus = Daemon::start("real");
    let logins = Builder::address(&*bus.address)
        .name("org.freedesktop.login1")
        .serve_at("/org/freedesktop/login1", Logins(uid))
        .serve_at("/org/freedesktop/login1/session/_31", Login);
    let logins = zbus::block_on(logins.build()).unwrap();
    bus.sub_folder("root/var/lib/hale");
    let policy = bus.sub_folder("root/usr/share/hale").join("policy.json");
    fs::copy(core.join("data/share/policy.json"), policy).unwrap();
    let root = bus.sub_folder("root");
    let haled = run(core, &bus, "haled", &["-root", root.to_str().unwrap(), "-idle", "0"]);
    let session = run(core, &bus, "hale-session", &[]);
    Core { haled, _session: session, _logins: logins, bus }
}

/// Asks until both are there.
fn wait_for_both(side: &mut Side) {
    let end = Instant::now() + Duration::from_secs(20);
    while !matches!((side.ask(Ask::Mode), side.ask(Ask::Assistant)), (Told::Mode(Ok(_)), Told::Assistant(Ok(_)))) {
        assert!(Instant::now() < end, "the services do not start");
        thread::sleep(Duration::from_millis(100));
    }
}

/// Whether this person administers the computer: a member of wheel. haled reads the same files.
fn administers(uid: u32) -> bool {
    let fields = |file: &str| -> Vec<Vec<String>> {
        let text = fs::read_to_string(file).unwrap();
        text.lines().map(|line| line.split(':').map(str::to_owned).collect()).collect()
    };
    let name =
        fields("/etc/passwd").into_iter().find(|f| f[2] == uid.to_string()).expect("a real person").swap_remove(0);
    fields("/etc/group").iter().any(|f| f[0] == "wheel" && f[3].split(',').any(|who| who == name))
}

/// The window of the program, connected to the services on this bus.
fn window(bus: &Daemon, page: Page) -> Stage<Center> {
    let app = Center::new(Box::new(Computer::at(&bus.address, &bus.address)), page);
    Stage::new(app, 1000, 720, 1.0, Options::default())
}

#[track_caller]
fn until(stage: &mut Stage<Center>, text: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    while !stage.words().iter().any(|w| w.contains(text)) {
        assert!(Instant::now() < end, "{text:?} never comes: {:#?}", stage.words());
        thread::sleep(Duration::from_millis(10));
        stage.advance(10.0);
    }
}

/// Keeps a picture if somebody wants to look at it.
fn keep(stage: &mut Stage<Center>, name: &str) {
    if let Ok(folder) = std::env::var("HALE_CENTER_OUT") {
        stage.save(format!("{folder}/real/{name}.png")).unwrap();
    }
}

/// A new computer: nothing has been done, nothing waits, Memo is not set up.
fn a_new_computer(side: &mut Side) {
    assert!(matches!(side.ask(Ask::Mode), Told::Mode(Ok(Mode::Hybrid))));
    assert!(matches!(side.ask(Ask::Events(200)), Told::Events(Ok(all)) if all.is_empty()));
    assert!(matches!(side.ask(Ask::Pending), Told::Pending(Ok(all)) if all.is_empty()));
    assert!(matches!(side.ask(Ask::Flow(50)), Told::Flow(Source::Session, Ok(all)) if all.is_empty()));
    let Told::Assistant(Ok(assistant)) = side.ask(Ask::Assistant) else { panic!("no assistant") };
    assert!(!assistant.configured && !assistant.word.is_empty(), "{assistant:?}");
    // This haled has rules to show, or it is too old for that; anything else would be a misunderstanding.
    match side.ask(Ask::Rules) {
        Told::Rules(Ok(rules)) => assert!(!rules.kinds.is_empty()),
        Told::Rules(Err(why)) => assert_eq!(why, Trouble::Unknown),
        other => panic!("{other:?}"),
    }
    // There is no bootc here, or it does not answer to an ordinary person. haled says so in words.
    match side.ask(Ask::Images) {
        Told::Images(Err(Trouble::Said(why))) => assert!(!why.tr.is_empty() && !why.en.is_empty()),
        Told::Images(Ok(_)) => {}
        other => panic!("{other:?}"),
    }
}

/// Up only with the approval of the person. It is asked for, seen in the window, and withdrawn.
fn asked_and_withdrawn(core: &Core, side: &mut Side) {
    let answer = side.act(Deed::Mode(Mode::Hybrid)).unwrap();
    assert_eq!(answer.status, Status::PendingApproval, "{answer:?}");
    side.hears(Heard::Pending);
    let Told::Pending(Ok(pending)) = side.ask(Ask::Pending) else { panic!("nothing waits") };
    assert_eq!((pending.len(), &pending[0].id), (1, &answer.snapshot_id));
    assert!(!pending[0].title.tr.is_empty() && !pending[0].title.en.is_empty());

    let mut stage = window(&core.bus, Page::Memo);
    until(&mut stage, "Memo sisteme dokunamaz.");
    until(&mut stage, "Henüz kurulmadı");
    until(&mut stage, &pending[0].title.tr);
    keep(&mut stage, "waiting");

    side.act(Deed::Cancel(Source::System, answer.snapshot_id.clone())).unwrap();
    side.hears(Heard::Events);
    let Told::Events(Ok(events)) = side.ask(Ask::Events(200)) else { panic!("no events") };
    let refused = events.iter().find(|e| e.id == answer.snapshot_id).expect("it is written down");
    assert_eq!(refused.state, State::Refused);
    let Told::Flow(Source::Session, Ok(flow)) = side.ask(Ask::Flow(50)) else { panic!("no flow") };
    assert!(flow.iter().any(|e| e.id == answer.snapshot_id), "the session knows what haled did");
    until(&mut stage, "Hazır");
    assert!(stage.click("page history"));
    until(&mut stage, &refused.title.tr);
    keep(&mut stage, "history");
}

/// Who does not administer the computer is told so.
fn not_for_everybody(core: &Core, side: &mut Side) {
    let answer = side.act(Deed::Mode(Mode::Hybrid)).unwrap();
    assert_eq!(answer.status, Status::Denied);
    let mut stage = window(&core.bus, Page::Memo);
    until(&mut stage, "Memo sisteme dokunamaz.");
    assert!(stage.click("mode hybrid"));
    until(&mut stage, &answer.text.tr);
    keep(&mut stage, "refused");
}

/// Where core is, if somebody says so.
fn core_folder() -> Option<PathBuf> {
    let folder = std::env::var_os("HALE_CORE").map(PathBuf::from);
    if folder.is_none() {
        println!("HALE_CORE is not set, nothing to do");
    }
    folder
}

#[test]
fn the_real_services_and_this_program_understand_each_other() {
    let Some(core) = core_folder() else { return };
    let uid = fs::metadata("/proc/self").unwrap().uid();
    assert!(uid >= 1000, "a person has to run this test");
    let mut core = start(&core, uid);
    let mut side = Side::at(&core.bus.address);
    wait_for_both(&mut side);
    a_new_computer(&mut side);

    // Down at once, whoever it is.
    assert_eq!(side.act(Deed::Mode(Mode::Locked)).unwrap().status, Status::Ok);
    side.hears(Heard::Mode);
    assert!(matches!(side.ask(Ask::Mode), Told::Mode(Ok(Mode::Locked))));
    if administers(uid) {
        asked_and_withdrawn(&core, &mut side);
    } else {
        not_for_everybody(&core, &mut side);
    }
    assert!(side.act(Deed::Stop).is_ok(), "the brake works whatever is going on");
    assert!(matches!(side.act(Deed::Undo(Source::System, "nothing".into())), Err(Trouble::Gone)));

    // It goes away, which is told at once.
    core.haled.0.kill().unwrap();
    side.hears(Heard::Owner(Service::System, false));
    assert!(matches!(side.ask(Ask::Mode), Told::Mode(Err(Trouble::Missing))));
}

/// The session service plays the evening of the drafts; there is no haled.
#[test]
fn the_history_of_a_session_without_haled() {
    let Some(core) = core_folder() else { return };
    let bus = Daemon::start("story");
    let story = core.join("demo/story.json");
    let _session = run(&core, &bus, "hale-session", &["--demo", story.to_str().unwrap(), "--at", "idle"]);
    let mut side = Side::at(&bus.address);
    let end = Instant::now() + Duration::from_secs(20);
    let flow = loop {
        if let Told::Flow(Source::Session, Ok(flow)) = side.ask(Ask::Flow(50)) {
            break flow;
        }
        assert!(Instant::now() < end, "the session service does not start");
        thread::sleep(Duration::from_millis(100));
    };
    let mut stage = window(&bus, Page::History);
    for event in &flow {
        assert!(event.time > 0 && !event.title.en.is_empty());
        until(&mut stage, &event.title.tr);
    }
    keep(&mut stage, "story");
    assert!(stage.click("page status"));
    until(&mut stage, "Hazır");
    keep(&mut stage, "story-status");
}
