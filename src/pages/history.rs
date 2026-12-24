//! Geçmiş: what was done to this computer, by whom, and how to take it back.

use super::updates::what_goes_back;
use crate::{
    app::{Center, Msg, PAGE_OF_EVENTS, parts},
    model::{Actor, Event, Known, State, Undo, reason_title},
    time,
    work::{Deed, Source},
};
use hale_ui::{Color, Words, prelude::*, pressable};

/// The width of the times.
const TIMES: f32 = 60.0;
/// The distance of words to the edge of the background behind them.
const INSET: f32 = 12.0;
/// A restore point younger than this can be taken back without the password by whoever asked for it.
const YOUNG: i64 = 10 * 60 * 1000;
/// The tool of a request to the assistant itself, which hale-session writes down.
const ASK_TOOL: &str = "ask";

impl Actor {
    /// Who that is for the person who reads it.
    pub fn name(self) -> Words {
        match self {
            Actor::Memo => same("Memo"),
            Actor::User => t("Sen", "You"),
            Actor::System => t("Sistem", "The system"),
            Actor::Other => parts::unknown(),
        }
    }
}

/// Who did it. A program whose name nobody checked is not called by that name.
fn by(e: &Event) -> Words {
    if e.stranger().is_some() { t("Tanınmayan program", "Unknown program") } else { e.actor.name() }
}

/// Draws the page.
pub fn draw(app: &Center, env: &Env) -> Node<Msg> {
    let quiet = |title: Words, more: Words| {
        column([text(title).medium().node(), text(more).ink(Ink::Text2).max_width(parts::READABLE)]).gap(4.0)
    };
    let title = parts::title(env, t("Geçmiş", "History"));
    // A look that found nothing did nothing to the computer.
    let all: Option<Vec<&Event>> = app.history.events.get().map(|e| e.iter().filter(|e| !e.found_nothing()).collect());
    let body = match (&app.history.events, all.as_deref()) {
        (Known::No(why), _) => {
            quiet(t("Geçmiş şu an görünmüyor.", "The history cannot be shown right now."), why.words())
        }
        (_, None) => space(),
        (_, Some([])) => quiet(
            t("Henüz bir şey yapılmadı.", "Nothing has been done yet."),
            t(
                "Senin, Memo’nun ve sistemin bu bilgisayarda yaptıkları burada görünür.",
                "What you, Memo and the system do on this computer will be shown here.",
            ),
        ),
        (_, Some(all)) => list(app, all),
    };
    column([title, parts::news(app).unwrap_or_else(space), body]).gap(20.0).width(FILL).max_width(860.0)
}

/// The ring tells about the newest thing in the list that is not finished.
pub fn activity(app: &Center) -> Option<(RingState, Words, Words)> {
    let e = app.history.events.get()?.iter().find(|e| e.is_open())?;
    let state = if e.state == State::Waiting { RingState::Waiting } else { RingState::Working };
    Some((state, Words::default(), e.title.clone()))
}

/// Every event below the name of its day.
fn list(app: &Center, all: &[&Event]) -> Node<Msg> {
    let now = app.now();
    let mut rows = Vec::new();
    let mut last = None;
    for e in all {
        if last.is_none_or(|at| !time::same_day(at, e.time)) {
            let above = if last.is_some() { 24.0 } else { 0.0 };
            rows.push(parts::group(time::day(e.time, now)).pad_each(0.0, above, 0.0, 4.0));
            last = Some(e.time);
        }
        rows.push(line(app, e));
    }
    let there = app.history.events.get().map_or(0, Vec::len) as u32;
    if there >= app.history.most && app.history.most < 10 * PAGE_OF_EVENTS {
        rows.push(
            link(t("Daha eskileri göster", "Show older ones"), Msg::More)
                .id("more")
                .node()
                .pad_each(TIMES, 16.0, 0.0, 0.0),
        );
    }
    column(rows).width(FILL)
}

