//! Durum: is everything fine, and if not, what is the one thing to do?

use crate::{
    app::{Center, FAR_BACK, Msg, parts},
    facts::{SecureBoot, Space},
    model::{Assistant, Images, Known, Pending, Trouble},
    pages::updates::{from_menu, name_of, stay},
    time,
    work::Deed,
};
use hale_ui::{Words, lang::bytes, prelude::*};

/// What needs the person's attention, one thing at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Attention {
    /// Nobody has answered yet.
    Asking,
    /// Nobody has answered for a while.
    Silent,
    /// The part of the system that knows is not there.
    Missing(Trouble),
    /// So many things wait for approval, and the newest of them.
    Approval(usize, Pending),
    /// So little space is left.
    DiskFull(Space),
    /// The firewall is off.
    Unprotected,
    /// A new version starts with the next restart.
    Ready(Words),
    /// The older version was started from the boot menu. This newer one starts again with the next restart.
    FromMenu(Words),
    /// The previous version starts with the next restart.
    GoesBack(Words),
    /// The last new version could not be brought in, and why.
    UpdateFailed(Words),
    /// There is a new version.
    Available(Words),
    /// Everything is fine.
    Fine,
}

/// The most urgent thing.
pub fn attention(app: &Center) -> Attention {
    if let Some(trouble) = app.no_system() {
        return Attention::Missing(trouble.clone());
    }
    if let Some([first, rest @ ..]) = app.pending.get().map(Vec::as_slice) {
        return Attention::Approval(rest.len() + 1, first.clone());
    }
    if let Some(space) = app.facts.as_ref().and_then(|f| f.disk).filter(Space::is_scarce) {
        return Attention::DiskFull(space);
    }
    if app.firewall == Known::Yes(false) {
        return Attention::Unprotected;
    }
    if app.late {
        return Attention::Silent;
    }
    if app.mode == Known::Asked || app.facts.is_none() || app.firewall == Known::Asked {
        return Attention::Asking;
    }
    about_images(app, app.images.get()).unwrap_or(Attention::Fine)
}

fn about_images(app: &Center, images: Option<&Images>) -> Option<Attention> {
    let empty = Images::default();
    let i = images.unwrap_or(&empty);
    if let Some(next) = &i.next {
        let name = name_of(next, &i.running);
        return Some(if i.returns { Attention::FromMenu(name) } else { Attention::Ready(name) });
    }
    if let Some(previous) = i.previous.as_ref().filter(|_| i.goes_back) {
        return Some(Attention::GoesBack(name_of(previous, &i.running)));
    }
    if app.image_work().is_some() || app.image_job().is_some() {
        return None;
    }
    if let Some(e) = app.failed_upgrade() {
        return Some(Attention::UpdateFailed(e.detail.clone()));
    }
    i.newer().map(|new| Attention::Available(name_of(new, &i.running)))
}

