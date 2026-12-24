//! Yardım: a report for a problem. The person sees every line of it before it is kept.

use crate::{
    app::{Center, Msg, parts},
    report::{Part, Report},
    work::Deed,
};
use hale_ui::{Color, Words, prelude::*, pressable, tokens::LINE_REST};
use std::{path::PathBuf, sync::Arc};

/// This many lines are shown at once: laying out a whole log would take a while and a lot of memory.
const LINES: usize = 200;

/// How far the report is.
#[derive(Clone, Debug, Default, PartialEq)]
enum Stage {
    /// Nobody has asked for one.
    #[default]
    Nothing,
    /// It is being collected.
    Collecting,
    /// It can be read.
    Ready,
    /// It is being written.
    Saving,
    /// It is in this file.
    Saved(PathBuf),
    /// It was not written, and why.
    NotSaved(Words),
}

/// The report, and what of it is on screen.
#[derive(Clone, Debug, Default)]
pub struct Help {
    stage: Stage,
    report: Option<Arc<Report>>,
    part: usize,
    piece: usize,
}

impl Help {
    /// A report was asked for.
    pub fn begin(&mut self) {
        *self = Help { stage: Stage::Collecting, ..Help::default() };
    }

    /// It is there.
    pub fn show(&mut self, report: Arc<Report>) {
        *self = Help { stage: Stage::Ready, report: Some(report), ..Help::default() };
    }

    /// The person looks at another part.
    pub fn open(&mut self, part: usize) {
        (self.part, self.piece) = (part, 0);
    }

    /// The person looks at another piece of the part.
    pub fn turn_to(&mut self, piece: usize) {
        self.piece = piece;
    }

    /// The person wants to keep it: gives what has to be written.
    pub fn save(&mut self) -> Option<Arc<Report>> {
        if !matches!(self.stage, Stage::Ready | Stage::NotSaved(_)) {
            return None;
        }
        self.stage = Stage::Saving;
        self.report.clone()
    }

    /// It was written, or not.
    pub fn saved(&mut self, result: Result<PathBuf, Words>) {
        self.stage = result.map_or_else(Stage::NotSaved, Stage::Saved);
    }
}

/// Draws the page.
pub fn draw(app: &Center, env: &Env) -> Node<Msg> {
    let h = &app.help;
    let (title, more) = match &h.stage {
        Stage::Nothing => (
            t("Sorun raporu", "Problem report"),
            t(
                "Bir şey ters gittiğinde nedenini bulmaya yarar. Bilgisayarın durumunu ve bu açılışın kayıtlarını tek bir metinde toplar.",
                "It helps to find out why something went wrong. It puts the state of the computer and the log since it started into one text.",
            ),
        ),
        Stage::Collecting => (
            t("Rapor hazırlanıyor.", "The report is being made."),
            t("Birkaç saniye sürer.", "This takes a few seconds."),
        ),
        Stage::Ready | Stage::Saving | Stage::NotSaved(_) => (
            t("Rapor hazır.", "The report is ready."),
            t(
                "Önce içine bak. Belgeler’e kaydedersen dosya yalnızca bu bilgisayarda durur, hiçbir yere gönderilmez.",
                "Have a look at it first. If you save it to Documents, the file stays on this computer and is not sent anywhere.",
            ),
        ),
        Stage::Saved(path) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            (
                t("Rapor kaydedildi.", "The report is saved."),
                parts::with(
                    "Belgeler klasöründe: {}. Sen göndermedikçe kimse görmez.",
                    "In the Documents folder: {}. Nobody sees it unless you send it.",
                    &same(name),
                ),
            )
        }
    };
    let failed = match &h.stage {
        Stage::NotSaved(why) => Some(
            note(Tone::Bad, t("Rapor kaydedilemedi.", "The report was not saved."), why).max_width(parts::READABLE),
        ),
        _ => None,
    };
    let below = match (&h.stage, &h.report) {
        (Stage::Nothing, _) => Some(promise()),
        (_, Some(report)) => Some(contents(h, report, env)),
        _ => None,
    };
    parts::page([Some(parts::opening(env, title, more)), parts::news(app), failed, below])
}

/// What is never in a report.
fn promise() -> Node<Msg> {
    let line = |words: Words| text(words).ink(Ink::Text2).max_width(parts::READABLE);
    column([
        line(t(
            "Ağ adları, kullanıcı adları, bilgisayarın adı, seri numaraları ve donanım adresleri metinden silinir.",
            "The names of networks, people and this computer, serial numbers and hardware addresses are taken out of the text.",
        )),
        line(t(
            "Uygulamaların ve Memo’nun yazdıkları hiç alınmaz.",
            "What apps and Memo have written is not in it at all.",
        )),
        line(t(
            "Kaydetmeden önce her satırını okuyabilirsin. Rapor hiçbir yere gönderilmez.",
            "You can read every line before you save it. The report is not sent anywhere.",
        )),
    ])
    .gap(10.0)
}

