//! The window: what is known, what is going on, and which page is open.

mod frame;
mod jobs;
pub mod parts;
mod update;

pub use jobs::{Job, News, Step};
pub use update::Msg;

use crate::{
    facts::Facts,
    model::{Assistant, Design, Event, Grant, Images, Known, Mode, Pending, Rules, State, Trouble},
    pages::{help::Help, look::Sure},
    work::{Ask, Backend, Source, Told},
};
use hale_ui::{Words, prelude::*};
use std::{cell::Cell, sync::Arc};

/// The pages, in the order of the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// Whether everything is fine.
    #[default]
    Status,
    /// The versions of the system.
    Updates,
    /// How the desktop looks.
    Look,
    /// What the assistant may do.
    Memo,
    /// What was done to this computer.
    History,
    /// A report for a problem.
    Help,
}

impl Page {
    /// All of them.
    pub const ALL: [Page; 6] = [Page::Status, Page::Updates, Page::Look, Page::Memo, Page::History, Page::Help];

    /// The word in the list.
    pub fn title(self) -> Words {
        match self {
            Page::Status => t("Durum", "Status"),
            Page::Updates => t("Güncellemeler", "Updates"),
            Page::Look => t("Görünüm", "Look"),
            Page::Memo => same("Memo"),
            Page::History => t("Geçmiş", "History"),
            Page::Help => t("Yardım", "Help"),
        }
    }

    /// What opens it from outside: `hale-center updates`.
    pub fn code(self) -> &'static str {
        match self {
            Page::Status => "status",
            Page::Updates => "updates",
            Page::Look => "look",
            Page::Memo => "memo",
            Page::History => "history",
            Page::Help => "help",
        }
    }

    /// The page with a name from outside.
    pub fn from_code(code: &str) -> Option<Self> {
        Page::ALL.into_iter().find(|p| p.code() == code)
    }

    /// Names its word in the list.
    pub(crate) fn id(self) -> String {
        format!("page {}", self.code())
    }
}

/// What can be asked again when it has changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// See [`Ask::Facts`].
    Facts,
    /// See [`Ask::Firewall`].
    Firewall,
    /// See [`Ask::Mode`].
    Mode,
    /// See [`Ask::Rules`].
    Rules,
    /// See [`Ask::Grants`].
    Grants,
    /// See [`Ask::Images`].
    Images,
    /// See [`Ask::Events`].
    Events,
    /// See [`Ask::Flow`].
    Flow,
    /// See [`Ask::Pending`].
    Pending,
    /// See [`Ask::Assistant`].
    Assistant,
    /// See [`Ask::Design`].
    Design,
}

const TOPICS: usize = Topic::Design as usize + 1;

/// One question of a kind is under way at a time, and there is a pause before the next one. Whatever
/// happens meanwhile is asked for once more afterwards.
#[derive(Clone, Copy, Debug)]
struct Turn {
    under_way: bool,
    again: bool,
    /// When the last one was asked.
    last: f64,
}

impl Default for Turn {
    fn default() -> Self {
        Turn { under_way: false, again: false, last: f64::NEG_INFINITY }
    }
}

/// The list of what was done.
#[derive(Clone, Debug)]
pub struct History {
    /// Where it came from.
    pub source: Source,
    /// Newest first.
    pub events: Known<Vec<Event>>,
    /// How many were asked for.
    pub most: u32,
    /// The one whose details are shown.
    pub open: Option<String>,
}

/// The look of the desktop.
#[derive(Clone, Debug)]
pub struct Looks {
    /// What it is and what can be chosen.
    pub design: Known<Design>,
    /// How far the person is on the way back to the default.
    pub sure: Sure,
    /// The last thing that was done here, and the name of what takes it back.
    pub done: Option<(Words, String)>,
}

/// How many events the history shows at first, and how many more each time.
pub const PAGE_OF_EVENTS: u32 = 50;

/// How many events of haled are looked at, to find the last update among them.
pub const FAR_BACK: u32 = 200;