/// One event. Pressing it shows or hides its details; what can be done about it stands at the right.
fn line(app: &Center, e: &Event) -> Node<Msg> {
    let open = app.history.open.as_deref() == Some(&e.id);
    let (event, busy) = (e.clone(), is_busy(app, e));
    let details = open.then(|| details(app, e));
    let body = pressable(&*format!("event {}", e.id), Some(Msg::Open(e.id.clone())), move |look| {
        let time = text(time::clock(event.time)).size(15.0).figures().ink(Ink::Text2).width(TIMES);
        let title = text(&event.title).strong().lines(if open { 6 } else { 2 }).node();
        let mut words = vec![title];
        // Its name proves nothing, so where it is stands there without a press.
        words.extend(
            event
                .stranger()
                .map(|path| text(path).size(13.0).mono().ink(Ink::Text2).lines(if open { 12 } else { 2 }).node()),
        );
        if let Some(line) = under(&event, open) {
            words.push(line);
        }
        words.extend(details);
        let line = row([time, column(words).gap(3.0).width(FILL)]).items(Align::Baseline).width(FILL);
        let back = match (look.focused, look.hovered) {
            (true, _) => Ink::Selection,
            (_, true) => Ink::Hairline,
            _ => Ink::Raw(Color::CLEAR),
        };
        stack([line.pad_xy(INSET, 9.0)]).width(FILL).back(back)
    });
    let who = text(by(e)).size(14.0).ink(Ink::Text3).lines(1).node();
    // What can be done stands on the line of the words under the title.
    let right = column([who.height(24.0), remedy(app, e, busy).unwrap_or_else(space)]).items(Align::End);
    // The background sticks out at the left, so that the text stays in line with the title.
    let body = body.width(FILL).shift(-INSET, 0.0);
    row([body, right.pad_each(0.0, 10.0, 0.0, 0.0)]).gap(20.0 - INSET).items(Align::Start).width(FILL)
}

/// The quiet line under the title: how it went, then what there is to say about it.
fn under(e: &Event, open: bool) -> Option<Node<Msg>> {
    let lines = if open { 12 } else { 2 };
    let words = text(&e.detail).size(15.0).ink(Ink::Text2);
    let small = |state: RingState| ring(state).size(18.0).node();
    match e.state {
        State::Failed => {
            let words = text(state_word(RingState::Failed)).size(15.0).ink(Ink::Red).and(".");
            let words = words.span(" ", None, None).span(&e.detail, None, Some(Ink::Text2)).lines(lines);
            Some(row([small(RingState::Failed), words.width(FILL)]).gap(8.0).items(Align::Start).width(FILL))
        }
        State::Running | State::Waiting => {
            let (ring, word) = if e.state == State::Running {
                (RingState::Working, t("Sürüyor", "In progress"))
            } else {
                (RingState::Waiting, state_word(RingState::Waiting))
            };
            let words = if e.detail.is_empty() { text(word).size(15.0).ink(Ink::Text2) } else { words };
            Some(row([small(ring), words.lines(lines).width(FILL)]).gap(8.0).items(Align::Start).width(FILL))
        }
        _ if e.detail.is_empty() => None,
        _ => Some(words.lines(lines).node()),
    }
}

/// Who knows this event. haled says more about what becomes of a request, so its own go there.
fn source_of(app: &Center, e: &Event) -> Source {
    let own = app.events.get().is_some_and(|all| all.iter().any(|x| x.id == e.id));
    if own { Source::System } else { app.history.source }
}

/// What can be done about it.
fn remedy(app: &Center, e: &Event, busy: bool) -> Option<Node<Msg>> {
    let source = source_of(app, e);
    let id = e.id.clone();
    let press = |words: Words, deed: Deed| {
        let link = link(words, Msg::Do(deed)).id(&*format!("do {}", e.id)).size(15.0).enabled(!busy);
        Some(link.shift(0.0, -2.0))
    };
    let quiet = |words: Words| Some(text(words).size(15.0).ink(Ink::Text3).lines(1).pad_each(0.0, 2.0, 0.0, 0.0));
    match (e.state, e.undo) {
        (State::Running, _) if e.actor != Actor::System => press(t("Durdur", "Stop"), Deed::Cancel(source, id)),
        (State::Waiting, _) => press(t("Onay ekranını aç", "Open the approval screen"), Deed::ShowApproval),
        (State::Failed | State::Refused, _) => press(t("Yeniden dene", "Try again"), Deed::Retry(source, id)),
        (State::Undone, _) | (_, Undo::Done) => quiet(t("Geri alındı", "Undone")),
        (State::Done, Undo::Yes) => press(t("Geri al", "Undo"), Deed::Undo(source, id)),
        _ => None,
    }
}