fn contents(h: &Help, report: &Arc<Report>, env: &Env) -> Node<Msg> {
    let names = report.parts.iter().enumerate().map(|(i, part)| tab(i, part, i == h.part));
    let mut rows = Vec::new();
    let hidden = report.hidden();
    if !hidden.is_empty() {
        let words = parts::with("Metinden silinenler: {}.", "Taken out of the text: {}.", &hidden);
        rows.push(text(words).size(15.0).ink(Ink::Text2).max_width(parts::READABLE));
    }
    rows.push(wrap(names.collect(), if parts::is_narrow(env) { 4 } else { 7 }));
    if let Some(part) = report.parts.get(h.part) {
        rows.push(piece(part, h.piece));
    }
    column(rows).gap(20.0).width(FILL)
}

/// The names of the parts, so many in a row.
fn wrap(names: Vec<Node<Msg>>, most: usize) -> Node<Msg> {
    let mut rows: Vec<Vec<Node<Msg>>> = vec![Vec::new()];
    for name in names {
        if rows.last().is_some_and(|r| r.len() == most) {
            rows.push(Vec::new());
        }
        if let Some(last) = rows.last_mut() {
            last.push(name);
        }
    }
    column(rows.into_iter().map(|r| row(r).gap(28.0))).gap(4.0)
}

fn tab(i: usize, part: &Part, open: bool) -> Node<Msg> {
    let title = part.title.clone();
    pressable(&*format!("part {i}"), Some(Msg::Part(i)), move |look| {
        let words = text(title).size(15.0);
        let words = if open { words.strong() } else { words.medium() };
        let ink = if open || look.hovered { Ink::Text } else { Ink::AccentText };
        let line = if open || look.focused { Ink::Accent } else { Ink::Raw(Color::CLEAR) };
        let weight = if look.focused { 2.0 * LINE_REST } else { LINE_REST };
        stack([
            words.ink(ink).pad_each(0.0, 4.0, 0.0, 6.0),
            space().width(FILL).height(weight).back(line).at(Align::Start, Align::End),
        ])
    })
}

/// A piece of a part, and the way to the others.
fn piece(part: &Part, piece: usize) -> Node<Msg> {
    let pieces = part.lines.div_ceil(LINES).max(1);
    let piece = piece.min(pieces - 1);
    let first = piece * LINES;
    let lines: Vec<&str> = part.text.lines().skip(first).take(LINES).collect();
    let last = first + lines.len();
    let body = text(lines.join("\n")).size(13.0).mono().ink(Ink::Text2).width(FILL);
    if pieces == 1 {
        return body;
    }
    let turn = |id: &'static str| {
        let (from, to, all) = (parts::number(first + 1), parts::number(last), parts::number(part.lines));
        let at = t(
            format!("{}–{} / {} satır", from.tr, to.tr, all.tr),
            format!("Lines {}–{} of {}", from.en, to.en, all.en),
        );
        row([
            text(at).size(15.0).ink(Ink::Text2).node(),
            link(t("Önceki", "Previous"), Msg::Piece(piece.saturating_sub(1)))
                .framed()
                .id(&*format!("{id} back"))
                .size(15.0)
                .enabled(piece > 0)
                .node(),
            link(t("Sonraki", "Next"), Msg::Piece(piece + 1))
                .framed()
                .id(&*format!("{id} on"))
                .size(15.0)
                .enabled(piece + 1 < pieces)
                .node(),
        ])
        .gap(12.0)
        .items(Align::Center)
    };
    column([turn("above"), body, turn("below")]).gap(16.0).width(FILL)
}

/// The ring works while the report is made.
pub fn activity(app: &Center) -> Option<(RingState, Words, Words)> {
    match app.help.stage {
        Stage::Collecting => {
            Some((RingState::Working, Words::default(), t("Bilgiler toplanıyor", "Collecting the facts")))
        }
        Stage::NotSaved(_) => Some((RingState::Failed, Words::default(), Words::default())),
        _ => None,
    }
}

/// The main action.
pub fn actions(app: &Center) -> Vec<Node<Msg>> {
    let again = || link(t("Yeniden hazırla", "Make it again"), Msg::Collect).framed().id("again").node();
    match &app.help.stage {
        Stage::Nothing => vec![action(t("Raporu hazırla", "Make the report"), Msg::Collect).whole().node()],
        Stage::Collecting => {
            vec![action(t("Raporu hazırla", "Make the report"), Msg::Collect).whole().enabled(false).node()]
        }
        Stage::Ready | Stage::Saving | Stage::NotSaved(_) => {
            let free = app.help.stage != Stage::Saving;
            vec![again(), action(t("Belgeler’e kaydet", "Save to Documents"), Msg::Save).whole().enabled(free).node()]
        }
        Stage::Saved(path) => {
            vec![
                again(),
                action(t("Klasörde göster", "Show in folder"), Msg::Do(Deed::ShowFile(path.clone()))).whole().node(),
            ]
        }
    }
}