/// The program.
pub struct Center {
    backend: Box<dyn Backend>,
    /// The page that is open.
    pub page: Page,
    /// What can be seen without asking anybody.
    pub facts: Option<Facts>,
    /// Whether the firewall runs.
    pub firewall: Known<bool>,
    /// How much the assistant may do alone.
    pub mode: Known<Mode>,
    /// The rules in force.
    pub rules: Known<Rules>,
    /// What widgets were allowed.
    pub grants: Known<Vec<Grant>>,
    /// The versions on this computer.
    pub images: Known<Images>,
    /// The last things haled did.
    pub events: Known<Vec<Event>>,
    /// What waits for the person.
    pub pending: Known<Vec<Pending>>,
    /// The assistant.
    pub assistant: Known<Assistant>,
    /// What was done to this computer.
    pub history: History,
    /// The look of the desktop.
    pub look: Looks,
    /// What the person asked for and is not finished.
    pub jobs: Vec<Job>,
    /// What came of the last thing that did not go as asked.
    pub news: Option<News>,
    /// The report.
    pub help: Help,
    /// When a new version was looked for in this window.
    pub looked: Option<i64>,
    /// When the last new version was brought in, as far as the events go back.
    pub updated: Option<i64>,
    /// The system has not answered for a while.
    pub late: bool,
    turns: [Turn; TOPICS],
    round: u32,
    numbers: u64,
    presence: Presence,
    voice: Option<Sender<Msg>>,
}

impl Center {
    /// A window on this page; nothing is asked before it starts.
    pub fn new(backend: Box<dyn Backend>, page: Page) -> Self {
        Center {
            backend,
            page,
            facts: None,
            firewall: Known::Asked,
            mode: Known::Asked,
            rules: Known::Asked,
            grants: Known::Asked,
            images: Known::Asked,
            events: Known::Asked,
            pending: Known::Asked,
            assistant: Known::Asked,
            history: History { source: Source::default(), events: Known::Asked, most: PAGE_OF_EVENTS, open: None },
            look: Looks { design: Known::Asked, sure: Sure::No, done: None },
            jobs: Vec::new(),
            news: None,
            help: Help::default(),
            looked: None,
            updated: None,
            late: false,
            turns: [Turn::default(); TOPICS],
            round: 0,
            numbers: 0,
            presence: Presence::default(),
            voice: None,
        }
    }

    /// The time, in milliseconds since 1970.
    pub fn now(&self) -> i64 {
        self.backend.now()
    }

    /// Why nothing can be learned from the system, if nothing can.
    pub fn no_system(&self) -> Option<&Trouble> {
        self.mode.trouble()
    }

    /// Something that changes the version of the system right now, whoever asked for it.
    pub fn image_work(&self) -> Option<&Event> {
        self.events.get()?.iter().find(|e| e.is_about_image() && e.is_open())
    }

    /// The last attempt to bring in the new version that is known, if it did not work.
    pub fn failed_upgrade(&self) -> Option<&Event> {
        // When no new version is known, only the look for one failed: that happens to every computer
        // without a network, and it looks again by itself.
        self.images.get()?.available.as_ref()?;
        // haled may write nothing down when there was nothing new. A failure that is not followed by
        // another one for so long was followed by such a quiet success.
        let old = self.looked.unwrap_or(0).max(self.now() - FAILURES_COUNT_FOR);
        self.events.get()?.iter().find(|e| e.is_upgrade()).filter(|e| e.state == State::Failed && e.time > old)
    }
}

/// A day, in milliseconds: new versions are looked for several times a day.
const FAILURES_COUNT_FOR: i64 = 24 * 60 * 60 * 1000;