impl Attention {
    /// The sentence, and what there is to know about it.
    fn words(&self) -> (Words, Words) {
        match self {
            Attention::Asking => (t("Bilgisayarına bakılıyor.", "Looking at your computer."), Words::default()),
            Attention::Silent => (
                t("Sistem yanıt vermiyor.", "The system is not answering."),
                t(
                    "Biraz bekle. Böyle kalırsa bilgisayarı yeniden başlatmak çoğu zaman yeter.",
                    "Wait a moment. If it stays like this, restarting the computer usually helps.",
                ),
            ),
            Attention::Missing(Trouble::Away) => (Trouble::Away.words(), Words::default()),
            Attention::Missing(_) => (
                t("Sistemin bir parçası çalışmıyor.", "A part of the system is not running."),
                t(
                    "Güncellemeler, geçmiş ve Memo’nun yetkisi şu an görünmüyor. Bilgisayarı yeniden başlatmak çoğu zaman yeter.",
                    "Updates, the history and what Memo may do cannot be shown right now. Restarting the computer usually helps.",
                ),
            ),
            Attention::Approval(1, p) => {
                (t("Bir iş onayını bekliyor.", "Something is waiting for your approval."), parts::sentence(&p.title))
            }
            Attention::Approval(n, p) => (
                t(format!("{n} iş onayını bekliyor."), format!("{n} things are waiting for your approval.")),
                parts::sentence(&p.title),
            ),
            Attention::DiskFull(space) => (
                t("Disk dolmak üzere.", "The disk is almost full."),
                parts::with(
                    "Geriye {} kaldı. Çöp kutusunu boşaltmak ve kullanmadığın uygulamaları kaldırmak yer açar.",
                    "There is {} left. Emptying the trash and removing apps you do not use makes room.",
                    &bytes(space.free),
                ),
            ),
            Attention::Unprotected => (
                t("Güvenlik duvarı kapalı.", "The firewall is off."),
                t(
                    "Aynı ağdaki başka cihazlar bu bilgisayara bağlanmayı deneyebilir.",
                    "Other devices on the same network can try to connect to this computer.",
                ),
            ),
            Attention::Ready(name) => (
                parts::with("{} hazır.", "{} is ready.", name),
                t(
                    "Bilgisayar yeniden başlayınca yeni sürümle açılır. Dosyaların ve uygulamaların yerinde kalır.",
                    "The computer will start with the new version. Your files and apps stay where they are.",
                ),
            ),
            Attention::FromMenu(name) => from_menu(name),
            Attention::GoesBack(name) => (
                t("Önceki sürüme dönülecek.", "The computer will go back to the previous version."),
                parts::with(
                    "Bilgisayar yeniden başlayınca şununla açılır: {}. Dosyaların, uygulamaların, parolan ve ayarların kalır.",
                    "After a restart it will use this one: {}. Your files, apps, password and settings stay.",
                    name,
                ),
            ),
            Attention::UpdateFailed(why) => (t("Son güncelleme olmadı.", "The last update did not work."), why.clone()),
            Attention::Available(name) => (
                t("Yeni bir sürüm var.", "There is a new version."),
                parts::with(
                    "{}. İnerken bilgisayarı kullanmaya devam edebilirsin.",
                    "{}. You can go on using the computer while it is downloaded.",
                    name,
                ),
            ),
            Attention::Fine => (t("Her şey yolunda.", "Everything is fine."), Words::default()),
        }
    }

    /// Who asks for what waits. A name nobody checked is no answer, the place of the program is.
    fn asker(&self) -> Option<Words> {
        let Attention::Approval(_, Pending { asked: Some(a), .. }) = self else { return None };
        match a.stranger() {
            Some(path) => {
                Some(parts::with("Tanınmayan bir program istiyor: {}", "An unknown program asks for it: {}", &path))
            }
            None if a.who.is_empty() => None,
            None => Some(parts::with("{} istiyor.", "{} asks for it.", &same(a.who.clone()))),
        }
    }

    /// What to do about it.
    fn action(&self) -> Option<(Words, Deed)> {
        match self {
            Attention::Missing(Trouble::Away) => None,
            Attention::Missing(_) | Attention::Ready(_) | Attention::FromMenu(_) | Attention::GoesBack(_) => {
                Some((t("Yeniden başlat", "Restart"), Deed::Restart))
            }
            Attention::Approval(..) => Some((t("Onay ekranını aç", "Open the approval screen"), Deed::ShowApproval)),
            Attention::Unprotected => Some((t("Güvenlik duvarını aç", "Turn the firewall on"), Deed::Protect)),
            Attention::UpdateFailed(_) => Some((t("Yeniden dene", "Try again"), Deed::Upgrade)),
            Attention::Available(_) => Some((t("İndir", "Download"), Deed::Upgrade)),
            Attention::Asking | Attention::Silent | Attention::DiskFull(_) | Attention::Fine => None,
        }
    }
}

/// Draws the page.
pub fn draw(app: &Center, env: &Env) -> Node<Msg> {
    let now = attention(app);
    let (title, more) = now.words();
    // Most answers are there before anybody can read a word: do not flash one.
    let early = now == Attention::Asking && env.now < 400.0;
    if early {
        env.again_in(400.0 - env.now);
    }
    let opening = parts::opening(env, title, more).opacity(if early { 0.0 } else { 1.0 });
    let opening = match now.asker() {
        Some(who) => column([opening, parts::lead(who)]).gap(4.0).width(FILL),
        None => opening,
    };
    parts::page([Some(opening), parts::news(app), Some(facts(app))])
}

