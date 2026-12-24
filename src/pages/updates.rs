//! Güncellemeler: the versions of the system on this computer, and how to get from one to another.

use crate::{
    app::{Center, Job, Msg, Step, parts},
    model::{Actor, Event, Image, Images, Known, State, Trouble, Undo, Updates},
    time,
    work::{Deed, Source},
};
use hale_ui::{Words, prelude::*};

/// Where the computer is on its way to another version.
#[derive(Clone, Debug, PartialEq)]
pub enum Situation {
    /// Nobody has answered yet.
    Asking,
    /// Nobody can tell.
    Unknown(Trouble),
    /// A new version is being looked for.
    Looking,
    /// The person has to allow it.
    Waiting(Way),
    /// It is being done, as haled tells it.
    Busy(Box<Event>),
    /// The previous version is being put in place, more is not known yet.
    Returning,
    /// The version that runs is being kept, more is not known yet.
    Staying,
    /// This version starts with the next restart.
    Ready(Words),
    /// The older version was started from the boot menu. This newer one starts again with the next restart.
    FromMenu(Words),
    /// The previous version starts with the next restart.
    GoesBack(Words),
    /// The last new version could not be brought in, and why.
    Failed(Words),
    /// There is a new version.
    Available(Words),
    /// There is none, as far as is known.
    Fine,
}

/// Forward or back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// To a newer version.
    Up,
    /// To the previous one.
    Back,
    /// Nowhere: the one that runs is kept, whatever was to start next.
    Stay,
}

fn way(job: &Job) -> Way {
    match job.deed {
        Deed::GoBack => Way::Back,
        Deed::Stay => Way::Stay,
        _ => Way::Up,
    }
}

/// The same for something that was asked for somewhere else, or that takes something back.
fn way_of(app: &Center, e: &Event) -> Way {
    let calls_off = |i: &Images| i.goes_back || i.returns || i.next.is_some() && e.action == "bootc_undo_upgrade";
    match app.images.get() {
        _ if e.is_upgrade() => Way::Up,
        Some(i) if calls_off(i) => Way::Stay,
        _ => Way::Back,
    }
}

/// Finds out where the computer is.
pub fn situation(app: &Center) -> Situation {
    if let Some(trouble) = app.no_system() {
        return Situation::Unknown(trouble.clone());
    }
    if let Some(job) = app.image_job() {
        let event = app.events.get().and_then(|all| all.iter().find(|e| !job.event.is_empty() && e.id == job.event));
        return match (job.step, event) {
            (Step::Waiting, _) => Situation::Waiting(way(job)),
            // Also for the moment between its end and the new list of versions.
            (Step::Running | Step::Settling, Some(e)) => Situation::Busy(Box::new(e.clone())),
            _ if job.deed == Deed::GoBack => Situation::Returning,
            _ if job.deed == Deed::Stay => Situation::Staying,
            _ => Situation::Looking,
        };
    }
    if let Some(e) = app.image_work() {
        return match e.state {
            State::Waiting => Situation::Waiting(way_of(app, e)),
            _ => Situation::Busy(Box::new(e.clone())),
        };
    }
    let i = match &app.images {
        Known::Asked => return Situation::Asking,
        Known::No(trouble) => return Situation::Unknown(trouble.clone()),
        Known::Yes(i) => i,
    };
    if let Some(next) = &i.next {
        let name = name_of(next, &i.running);
        return if i.returns { Situation::FromMenu(name) } else { Situation::Ready(name) };
    }
    if let Some(previous) = i.previous.as_ref().filter(|_| i.goes_back) {
        return Situation::GoesBack(name_of(previous, &i.running));
    }
    if let Some(e) = app.failed_upgrade() {
        return Situation::Failed(e.detail.clone());
    }
    match i.newer() {
        Some(new) => Situation::Available(name_of(new, &i.running)),
        None => Situation::Fine,
    }
}

/// What to call a version next to the one that runs: by its number, or by its day when the number is
/// the same.
pub fn name_of(image: &Image, running: &Image) -> Words {
    match image.made() {
        Some(at) if image.version.is_empty() || image.version == running.version => {
            let day = time::date(at);
            t(format!("{} sürümü", day.tr), format!("The version of {}", day.en))
        }
        _ => {
            let label = image.label();
            t(format!("Hale {}", label.tr), format!("Hale {}", label.en))
        }
    }
}

