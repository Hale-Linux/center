//! The real haled and hale-session, on a bus of their own: `make real` runs this, see `real/run.sh`.
//! `HALE_CORE` names a checkout of core where `make build` has run. Without it there is nothing to do
//! here. haled keeps its files in a folder of the test, and what it changes is played.

mod fake;
mod world;

use fake::line::{Daemon, Side};
use hale_center::{
    app::{Center, Page},
    bus::{Heard, Service},
    model::{Mode, State, Status, Trouble, Updates, Verdict},
    work::{Ask, Computer, Deed, Source, Told},
};
use hale_ui::{Code, Options, headless::Stage};
use std::{
    fs,
    os::{
        fd::OwnedFd,
        unix::{fs::MetadataExt, net::UnixListener},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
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

/// Where the played bootc keeps what has happened, and where the played approval screen listens.
const PLAYED: &str = "/run/pretended";

/// Starts one of the services on this bus, with the socket for the approval screen as systemd hands it
/// over: as the third file.
fn run(core: &Path, bus: &Daemon, name: &str, args: &[&str], screens: Option<UnixListener>) -> Running {
    let mut program = Command::new("sh");
    if let Some(socket) = screens {
        let hand_over = "exec env LISTEN_PID=$$ LISTEN_FDS=1 LISTEN_FDNAMES=screens \"$0\" \"$@\" 3<&0 </dev/null";
        program.args(["-c", hand_over]).stdin(Stdio::from(OwnedFd::from(socket)));
    } else {
        program.args(["-c", "exec \"$0\" \"$@\""]);
    }
    program.arg(core.join("build").join(name)).args(args).env("LANG", "tr_TR.UTF-8");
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
    let screens = UnixListener::bind(Path::new(PLAYED).join("approve.sock")).unwrap();
    let haled = run(core, &bus, "haled", &["-root", root.to_str().unwrap(), "-idle", "0"], Some(screens));
    let session = run(core, &bus, "hale-session", &[], None);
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
    wait(stage, text, true);
}

#[track_caller]
fn until_gone(stage: &mut Stage<Center>, text: &str) {
    wait(stage, text, false);
}

#[track_caller]
fn wait(stage: &mut Stage<Center>, text: &str, comes: bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while stage.words().iter().any(|w| w.contains(text)) != comes {
        let never = if comes { "comes" } else { "goes" };
        assert!(Instant::now() < end, "{text:?} never {never}: {:#?}", stage.words());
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
    let Told::Images(Ok(images)) = side.ask(Ask::Images) else { panic!("no versions") };
    assert_eq!((&*images.running.version, images.available), ("0.2", None));
}

/// The rules are those of the person who asks.
fn rules_for(side: &mut Side, administers: bool) {
    let Told::Rules(Ok(rules)) = side.ask(Ask::Rules) else { panic!("no rules") };
    assert_ne!(rules.updates, Updates::Unknown);
    let ways: Vec<_> = rules.kinds.iter().map(|k| k.hybrid).collect();
    assert!(ways.len() > 5 && !ways.contains(&Verdict::Other), "{rules:?}");
    assert!(ways.contains(&Verdict::Run) && ways.contains(&if administers { Verdict::Hold } else { Verdict::Refuse }));
    assert!(rules.kinds.iter().all(|k| !k.title.tr.is_empty() && !k.title.en.is_empty()));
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
    look_at_rules(&mut stage, "rules");

    side.act(Deed::Cancel(Source::System, answer.snapshot_id.clone())).unwrap();
    side.hears(Heard::Events);
    let Told::Events(Ok(events)) = side.ask(Ask::Events(200)) else { panic!("no events") };
    let refused = events.iter().find(|e| e.id == answer.snapshot_id).expect("it is written down");
    assert_eq!(refused.state, State::Refused);
    let Told::Flow(Source::Session, Ok(flow)) = side.ask(Ask::Flow(50)) else { panic!("no flow") };
    assert!(flow.iter().any(|e| e.id == answer.snapshot_id), "the session knows what haled did");
    until_gone(&mut stage, &pending[0].title.tr);
    assert!(stage.click("page history"));
    until(&mut stage, &refused.title.tr);
    keep(&mut stage, "history");
}

/// The whole way of a new version, and what can be done with it. The approval screen is played by
/// somebody who agrees as soon as it opens, so every approval here means that this program opened it.
fn the_way_of_an_update(core: &Core) {
    let mut stage = window(&core.bus, Page::Updates);
    until(&mut stage, "Bilinen yeni sürüm yok.");
    assert!(stage.click("action"));
    until(&mut stage, "Yeni sürüm aranıyor.");
    until(&mut stage, "Yeni bir sürüm var.");
    // Memo is locked, and the lock holds up everybody. The page leads to it.
    assert!(stage.click("action"));
    until(&mut stage, "Kilitliyken sistem buradan da değiştirilemez.");
    keep(&mut stage, "locked");
    assert!(stage.click("unlock"));
    until(&mut stage, "Memo sisteme dokunamaz.");
    assert!(stage.click("brake"));
    until(&mut stage, "Memo sistemi değiştirmeden önce sana sorar.");
    keep(&mut stage, "unlocked");
    assert!(stage.click("page updates"));
    until(&mut stage, "Yeni bir sürüm var.");
    assert!(stage.click("action"));
    for (n, text) in [
        "Yeni sürüm aranıyor.",
        "Yeni sürüm için onayın bekleniyor.",
        "Sistem güncellemesi indiriliyor.",
        "412\u{a0}MB",
        "İndirildi, hazırlanıyor.",
        "Hale 0.3 hazır.",
    ]
    .into_iter()
    .enumerate()
    {
        until(&mut stage, text);
        stage.advance(400.0);
        keep(&mut stage, &format!("update-{}", n + 1));
    }
    // It can be called off, and the previous version can take its place.
    assert!(stage.click("call off"));
    until(&mut stage, "Yeni bir sürüm var.");
    assert!(stage.click("go back"));
    until(&mut stage, "Önceki sürüme dönülecek.");
    keep(&mut stage, "update-7");
    assert!(stage.click("page history"));
    until(&mut stage, "Önceki sürüm seçildi");
    until(&mut stage, "Geri alındı");
    keep(&mut stage, "update-8");
    // There is no firewall on this bus, and nobody who could start one.
    assert!(stage.click("page status"));
    until(&mut stage, "Güvenlik duvarı kapalı.");
    until(&mut stage, "Bilinmiyor"); // the update was called off, and nobody knows about an earlier one
    assert!(stage.click("action"));
    until(&mut stage, "Güvenlik duvarı açılamadı.");
    keep(&mut stage, "no-firewall");
}

/// The older version was started from the boot menu, and the person stays with it.
fn from_the_boot_menu(core: &Core) {
    fs::write(Path::new(PLAYED).join("menu"), "").unwrap();
    let mut stage = window(&core.bus, Page::Updates);
    until(&mut stage, "Bu bilgisayar önceki sürümle çalışıyor.");
    until(&mut stage, "Bilgisayar yeniden başlayınca Hale 0.2 yine açılır.");
    keep(&mut stage, "menu-1");
    assert!(stage.click("stay"));
    until(&mut stage, "Bu sürümde kalmak için onayın bekleniyor.");
    until(&mut stage, "Başka yeni sürüm yok.");
    keep(&mut stage, "menu-2");
    assert!(stage.click("page history"));
    until(&mut stage, "Sürüm 0.1 seçildi");
}

/// Who does not administer the computer is told so.
fn not_for_everybody(core: &Core, side: &mut Side) {
    let answer = side.act(Deed::Mode(Mode::Hybrid)).unwrap();
    assert_eq!(answer.status, Status::Denied);
    let mut stage = window(&core.bus, Page::Memo);
    until(&mut stage, "Memo sisteme dokunamaz.");
    until(&mut stage, "Yalnızca bilgisayarın yöneticisi yeniden açabilir.");
    assert!(stage.click("mode hybrid"));
    until(&mut stage, &answer.text.tr);
    keep(&mut stage, "refused");
    look_at_rules(&mut stage, "rules-refused");
    until(&mut stage, "Bu hesap bilgisayarın yöneticisi değil.");
}

/// The table is at the end of the page of Memo.
fn look_at_rules(stage: &mut Stage<Center>, name: &str) {
    until(stage, "Ses, ekran, görünüm, güç");
    (0..4).for_each(|_| stage.press(Code::PageDown));
    stage.advance(1000.0);
    keep(stage, name);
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
    assert!(uid >= 1000 && Path::new(PLAYED).is_dir(), "tests/real/run.sh has to run this");
    let administers = administers(uid);
    let mut core = start(&core, uid);
    let mut side = Side::at(&core.bus.address);
    wait_for_both(&mut side);
    a_new_computer(&mut side);
    rules_for(&mut side, administers);

    // Down at once, whoever it is.
    assert_eq!(side.act(Deed::Mode(Mode::Locked)).unwrap().status, Status::Ok);
    side.hears(Heard::Mode);
    assert!(matches!(side.ask(Ask::Mode), Told::Mode(Ok(Mode::Locked))));
    if administers {
        asked_and_withdrawn(&core, &mut side);
        the_way_of_an_update(&core);
        from_the_boot_menu(&core);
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
    let _session = run(&core, &bus, "hale-session", &["--demo", story.to_str().unwrap(), "--at", "idle"], None);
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
