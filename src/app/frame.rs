//! What every page has: the words at the left, the horizon at the bottom.

use super::{Center, Msg, Page, Step, parts};
use crate::pages;
use hale_ui::{Words, prelude::*, pressable, tokens::LINE_FOCUS, tokens::LINE_REST};

/// The width of the list. The longest word of both languages fits, so that the content of every page
/// begins at the same place.
const LIST: f32 = 116.0;

/// The whole window.
pub(super) fn window(app: &Center, env: &Env) -> Node<Msg> {
    // Grows with the window, so that the content of a large one does not stick to its edge.
    let side = (env.width * 0.06).clamp(32.0, 120.0);
    let gap = (env.width * 0.05).clamp(32.0, 88.0);
    let low = env.height < 640.0;
    let top = if low { 28.0 } else { 44.0 };
    // The first word stands on the same line as the title of the page.
    let first = top + if parts::is_narrow(env) { 1.0 } else { 7.0 };
    let content = pages::draw(app, env).pad_each(gap, top, side, 28.0);
    let list = column(Page::ALL.map(|p| word(app, p))).gap(4.0).width(side + LIST);
    let line = foot(app, env).width(FILL).height(if low { 58.0 } else { 66.0 });
    let upper = row([list.pad_each(side, first, 0.0, 0.0).align(Align::Start), scroll("page", content)]).fill();
    let lower = stack([line]).width(FILL).pad_each(side, 0.0, side, if low { 24.0 } else { 32.0 });
    column([upper, lower]).fill().back(Ink::Panel)
}

/// A page in the list. The open one stands on its line, the one with the focus on a heavier one.
fn word(app: &Center, page: Page) -> Node<Msg> {
    let open = app.page == page;
    pressable(&*page.id(), Some(Msg::Go(page)), move |look| {
        let ink = if open || look.hovered || look.focused { Ink::Text } else { Ink::Text2 };
        let words = text(page.title()).ink(ink);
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

/// The line at the bottom: what is going on, and the main action of the page.
fn foot(app: &Center, env: &Env) -> Node<Msg> {
    let (state, word, detail) = activity(app);
    let mut line = horizon(state).detail(detail);
    if !word.is_empty() {
        line = line.word(word);
    }
    for node in pages::actions(app, env) {
        line = line.right(node);
    }
    line.node()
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