/// The parts of the system by names that say something to a person, the ones that are seen most first.
const PARTS: [(&str, &str, &str); 14] = [
    ("memo", "Memo", "Memo"),
    ("center", "Hale Merkezi", "Hale Center"),
    ("desktop", "Masaüstü", "Desktop"),
    ("ui", "Giriş ve onay ekranı", "Login and approval screens"),
    ("design", "Tasarımlar", "Designs"),
    ("theme", "Görünüm", "Look"),
    ("brand", "Simgeler ve resimler", "Icons and pictures"),
    ("terminal", "Terminal", "Terminal"),
    ("apps", "Küçük uygulamalar", "Small apps"),
    ("guard", "Yardımcıların sınırları", "Limits for assistants"),
    ("boot", "Açılış ekranı", "Start screen"),
    ("memo-package", "Memo’nun Hale ayarları", "Memo’s settings for Hale"),
    ("core", "Sistem hizmetleri", "System services"),
    ("image", "Temel sistem", "Base system"),
];

/// What came new with the version that runs: `Memo 5.3.1, Terminal 0.2.2`.
pub fn renewed(all: &[(String, String)]) -> Words {
    let known = PARTS.iter().filter_map(|(repository, tr, en)| {
        let (_, version) = all.iter().find(|(name, _)| name == repository)?;
        Some(t(format!("{tr} {version}"), format!("{en} {version}")))
    });
    known.fold(Words::default(), parts::both)
}

/// What an older version brings back, and what it leaves alone. The approval screen says the same.
pub fn what_goes_back() -> Words {
    t(
        "Sistem programları eski sürümüne döner. Dosyaların, uygulamaların, parolan ve ayarların kalır.",
        "The system’s programs go back to their older version. Your files, apps, password and settings stay.",
    )
}

/// What there is to say when an older version was started from the boot menu and this one comes back.
pub fn from_menu(newer: &Words) -> (Words, Words) {
    (
        t("Bu bilgisayar önceki sürümle çalışıyor.", "This computer is running the previous version."),
        parts::with(
            "Bilgisayar yeniden başlayınca {} yine açılır. Sorun çıkardıysa bu sürümde kalabilirsin.",
            "{} starts again when the computer restarts. If it gave you trouble, you can stay with this version.",
            newer,
        ),
    )
}

/// Keeps the older version for good.
pub fn stay(app: &Center) -> Node<Msg> {
    let free = app.image_job().is_none() && app.image_work().is_none();
    link(t("Bu sürümde kal", "Stay with this version"), Msg::Do(Deed::Stay)).framed().id("stay").enabled(free).node()
}

/// The sentence of the page, and what there is to know about it.
fn words(app: &Center, now: &Situation) -> (Words, Words) {
    let goes_on = || {
        t(
            "Bilgisayarı kullanmaya devam edebilirsin. Bu pencereyi kapatsan da sürer.",
            "You can go on using the computer. It continues even if you close this window.",
        )
    };
    match now {
        Situation::Asking => (t("Sürümlere bakılıyor.", "Looking at the versions."), Words::default()),
        Situation::Unknown(why) => {
            (t("Sürümler şu an görünmüyor.", "The versions cannot be shown right now."), why.words())
        }
        Situation::Looking => (t("Yeni sürüm aranıyor.", "Looking for a new version."), Words::default()),
        Situation::Waiting(Way::Up) => (
            t("Yeni sürüm için onayın bekleniyor.", "The new version is waiting for your approval."),
            t(
                "Onay ekranında izin verince indirme başlar.",
                "The download starts when you allow it on the approval screen.",
            ),
        ),
        Situation::Waiting(Way::Back) => (
            t("Önceki sürüm için onayın bekleniyor.", "Going back is waiting for your approval."),
            t(
                "Onay ekranında izin verince önceki sürüm hazırlanır, yeniden başlayınca onunla açılır.",
                "When you allow it on the approval screen, the previous version starts with the next restart.",
            ),
        ),
        Situation::Waiting(Way::Stay) => (
            t("Bu sürümde kalmak için onayın bekleniyor.", "Staying with this version is waiting for your approval."),
            t(
                "Onay ekranında izin verince bilgisayar bu sürümle devam eder.",
                "When you allow it on the approval screen, the computer stays with this version.",
            ),
        ),
        // It may be looking for the version, downloading it or getting it ready.
        Situation::Busy(e) if e.is_upgrade() && e.is_open() => (parts::sentence(&e.title), goes_on()),
        Situation::Busy(e) => (parts::sentence(&e.title), Words::default()),
        Situation::Returning => {
            (t("Önceki sürüm hazırlanıyor.", "The previous version is being prepared."), Words::default())
        }
        Situation::Staying => (parts::sentence(&Deed::Stay.doing()), Words::default()),
        Situation::FromMenu(name) => from_menu(name),
        Situation::Ready(name) => (
            parts::with("{} hazır.", "{} is ready.", name),
            t(
                "Bilgisayar yeniden başlayınca yeni sürümle açılır. Dosyaların ve uygulamaların yerinde kalır.",
                "The computer will start with the new version. Your files and apps stay where they are.",
            ),
        ),
        Situation::GoesBack(_) => (
            t("Önceki sürüme dönülecek.", "The computer will go back to the previous version."),
            t(
                "Bilgisayar yeniden başlayınca sistem programları eski sürümüne döner. Dosyaların, uygulamaların, parolan ve ayarların kalır.",
                "After a restart the system’s programs are those of the older version. Your files, apps, password and settings stay.",
            ),
        ),
        Situation::Failed(why) => (t("Son güncelleme olmadı.", "The last update did not work."), why.clone()),
        Situation::Available(name) => {
            (t("Yeni bir sürüm var.", "There is a new version."), parts::with("{}.", "{}.", name))
        }
        Situation::Fine if app.images.get().is_some_and(Images::went_back) => {
            (t("Başka yeni sürüm yok.", "There is no other new version."), habit(app))
        }
        Situation::Fine if app.looked.is_some() => (t("Sistem güncel.", "The system is up to date."), habit(app)),
        Situation::Fine => (t("Bilinen yeni sürüm yok.", "No new version is known."), habit(app)),
    }
}

