//! What every page has: the words at the left, and at the bottom what is going on and the buttons.

use super::{Center, Msg, Page, Step, parts};
use crate::pages;
use hale_ui::{Face, Words, prelude::*, pressable, tokens::LINE_FOCUS, tokens::LINE_REST};

/// The whole window.
pub(super) fn window(app: &Center, env: &Env) -> Node<Msg> {
    let (side, gap) = parts::margins(env);
    // Above the content, between it and the foot, and below the foot. A quarter of a small screen is lower than
    // the smallest window, and the list has to fit there as well.
    let (top, between, under) = match env.height {
        h if h < 400.0 => (12.0, 10.0, 12.0),
        h if h < 640.0 => (28.0, 16.0, 24.0),
        _ => (44.0, 20.0, 32.0),
    };
    // The first word stands on the same line as the title of the page.
    let first = top + if parts::is_narrow(env) { 1.0 } else { 7.0 };
    let content = pages::draw(app, env).pad_each(parts::AIR, top, side, 28.0);
    let list = column(Page::ALL.map(|p| word(app, p))).gap(if env.height < 400.0 { 0.0 } else { 4.0 });
    let list = list.width(side + parts::LIST + gap - parts::AIR);
    let upper = row([list.pad_each(side, first, 0.0, 0.0).align(Align::Start), scroll("page", content)]).fill();
    let lower = foot(app, env).map(|f| f.width(FILL).pad_each(side, between, side, under));
    column([upper].into_iter().chain(lower)).fill().back(Ink::Panel)
}

/// A page in the list. The open one stands on its line, the one with the focus on a heavier one.
fn word(app: &Center, page: Page) -> Node<Msg> {
    let open = app.page == page;
    pressable(&*page.id(), Some(Msg::Go(page)), move |look| {
        let ink = if open || look.hovered || look.focused { Ink::Text } else { Ink::Text2 };
        let words = text(page.title()).lines(1).ink(ink);
        let words = if open { words.strong() } else { words.medium() };
        let (weight, line) = match (look.focused, open) {
            (true, _) => (LINE_FOCUS, Ink::Accent),
            (false, true) => (LINE_REST, Ink::Accent),
            _ => (0.0, Ink::Accent),
        };
        stack([
            words.pad_each(0.0, 6.0, 0.0, 8.0),
            space().width(FILL).height(weight).back(line).at(Align::Start, Align::End),
        ])
    })
}

/// At the bottom: what is going on at the left, the buttons of the page at the right. Nothing when there is
/// neither.
fn foot(app: &Center, env: &Env) -> Option<Node<Msg>> {
    let (state, word, detail) = activity(app);
    let right = pages::actions(app, env);
    let mut left = Vec::new();
    if state != RingState::Idle {
        let word = if word.is_empty() { state_word(state) } else { word };
        let mut words = text(word).medium();
        if !detail.is_empty() {
            words = words.span("  ", None, None).span(detail, Some(Face::Text), Some(Ink::Text2));
        }
        left.push(ring(state).size(26.0).stroke(2.5).into());
        left.push(words.lines(1).into());
    } else if right.is_empty() {
        return None;
    }
    let left = row(left).gap(12.0).items(Align::Center).width(FILL);
    let right = row(right).gap(12.0).items(Align::Center);
    Some(stack([row([left, right]).gap(20.0).items(Align::Center).width(FILL)]))
}

/// What is going on, the most important first.
fn activity(app: &Center) -> (RingState, Words, Words) {
    let quiet = Words::default;
    let waiting = app.pending.get().and_then(|p| p.first());
    if let Some(job) = app.going_on().next() {
        return match (job.step, waiting) {
            (Step::Waiting, Some(p)) => (RingState::Waiting, quiet(), p.title.clone()),
            (Step::Waiting, None) => (RingState::Waiting, quiet(), job.deed.doing()),
            _ => (RingState::Working, quiet(), title_of(app, &job.event).unwrap_or_else(|| job.deed.doing())),
        };
    }
    if let Some(p) = waiting {
        return (RingState::Waiting, quiet(), p.title.clone());
    }
    if let Some(e) = app.image_work() {
        return (RingState::Working, quiet(), e.title.clone());
    }
    if app.news.as_ref().is_some_and(|n| n.page == app.page && n.tone == Tone::Bad) {
        return (RingState::Failed, quiet(), quiet());
    }
    if app.no_system().is_some() || app.late {
        return (RingState::Failed, t("Sistem yanıt vermiyor", "The system is not answering"), quiet());
    }
    if let Some(own) = pages::activity(app) {
        return own;
    }
    (RingState::Idle, quiet(), quiet())
}

fn title_of(app: &Center, event: &str) -> Option<Words> {
    let events = app.events.get()?;
    events.iter().find(|e| !event.is_empty() && e.id == event).map(|e| e.title.clone())
}