fn facts(app: &Center) -> Node<Msg> {
    let facts = app.facts.as_ref();
    let version = facts.map_or_else(Words::default, |f| same(f.system.clone()));
    // As long as there is hope for an answer the place stays empty.
    let open = || if app.late { parts::unknown() } else { Words::default() };
    let made = app.images.get().and_then(|i| i.running.made()).map(time::date).unwrap_or_default();
    let last = match (app.updated, &app.events, &app.images) {
        (Some(at), _, _) => time::when(at, app.now()),
        (None, Known::Asked, _) | (None, Known::Yes(_), Known::Asked) => open(),
        // Without a previous version this is the one that was installed. With one there was an update,
        // but haled does not know about it, or no longer.
        (None, Known::Yes(all), Known::Yes(i))
            if i.previous.is_none() && !i.returns && all.len() < FAR_BACK as usize =>
        {
            t("Henüz yok", "None yet")
        }
        _ => parts::unknown(),
    };
    let known = |k: &Known<bool>| match k {
        Known::Yes(on) => parts::on_off(*on),
        Known::No(_) => parts::unknown(),
        Known::Asked => open(),
    };
    let space = facts.and_then(|f| f.disk);
    let memory = facts.and_then(|f| f.memory);
    let boot = facts.map_or_else(Words::default, |f| match f.secure_boot {
        SecureBoot::On => parts::on_off(true),
        SecureBoot::Off => parts::on_off(false),
        SecureBoot::Absent => t("Bu bilgisayarda yok", "Not on this computer"),
    });
    parts::facts(vec![
        parts::fact(t("Sürüm", "Version"), parts::both(version, made)),
        parts::fact(t("Son güncelleme", "Last update"), last),
        parts::fact(t("Boş yer", "Free space"), space.map(free).unwrap_or_default()),
        parts::fact(t("Bellek", "Memory"), memory.map(used).unwrap_or_default()),
        parts::fact(t("Güvenli önyükleme", "Secure Boot"), boot),
        parts::fact(t("Güvenlik duvarı", "Firewall"), known(&app.firewall)),
        parts::fact("Memo", if app.assistant == Known::Asked { open() } else { assistant(&app.assistant) }),
    ])
}

fn free(s: Space) -> Words {
    let (free, total) = (bytes(s.free), bytes(s.total));
    t(format!("{}’ın {}’ı boş", total.tr, free.tr), format!("{} of {} free", free.en, total.en))
}

fn used(s: Space) -> Words {
    let (used, total) = (bytes(s.used()), bytes(s.total));
    t(format!("{}’ın {}’ı kullanılıyor", total.tr, used.tr), format!("{} of {} in use", used.en, total.en))
}

/// The assistant in a few words.
pub fn assistant(a: &Known<Assistant>) -> Words {
    match a {
        Known::Asked => Words::default(),
        Known::No(_) => t("Yanıt vermiyor", "Not answering"),
        Known::Yes(a) if !a.configured => t("Henüz kurulmadı", "Not set up yet"),
        Known::Yes(a) => match a.state.as_str() {
            "working" => state_word(RingState::Working),
            "waiting" => state_word(RingState::Waiting),
            "off" if a.detail.is_empty() => t("Kapalı", "Off"),
            "off" => same(a.detail.clone()),
            // When the last request did not work out, the next one still may.
            _ => state_word(RingState::Idle),
        },
    }
}

/// The main action, and in front of it what else can be done.
pub fn actions(app: &Center) -> Vec<Node<Msg>> {
    let now = attention(app);
    let Some((words, deed)) = now.action() else { return Vec::new() };
    let free = !app.jobs.iter().any(|j| j.deed == deed);
    let other = matches!(now, Attention::FromMenu(_)).then(|| stay(app));
    other.into_iter().chain([action(words, Msg::Do(deed)).whole().enabled(free).node()]).collect()
}