/// Whether new versions come by themselves.
fn habit(app: &Center) -> Words {
    match app.rules.get().map(|r| r.updates) {
        Some(Updates::Auto) => t(
            "Yeni sürümler kendiliğinden iner, bilgisayarı yeniden başlatınca devreye girer.",
            "New versions are downloaded by themselves and start with the next restart.",
        ),
        Some(Updates::Off) => {
            t("Yeni sürümler yalnızca sen isteyince iner.", "New versions are only downloaded when you ask for them.")
        }
        _ => Words::default(),
    }
}

/// Draws the page.
pub fn draw(app: &Center, env: &Env) -> Node<Msg> {
    let now = situation(app);
    let (title, more) = words(app, &now);
    let early = now == Situation::Asking && env.now < 400.0;
    if early {
        env.again_in(400.0 - env.now);
    }
    let detail = if let Situation::Busy(e) = &now { how_far(e) } else { None };
    let images = app.images.get().map(|i| versions(app, i));
    let opening = parts::opening(env, title, more).opacity(if early { 0.0 } else { 1.0 });
    parts::page([Some(opening), detail, parts::news(app), images])
}

/// How far the download is, as well as haled can tell.
fn how_far(e: &Event) -> Option<Node<Msg>> {
    let Some(p) = e.progress else {
        return (!e.detail.is_empty()).then(|| parts::lead(&e.detail));
    };
    let mut line = progress(p.part).words(&e.detail).bytes(p.bytes, p.total).rate(p.rate);
    if p.eta > 0 {
        line = line.eta(p.eta);
    }
    Some(line.max_width(parts::READABLE))
}