/// Finds out from the times of the pictures whether the person came back to a window that was left
/// open: they want to see how things are now, and no timer has to look for it.
///
/// A picture is drawn after every touch, but also after news from outside and while something moves.
/// Those must not count: haled leaves when nobody needs it, and asking it because of its own farewell
/// would keep it awake for ever.
#[derive(Debug, Default)]
struct Presence {
    /// The next picture is about news from outside.
    news: Cell<bool>,
    /// The last picture came from the person.
    person: Cell<bool>,
    /// When the last picture was drawn.
    drawn: Cell<f64>,
    /// When the person last touched the window.
    touched: Cell<f64>,
}

impl Presence {
    /// Without a touch for this long the person was somewhere else, in milliseconds.
    const AWAY: f64 = 15_000.0;
    /// Pictures of something that moves follow each other faster than this.
    const MOVING: f64 = 1_000.0;

    /// Whether the person comes back with this picture.
    fn returns(&self, now: f64) -> bool {
        let goes_on = now - self.drawn.replace(now) < Self::MOVING;
        if self.news.take() || (goes_on && !self.person.get()) {
            self.person.set(false);
            return false;
        }
        self.person.set(true);
        now - self.touched.replace(now) > Self::AWAY
    }
}

impl App for Center {
    type Msg = Msg;

    fn start(&mut self, cx: &mut Cx<Msg>) {
        let to = cx.sender();
        self.voice = Some(to.clone());
        self.backend.begin(Arc::new(move |told: Told| to.send(Msg::Told(Box::new(told)))));
        self.refresh(cx);
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.presence.news.set(msg.is_quiet());
        self.take(msg, cx);
    }

    fn view(&self, env: &Env) -> Node<Msg> {
        if self.presence.returns(env.now)
            && let Some(voice) = &self.voice
        {
            voice.send(Msg::Refresh);
        }
        frame::window(self, env)
    }

    fn key(&mut self, key: &Key, cx: &mut Cx<Msg>) {
        if key.press == Press::Up {
            return;
        }
        let chord = key.mods.ctrl || key.mods.alt;
        match key.code {
            Code::F(5) => self.take(Msg::Refresh, cx),
            Code::Char('r') if key.mods.ctrl => self.take(Msg::Refresh, cx),
            Code::Char('q' | 'w') if key.mods.ctrl => cx.quit(0),
            Code::Char(c @ '1'..='6') if chord => {
                // Enter means the main action of the page then, as if it had been opened from outside.
                cx.unfocus();
                self.take(Msg::Go(Page::ALL[c as usize - '1' as usize]), cx);
            }
            Code::Escape => self.take(Msg::Close, cx),
            _ => {}
        }
    }
}

impl Topic {
    /// `again`: older events are known already.
    fn question(self, history: &History, again: bool) -> Ask {
        match self {
            Topic::Facts => Ask::Facts,
            Topic::Firewall => Ask::Firewall,
            Topic::Mode => Ask::Mode,
            Topic::Rules => Ask::Rules,
            Topic::Grants => Ask::Grants,
            Topic::Images => Ask::Images,
            Topic::Events => Ask::Events(if again { 30 } else { FAR_BACK }),
            Topic::Flow => Ask::Flow(history.most),
            Topic::Pending => Ask::Pending,
            Topic::Assistant => Ask::Assistant,
            Topic::Design => Ask::Design,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_person_can_come_back() {
        let p = Presence::default();
        assert!(!p.returns(100.0), "the window has just been opened");
        assert!(!p.returns(9_000.0));
        // News from outside, and the ring that moves because of them for a long time.
        p.news.set(true);
        assert!(!p.returns(60_000.0));
        assert!((1..2_000).all(|i| !p.returns(60_000.0 + f64::from(i) * 50.0)));
        // The mouse moves over the window again.
        assert!(p.returns(170_000.0));
        assert!((1..2_000).all(|i| !p.returns(170_000.0 + f64::from(i) * 50.0)));
        assert!(!p.returns(280_000.0));
        assert!(p.returns(296_000.0));
    }

    #[test]
    fn every_page_has_a_name_from_outside() {
        for page in Page::ALL {
            assert_eq!(Page::from_code(page.code()), Some(page));
        }
        assert_eq!(Page::from_code("settings"), None);
    }
}
