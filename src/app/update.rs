//! Everything that can happen, and what follows from it.

use super::{Center, PAGE_OF_EVENTS, Page, Topic, Turn};
use crate::{
    bus::{Heard, Service},
    model::{Event, Known, MOST_EVENTS, State, merged},
    pages::look::Sure,
    work::{Ask, Deed, Told},
};
use hale_ui::prelude::*;

/// From one question to the next about the same thing, in milliseconds.
const BREATH: f64 = 500.0;
/// A question without an answer for so long is lost.
const LOST: f64 = 60_000.0;
/// After this long without an answer the page says so.
const PATIENCE: f64 = 6_000.0;

/// What can happen.
#[derive(Clone, Debug)]
pub enum Msg {
    /// The person opens a page.
    Go(Page),
    /// The person wants something done.
    Do(Deed),
    /// The person looks at one event, or closes it.
    Open(String),
    /// The person goes a step towards the default look, or stops on the way.
    Sure(Sure),
    /// The person closes what is open.
    Close,
    /// The person wants to see older events.
    More,
    /// The person wants to see how things are now.
    Refresh,
    /// The person wants a report.
    Collect,
    /// The person looks at another part of the report.
    Part(usize),
    /// The person looks at another piece of this part.
    Piece(usize),
    /// The person keeps the report.
    Save,
    /// Somebody answered.
    Told(Box<Told>),
    /// It is time to ask again.
    Again(Topic),
    /// Time has passed without an answer to this round of questions.
    Late(u32),
    /// It is time to look for a job.
    Watch(u64),
}

impl Msg {
    /// Whether it happens without the person.
    pub(super) fn is_quiet(&self) -> bool {
        matches!(self, Msg::Told(_) | Msg::Again(_) | Msg::Late(_) | Msg::Watch(_))
    }
}