/// The versions on this computer, the next one first.
fn versions(app: &Center, i: &Images) -> Node<Msg> {
    let free = app.image_job().is_none() && app.image_work().is_none();
    let days: Vec<Words> = [&i.next, &Some(i.running.clone()), &i.previous]
        .iter()
        .filter_map(|x| Some(time::date(x.as_ref()?.made()?)))
        .collect();
    // Two versions of one day are told apart by the time.
    let close = (1..days.len()).any(|n| days[..n].contains(&days[n]));
    let line = |name: Words, image: &Image, more: Option<Node<Msg>>| {
        let label = image.label();
        let version = t(format!("Hale {}", label.tr), format!("Hale {}", label.en));
        let mut lines = vec![text(version).medium().lines(2).node()];
        if let Some(at) = image.made() {
            let clock = if close { time::clock(at) } else { Words::default() };
            lines.push(text(parts::both(time::date(at), clock)).size(15.0).ink(Ink::Text2).node());
        }
        let mut value = vec![column(lines).gap(2.0).width(FILL)];
        value.extend(more);
        parts::fact_with(name, value)
    };
    let mut rows = Vec::new();
    let (next, previous) = if i.goes_back { (&i.previous, &None) } else { (&i.next, &i.previous) };
    if let Some(next) = next {
        // After a start from the boot menu there is nothing to call off, but the page offers to stay.
        let undo = staged_by(app).filter(|_| free && !i.returns).map(|id| {
            link(t("Vazgeç", "Cancel"), Msg::Do(Deed::Undo(Source::System, id)))
                .framed()
                .id("call off")
                .size(15.0)
                .node()
        });
        rows.push(line(t("Sırada", "Next"), next, undo));
    }
    rows.push(line(t("Çalışan", "Running"), &i.running, None));
    let new = app.facts.as_ref().map(|f| renewed(&f.renewed)).unwrap_or_default();
    if !new.is_empty() {
        rows.push(parts::fact_with(t("Yenilenen", "Renewed"), vec![text(new).size(15.0).ink(Ink::Text2).width(FILL)]));
    }
    if let Some(previous) = previous {
        let back = (free && i.next.is_none()).then(|| {
            link(t("Bu sürüme dön", "Go back to it"), Msg::Do(Deed::GoBack)).framed().id("go back").size(15.0).node()
        });
        let hint = back.is_some().then(|| {
            // In line with the version, whose link it explains.
            let stays = || {
                t(
                    "Dosyaların, uygulamaların, parolan ve ayarların kalır.",
                    "Your files, apps, password and settings stay.",
                )
            };
            let words = if i.went_back() { stays() } else { what_goes_back() };
            let words = text(words).size(14.0).ink(Ink::Text3).width(FILL);
            row([space().width(parts::NAMES), words]).gap(20.0).width(FILL)
        });
        let own = line(t("Önceki", "Previous"), previous, back);
        rows.push(column([Some(own), hint].into_iter().flatten()).gap(8.0).width(FILL));
    }
    column(rows).gap(18.0).width(FILL).max_width(parts::READABLE)
}

/// The event that put the next version in place, if it can be taken back. What was refused, did not work or
/// found nothing is none: it left that version as it was.
fn staged_by(app: &Center) -> Option<String> {
    let did = |e: &&Event| e.is_about_image() && e.state == State::Done && (e.brought_version() || !e.is_upgrade());
    let last = app.events.get()?.iter().find(did)?;
    (last.undo == Undo::Yes).then(|| last.id.clone())
}

/// The main action, and in front of it what else can be done.
pub fn actions(app: &Center) -> Vec<Node<Msg>> {
    let restart = || action(t("Yeniden başlat", "Restart"), Msg::Do(Deed::Restart)).whole().node();
    match situation(app) {
        Situation::Asking | Situation::Unknown(Trouble::Away) => Vec::new(),
        Situation::Unknown(_) => vec![action(t("Yeniden bak", "Look again"), Msg::Refresh).whole().node()],
        Situation::Looking => {
            vec![action(t("Güncelleme ara", "Look for an update"), Msg::Do(Deed::Look)).whole().enabled(false).node()]
        }
        Situation::Waiting(_) => {
            let mut all: Vec<Node<Msg>> = stop(app, t("Vazgeç", "Cancel")).into_iter().collect();
            all.push(
                action(t("Onay ekranını aç", "Open the approval screen"), Msg::Do(Deed::ShowApproval)).whole().node(),
            );
            all
        }
        Situation::Busy(_) | Situation::Returning | Situation::Staying => {
            stop(app, t("Durdur", "Stop")).into_iter().collect()
        }
        Situation::Ready(_) | Situation::GoesBack(_) => vec![restart()],
        Situation::FromMenu(_) => vec![stay(app), restart()],
        Situation::Failed(_) => vec![action(t("Yeniden dene", "Try again"), Msg::Do(Deed::Upgrade)).whole().node()],
        Situation::Available(_) => vec![action(t("İndir", "Download"), Msg::Do(Deed::Upgrade)).whole().node()],
        Situation::Fine => {
            vec![action(t("Güncelleme ara", "Look for an update"), Msg::Do(Deed::Look)).whole().node()]
        }
    }
}

/// Stops what is going on, if the person may: not what the computer does by itself.
fn stop(app: &Center, words: Words) -> Option<Node<Msg>> {
    let e = app.image_work().filter(|e| e.actor != Actor::System)?;
    let deed = Deed::Cancel(Source::System, e.id.clone());
    let free = !app.jobs.iter().any(|j| j.deed == deed);
    let stop = link(words, Msg::Do(deed)).framed().id("stop").enabled(free).node();
    Some(stop)
}