fn is_busy(app: &Center, e: &Event) -> bool {
    app.jobs.iter().any(|j| match &j.deed {
        Deed::Undo(_, id) | Deed::Retry(_, id) | Deed::Cancel(_, id) => *id == e.id,
        _ => false,
    })
}

/// Whether it can be taken back, and what that comes to.
fn way_back(app: &Center, e: &Event) -> Option<Words> {
    let sure = t("Onay ekranı parolanı ister.", "The approval screen asks for your password.");
    let and = |a: Words, b: Words| t(format!("{} {}", a.tr, b.tr), format!("{} {}", a.en, b.en));
    match (e.state, e.undo) {
        (State::Done, Undo::No) => Some(t("Geri alınamaz", "It cannot be undone")),
        (State::Done, Undo::Yes) if e.is_about_point() && e.action == "create" => {
            let gone = t("Geri alınırsa bu geri dönüş noktası silinir.", "Undoing it deletes this restore point.");
            // Whoever has just made one may take it back without the password, as long as it is the newest.
            let newer = |x: &Event| x.is_about_point() && x.action == "create" && x.time > e.time;
            let replaced = [&app.events, &app.history.events].into_iter().filter_map(Known::get).flatten().any(newer);
            Some(if app.now() - e.time < YOUNG && !replaced { gone } else { and(gone, sure) })
        }
        (State::Done, Undo::Yes) if e.is_about_point() => Some(and(t("Geri alınabilir.", "It can be undone."), sure)),
        // As long as it waits for the restart, only the wait is called off.
        (State::Done, Undo::Yes) if e.is_upgrade() && app.images.get().is_some_and(|i| i.next.is_none()) => {
            Some(and(t("Geri alınabilir.", "It can be undone."), what_goes_back()))
        }
        (State::Done, Undo::Yes) => Some(t("Geri alınabilir", "It can be undone")),
        _ => None,
    }
}

/// Everything that is known about it.
fn details(app: &Center, e: &Event) -> Node<Msg> {
    let (day, clock) = (time::day(e.time, app.now()), time::clock(e.time));
    let when = parts::both(day, clock);
    let result = match e.state {
        State::Running => t("Sürüyor", "In progress"),
        State::Waiting => state_word(RingState::Waiting),
        State::Done => t("Yapıldı", "Done"),
        State::Failed => t("Olmadı", "It did not work"),
        State::Refused => t("İzin verilmedi", "It was not allowed"),
        State::Undone => t("Yapıldı, sonra geri alındı", "Done, then undone"),
        State::Other => parts::unknown(),
    };
    let fact = |name: Words, value: Words| {
        let name = text(name).size(14.0).ink(Ink::Text3).width(96.0);
        row([name, text(value).size(14.0).ink(Ink::Text2).width(FILL)]).gap(12.0).items(Align::Baseline).width(FILL)
    };
    let mut rows = vec![fact(t("Kim", "Who"), by(e))];
    if let Some(a) = &e.asked {
        if a.known && e.actor == Actor::User && !["", "Hale"].contains(&a.who.as_str()) {
            // What the assistant wanted, the person wants now. Anything else is the program the person used.
            let name = if a.is_memo() { t("İlk isteyen", "First asker") } else { t("Nereden", "From") };
            rows.push(fact(name, same(a.who.clone())));
        }
        if !a.account.is_empty() {
            rows.push(fact(t("Hesap", "Account"), same(a.account.clone())));
        }
    }
    rows.push(fact(t("Ne zaman", "When"), when));
    rows.push(fact(t("Sonuç", "Result"), result));
    rows.extend(way_back(app, e).map(|words| fact(t("Geri alma", "Undo"), words)));
    let quote = e.reason.trim();
    if !quote.is_empty() {
        let words = t(format!("“{quote}”"), format!("“{quote}”"));
        rows.push(if e.tool == ASK_TOOL {
            fact(t("İstek", "Request"), words)
        } else {
            let title = text(reason_title(e.asked.as_ref(), e.actor)).size(14.0).ink(Ink::Text3).node();
            column([title, text(words).size(14.0).ink(Ink::Text2).node()]).gap(2.0).width(FILL)
        });
    }
    column(rows).gap(6.0).width(FILL).pad_each(0.0, 10.0, 0.0, 6.0)
}

/// There is no main action: every event has its own.
pub fn actions(_app: &Center) -> Vec<Node<Msg>> {
    Vec::new()
}