impl Center {
    pub(super) fn take(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Go(page) => self.go(page, cx),
            Msg::Do(deed) => self.begin(deed, cx),
            Msg::Open(id) => {
                let same = self.history.open.as_ref() == Some(&id);
                self.history.open = (!same).then_some(id);
            }
            Msg::Sure(step) => self.look.sure = step,
            Msg::Close => {
                self.history.open = None;
                (self.look.sure, self.look.done) = (Sure::No, None);
                self.news = None;
            }
            Msg::More => {
                self.history.most = (self.history.most + PAGE_OF_EVENTS).min(MOST_EVENTS as u32);
                self.want(Topic::Flow, cx);
            }
            Msg::Refresh => self.refresh(cx),
            Msg::Collect => {
                self.help.begin();
                self.backend.ask(Ask::Report(cx.lang()));
            }
            Msg::Part(i) => {
                self.help.open(i);
                cx.to_top("page");
            }
            Msg::Piece(i) => {
                self.help.turn_to(i);
                cx.to_top("page");
            }
            Msg::Save => {
                if let Some(report) = self.help.save() {
                    self.backend.ask(Ask::Save(report));
                }
            }
            Msg::Told(told) => self.told(*told, cx),
            Msg::Again(topic) => {
                self.turns[topic as usize].again = false;
                self.want(topic, cx);
            }
            Msg::Late(round) => self.late = round == self.round && matches!(self.mode, Known::Asked),
            Msg::Watch(job) => self.watch(job, cx),
        }
    }

    fn go(&mut self, page: Page, cx: &mut Cx<Msg>) {
        if self.page != page {
            self.page = page;
            self.news = None;
            self.history.open = None;
            (self.look.sure, self.look.done) = (Sure::No, None);
            cx.to_top("page");
        }
        self.look_at_page(cx);
    }

    /// Asks for what only one page needs.
    fn look_at_page(&mut self, cx: &mut Cx<Msg>) {
        match self.page {
            Page::Status => self.want(Topic::Facts, cx),
            Page::Updates => self.want(Topic::Rules, cx),
            Page::Memo => {
                self.want(Topic::Rules, cx);
                self.want(Topic::Grants, cx);
            }
            Page::Look => self.want(Topic::Design, cx),
            Page::History => self.want(Topic::Flow, cx),
            Page::Help => {}
        }
    }

    /// Asks for everything the open page shows.
    pub(super) fn refresh(&mut self, cx: &mut Cx<Msg>) {
        use Topic::{Assistant, Events, Facts, Firewall, Images, Mode, Pending};
        for topic in [Facts, Firewall, Mode, Images, Events, Pending, Assistant] {
            self.want(topic, cx);
        }
        self.look_at_page(cx);
        self.round += 1;
        cx.after(PATIENCE, Msg::Late(self.round));
    }

    /// Asks a question. While the same one is under way, or right after it, it is asked later: a
    /// flood of news leads to two questions a second.
    pub(super) fn want(&mut self, topic: Topic, cx: &mut Cx<Msg>) {
        let turn = &mut self.turns[topic as usize];
        let since = cx.now() - turn.last;
        if turn.under_way && since < LOST {
            turn.again = true;
        } else if since < BREATH {
            if !std::mem::replace(&mut turn.again, true) {
                cx.after(BREATH - since, Msg::Again(topic));
            }
        } else {
            *turn = Turn { under_way: true, again: false, last: cx.now() };
            self.backend.ask(topic.question(&self.history, self.events.get().is_some()));
        }
    }

    fn arrived(&mut self, topic: Topic, cx: &mut Cx<Msg>) {
        let turn = &mut self.turns[topic as usize];
        turn.under_way = false;
        if std::mem::take(&mut turn.again) {
            self.want(topic, cx);
        }
    }

    fn told(&mut self, told: Told, cx: &mut Cx<Msg>) {
        match told {
            Told::Heard(heard) => self.heard(heard, cx),
            Told::NewLook if self.page == Page::Look => self.want(Topic::Design, cx),
            Told::NewLook => {}
            Told::Did(number, answer) => self.answered(number, answer, cx),
            Told::Report(report) => self.help.show(report),
            Told::Saved(result) => self.help.saved(result),
            Told::Facts(facts) => {
                self.facts = Some(facts);
                self.arrived(Topic::Facts, cx);
            }
            Told::Firewall(on) => {
                self.firewall = on.into();
                self.arrived(Topic::Firewall, cx);
            }
            Told::Mode(mode) => {
                self.mode = mode.into();
                self.late = false;
                // What was asked for is in force, whatever is still to be heard about it.
                if let Known::Yes(now) = self.mode {
                    self.jobs.retain(|j| j.deed != Deed::Mode(now));
                }
                self.arrived(Topic::Mode, cx);
            }
            Told::Rules(rules) => {
                self.rules = rules.into();
                self.arrived(Topic::Rules, cx);
            }
            Told::Grants(grants) => {
                self.grants = grants.into();
                self.arrived(Topic::Grants, cx);
            }
            Told::Images(images) => {
                self.images = images.into();
                self.settled();
                self.arrived(Topic::Images, cx);
            }
            Told::Events(events) => {
                let events = events.map(|new| merged(new, self.events.get().map_or(&[], Vec::as_slice)));
                if let Ok(all) = &events {
                    self.updated = last_update(all);
                }
                let before = std::mem::replace(&mut self.events, events.into());
                // Somebody else, the computer itself perhaps, is bringing in another version.
                if let (Some(before), Some(now)) = (before.get(), self.events.get())
                    && last_image_work(before) != last_image_work(now)
                {
                    self.want(Topic::Images, cx);
                }
                self.follow(cx);
                self.arrived(Topic::Events, cx);
            }
            Told::Flow(source, mut events) => {
                // Not more than were asked for, whatever a service sends.
                if let Ok(all) = &mut events {
                    all.truncate(self.history.most as usize);
                }
                self.history.source = source;
                self.history.events = events.into();
                self.arrived(Topic::Flow, cx);
            }
            Told::Pending(pending) => {
                self.pending = pending.into();
                self.something_waits();
                self.arrived(Topic::Pending, cx);
            }
            Told::Assistant(assistant) => {
                self.assistant = assistant.into();
                self.paint(cx);
                self.arrived(Topic::Assistant, cx);
            }
            Told::Design(design) => {
                self.look.design = design.into();
                // Somebody else has changed something since: it is no longer the last thing that was done.
                if let (Some((_, id)), Some(now)) = (&self.look.done, self.look.design.get())
                    && now.changes.iter().skip(1).any(|c| c.id == *id)
                {
                    self.look.done = None;
                }
                self.arrived(Topic::Design, cx);
            }
        }
    }

    fn heard(&mut self, heard: Heard, cx: &mut Cx<Msg>) {
        match heard {
            Heard::Events => {
                self.want(Topic::Events, cx);
                if self.page == Page::History {
                    self.want(Topic::Flow, cx);
                }
            }
            Heard::Pending => self.want(Topic::Pending, cx),
            Heard::Mode => self.want(Topic::Mode, cx),
            Heard::Grants if self.page == Page::Memo => self.want(Topic::Grants, cx),
            Heard::Grants => {}
            Heard::Flow if self.page == Page::History => self.want(Topic::Flow, cx),
            Heard::Flow => {}
            Heard::Assistant(changes) => {
                if let Known::Yes(a) = &mut self.assistant {
                    a.apply(changes);
                    self.paint(cx);
                }
            }
            Heard::Owner(Service::Firewall, there) => self.firewall = Known::Yes(there),
            // haled leaves when it has nothing to do; that is no news. When it comes back after it was
            // missing, everything is asked again.
            Heard::Owner(Service::System, true) if self.no_system().is_some() => self.refresh(cx),
            Heard::Owner(Service::System, _) if !self.jobs.is_empty() => self.want(Topic::Events, cx),
            Heard::Owner(Service::System, _) => {}
            Heard::Owner(Service::Session, _) => self.want(Topic::Assistant, cx),
            // Asking connects again, or tells that nobody is there.
            Heard::Lost => self.refresh(cx),
        }
    }

    /// Follows the desktop from night to day.
    fn paint(&self, cx: &mut Cx<Msg>) {
        if let Some(mood) = self.assistant.get().and_then(|a| a.mood) {
            cx.set_mood(mood);
        }
    }
}

fn last_update(events: &[Event]) -> Option<i64> {
    events.iter().filter(|e| e.brought_version()).map(|e| e.time).max()
}

fn last_image_work(events: &[Event]) -> Option<(&str, State)> {
    events.iter().find(|e| e.is_about_image()).map(|e| (e.id.as_str(), e.state))
}
