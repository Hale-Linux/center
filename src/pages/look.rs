//! Görünüm: how the desktop looks, other looks to choose, and the way back to the one Hale came with.

use crate::{
    app::{Center, Msg, parts},
    design::Restyle,
    model::{Design, Hours, Known, Ready, Restyled, Sketch, Trouble},
    time,
    work::Deed,
};
use hale_ui::{Color, Words, prelude::*, pressable, tokens::LINE_FOCUS, tokens::LINE_REST};

/// How far the person is on the way back to the default. It takes two confirmations of different kinds: reading what
/// is lost and pressing, then holding a button at another place. No number of quick clicks gets there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sure {
    /// Nobody has asked for it.
    #[default]
    No,
    /// The page says what is lost.
    Told,
    /// The person has read it. The last button is there.
    Read,
}

/// How long the last button has to be held, in milliseconds.
pub const HOLD: f32 = 1200.0;
/// The distance between small pictures.
const GAP: f32 = 24.0;
/// How high a picture is for its width: that of a usual screen.
const SHAPE: f32 = 0.6;

fn restyle(change: Restyle) -> Msg {
    Msg::Do(Deed::Restyle(change))
}

fn is_busy(app: &Center) -> bool {
    app.jobs.iter().any(|j| matches!(j.deed, Deed::Restyle(_)))
}

/// Draws the page.
pub fn draw(app: &Center, env: &Env) -> Node<Msg> {
    let title = t("Görünüm", "Look");
    let d = match &app.look.design {
        Known::Yes(d) => d,
        Known::Asked => return parts::page([Some(parts::title(env, title)), parts::news(app)]),
        Known::No(why) => {
            let why = match why {
                Trouble::Missing => t(
                    "Sistemin bu sürümünde görünümü değiştiren parça yok.",
                    "This version of the system cannot change the look.",
                ),
                other => other.words(),
            };
            let title = t("Görünüm şu an gösterilemiyor.", "The look cannot be shown right now.");
            return parts::page([Some(parts::opening(env, title, why)), parts::news(app)]);
        }
    };
    let more = t(
        "Buradan bir görünüm seç ya da Memo’ya nasıl olsun istediğini anlat. Beğendiğin bir masaüstünün resmini de gösterebilirsin.",
        "Choose a look here, or tell Memo how you would like it. You can also show a picture of a desktop you like.",
    );
    let busy = is_busy(app);
    parts::page([
        Some(parts::opening(env, title, more)),
        parts::news(app),
        done(app),
        Some(present(d)),
        Some(hours(d, busy)),
        (!d.ready.is_empty()).then(|| ready(d, busy, parts::room(env))),
        (!d.changes.is_empty()).then(|| changes(app, d, busy)),
        Some(way_back(app, d, busy)),
    ])
}

/// What was just done, and at once the way to take it back.
fn done(app: &Center) -> Option<Node<Msg>> {
    let (words, id) = app.look.done.as_ref()?;
    let mut all = vec![note(Tone::Good, words, Words::default())];
    if !id.is_empty() {
        let back = link(t("Geri al", "Take it back"), restyle(Restyle::Undo(id.clone()))).framed().id("take back");
        all.push(back.enabled(!is_busy(app)).node().pad_each(LINE_FOCUS + 14.0, 0.0, 0.0, 0.0));
    }
    Some(column(all).gap(8.0).width(FILL).max_width(parts::READABLE))
}

fn section(name: Words, body: Node<Msg>) -> Node<Msg> {
    column([parts::group(name), body]).gap(14.0).width(FILL)
}

/// The look in use.
fn present(d: &Design) -> Node<Msg> {
    let name = d.ready.iter().find(|r| r.present).map(|r| r.title.clone());
    let name = name.unwrap_or_else(|| match (d.name.is_empty(), d.is_default()) {
        (_, true) => t("Hale’nin kendi görünümü", "The look Hale comes with"),
        (false, _) => same(d.name.clone()),
        _ => t("Sana özel", "Your own"),
    });
    let own = if d.own.is_empty() {
        t("Henüz bir şey değiştirmedin.", "You have not changed anything yet.")
    } else {
        let all = d.own.iter().cloned().map(small).reduce(parts::both).unwrap_or_default();
        parts::with("Senin seçtiklerin: {}.", "What you chose: {}.", &all)
    };
    let words = column([text(name).strong().lines(2).node(), text(own).size(15.0).ink(Ink::Text2).max_width(420.0)]);
    let line = row([picture_of(&d.sketch, 200.0), words.gap(6.0).width(FILL)]);
    section(t("Şimdiki", "In use"), line.gap(GAP).items(Align::Center).width(FILL))
}

/// The same words inside a sentence.
fn small(words: Words) -> Words {
    let first = |s: &str, tr: bool| {
        let mut chars = s.chars();
        let Some(c) = chars.next() else { return String::new() };
        // Turkish has two letters i.
        let low = match (tr, c) {
            (true, 'I') => "ı".to_owned(),
            (true, 'İ') => "i".to_owned(),
            _ => c.to_lowercase().collect(),
        };
        low + chars.as_str()
    };
    t(first(&words.tr, true), first(&words.en, false))
}

/// Night, day, or by the time.
fn hours(d: &Design, busy: bool) -> Node<Msg> {
    let all = Hours::ALL.map(|h| {
        let words = match h {
            Hours::Night => t("Gece", "Night"),
            Hours::Day => t("Gündüz", "Day"),
            Hours::Auto => t("Saate göre", "By the time of day"),
        };
        let chosen = d.hours == Some(h);
        let on = (!chosen && !busy).then(|| restyle(Restyle::Hours(h)));
        pressable(&*format!("hours {}", h.code()), on, move |look| {
            let words = text(words).ink(if chosen || look.hovered || look.focused { Ink::Text } else { Ink::Text2 });
            let words = if chosen { words.strong() } else { words.medium() };
            let weight = if look.focused {
                LINE_FOCUS
            } else if chosen {
                LINE_REST
            } else {
                0.0
            };
            stack([
                words.pad_each(0.0, 4.0, 0.0, 8.0),
                space().width(FILL).height(weight).back(Ink::Accent).at(Align::Start, Align::End),
            ])
        })
    });
    section(t("Gece mi, gündüz mü?", "Night or day?"), row(all).gap(28.0))
}

/// The designs that can be taken, as small pictures.
fn ready(d: &Design, busy: bool, room: f32) -> Node<Msg> {
    let room = room.min(860.0);
    let across = ((room + GAP) / (190.0 + GAP)).floor().clamp(1.0, 4.0);
    let width = ((room + GAP) / across - GAP).floor().min(260.0);
    let rows = d
        .ready
        .chunks(across as usize)
        .map(|some| row(some.iter().map(|r| tile(r, busy, width))).gap(GAP).items(Align::Start));
    section(t("Hazır görünümler", "Ready looks"), column(rows).gap(GAP))
}

fn tile(r: &Ready, busy: bool, width: f32) -> Node<Msg> {
    let on = (!r.present && !busy).then(|| restyle(Restyle::Load(r.name.clone())));
    let r = r.clone();
    pressable(&*format!("design {}", r.name), on, move |look| {
        let line = match (look.focused || look.hovered, r.present) {
            (true, _) => LINE_FOCUS,
            (_, true) => LINE_REST,
            _ => 0.0,
        };
        let title = text(&r.title).size(16.0).lines(1);
        let title = if r.present { title.strong() } else { title.medium() };
        let mut words = vec![title.node()];
        if r.present {
            words.push(text(t("Kullanılıyor", "In use")).size(14.0).ink(Ink::AccentText).node());
        } else {
            words.push(text(&r.about).size(14.0).ink(Ink::Text2).lines(3).node());
        }
        let under = space().width(FILL).height(line).back(Ink::Accent);
        column([
            picture_of(&r.sketch, width),
            stack([under]).width(width).height(LINE_FOCUS).pad_each(0.0, 4.0, 0.0, 2.0),
            column(words).gap(2.0).width(width),
        ])
        .width(width)
    })
}

/// A desktop in small: the sky with its halo, a window, and the strip with the ring.
fn picture_of(s: &Sketch, width: f32) -> Node<Msg> {
    let height = (width * SHAPE).round();
    let ink = Ink::Raw;
    let put = |n: Node<Msg>, x: f32, y: f32| n.at(Align::Start, Align::Start).shift(x.round(), y.round());
    let bar = |w: f32, h: f32, c: Color| space().width(w.round()).height(h.max(1.0)).back(ink(c));
    let round = if s.round { 4.0 } else { 1.0 };

    let halo = ring(RingState::Idle).size((height * 0.78).round()).stroke(1.0).ink(ink(s.ring.fade(0.55))).node();
    let (w, h) = ((width * 0.46).round(), (height * 0.46).round());
    let window = stack([
        put(bar(w, height * 0.09, s.panel).radius(round), 0.0, 0.0),
        put(bar(w * 0.26, 2.0, s.text), 8.0, height * 0.045 - 1.0),
        put(bar(w * 0.62, 2.0, s.text), 8.0, h * 0.40),
        put(bar(w * 0.74, 2.0, s.quiet), 8.0, h * 0.54),
        put(bar(w * 0.50, 2.0, s.quiet), 8.0, h * 0.68),
        put(bar(w * 0.20, 3.0, s.accent), 8.0, h * 0.84),
    ]);
    let window = window.width(w).height(h).back(ink(s.sheet)).radius(round).edge(ink(s.quiet.fade(0.35)), [1.0; 4]);

    // The strip is a little larger than it would be, or nothing could be told on it.
    let tall = (s.height / 1080.0 * height * 2.4).round().max(9.0);
    let wide = if s.compact { (width * 0.62).round() } else { width };
    let away = if s.floating { 4.0 } else { 0.0 };
    let dot = |i: f32| {
        put(
            bar(4.0, 4.0, if i < 1.0 { s.accent } else { s.quiet }).radius(1.0),
            wide * 0.58 + i * 8.0,
            tall * 0.5 - 2.0,
        )
    };
    let line = if s.top { tall - 1.0 } else { 0.0 };
    let strip = stack([
        put(bar(wide * 0.5, 1.0, s.ring), wide * 0.3, if s.top { tall * 0.5 + 4.0 } else { tall - 2.0 }),
        put(ring(RingState::Idle).size(7.0).stroke(1.2).ink(ink(s.ring)).node(), wide * 0.3, tall * 0.5 - 4.0),
        put(bar(wide * 0.16, 1.5, s.quiet), wide * 0.3 + 12.0, tall * 0.5 - 1.0),
        dot(0.0),
        dot(1.0),
        dot(2.0),
        put(bar(wide * 0.07, 1.5, s.text), 6.0, tall * 0.5 - 1.0),
    ]);
    let mut strip = strip.width(wide).height(tall);
    if s.floating || s.compact {
        strip = strip.back(ink(s.panel)).radius(round);
    } else {
        strip =
            strip.edge(ink(s.quiet.fade(0.3)), if line > 0.0 { [0.0, 0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0, 0.0] });
    }
    let at = if s.top { away } else { height - tall - away };
    let (halo_at, window_at) = (height * if s.top { 0.18 } else { 0.06 }, height * if s.top { 0.32 } else { 0.22 });
    let mut layers: Vec<Node<Msg>> = s.heights.map(|h| put(heavens(h, width, height), 0.0, 0.0)).into_iter().collect();
    layers.extend([
        put(halo, (width - height * 0.78) / 2.0, halo_at),
        put(window, width * 0.27, window_at),
        put(strip, (width - wide) / 2.0, at),
    ]);
    stack(layers).width(width).height(height).back(ink(s.sky)).radius(4.0).clip()
}

/// A colour on the way from one to another.
fn between(a: Color, b: Color, share: f32) -> Color {
    let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * share).round() as u8;
    Color::rgba(part(a.r, b.r), part(a.g, b.g), part(a.b, b.b), 255)
}

/// A sky with three colours, painted in lines so thin that nobody sees them.
fn heavens([top, middle, bottom]: [Color; 3], width: f32, height: f32) -> Node<Msg> {
    let lines = (height / 3.0).ceil().max(2.0);
    let line = |i: f32| {
        let at = i / (lines - 1.0) * 2.0;
        let color = if at < 1.0 { between(top, middle, at) } else { between(middle, bottom, at - 1.0) };
        space().width(width).height(3.0).back(Ink::Raw(color))
    };
    column((0..lines as u32).map(|i| line(i as f32))).width(width)
}

/// The last changes. The newest is taken back alone; an older one takes those after it along.
fn changes(app: &Center, d: &Design, busy: bool) -> Node<Msg> {
    let line = |(i, c): (usize, &Restyled)| {
        let words =
            if i == 0 { t("Geri al", "Take it back") } else { t("Bundan öncesine dön", "Go back to before this") };
        let back = link(words, restyle(Restyle::Undo(c.id.clone()))).framed().id(&*format!("undo {}", c.id)).size(15.0);
        let when = text(time::when(c.time, app.now())).size(14.0).ink(Ink::Text3).lines(1).node();
        let what = column([text(&c.text).lines(3).node(), when]).gap(3.0).width(FILL);
        row([what, back.enabled(!busy).node()]).gap(GAP).items(Align::Baseline).width(FILL)
    };
    let rows = d.changes.iter().enumerate().map(line);
    section(t("Son değişiklikler", "The last changes"), column(rows).gap(16.0).width(FILL).max_width(860.0))
}

/// The way back to the default, in two steps.
fn way_back(app: &Center, d: &Design, busy: bool) -> Node<Msg> {
    let quiet = |words: Words| text(words).size(15.0).ink(Ink::Text2).max_width(parts::READABLE);
    let stop = || link(t("Vazgeç", "Leave it as it is"), Msg::Sure(Sure::No)).framed().id("keep");
    let body = match app.look.sure {
        _ if d.is_default() => {
            quiet(t("Her şey zaten Hale’nin geldiği gibi.", "Everything is already the way Hale came."))
        }
        Sure::No => column([
            quiet(t(
                "Masaüstünü Hale’nin ilk günkü haline getirir. Dosyaların ve uygulamaların yerinde kalır.",
                "Makes the desktop look as it did on the first day. Your files and apps stay where they are.",
            )),
            link(t("Varsayılana dön…", "Back to the default…"), Msg::Sure(Sure::Told))
                .framed()
                .id("reset")
                .enabled(!busy)
                .node(),
        ])
        .gap(10.0),
        Sure::Told => {
            let lost = d.own.iter().map(|w| row([text("·").ink(Ink::Text3).node(), text(w).node()]).gap(10.0));
            let steps = row([
                stop().node(),
                link(t("Okudum, devam et", "I have read it, go on"), Msg::Sure(Sure::Read)).framed().id("go on").node(),
            ]);
            column([
                text(t("Şu seçimlerin gidecek:", "These choices of yours will be gone:")).strong().node(),
                column(lost).gap(4.0),
                quiet(t(
                    "Dosyaların, uygulamaların ve Memo’nun hatırladıkları kalır. Kaydettiğin görünümler de silinmez.",
                    "Your files, your apps and what Memo remembers stay. Looks that you saved are not deleted either.",
                )),
                steps.gap(12.0),
            ])
            .gap(12.0)
        }
        Sure::Read => column([
            text(t("Son adım", "The last step")).strong().node(),
            quiet(t(
                "Emin isen aşağıdaki düğmeyi kısa bir süre basılı tut. Sonra yine geri alabilirsin.",
                "If you are sure, hold the button below for a moment. You can still take it back afterwards.",
            )),
            stop().node(),
        ])
        .gap(12.0),
    };
    section(t("Varsayılan", "The default"), body)
}

/// The last button stands far from the others, at the end of the line.
pub fn actions(app: &Center) -> Vec<Node<Msg>> {
    let there = app.look.design.get().is_some_and(|d| !d.is_default());
    if app.look.sure != Sure::Read || !there || is_busy(app) {
        return Vec::new();
    }
    let words = t("Basılı tut: varsayılana dön", "Hold: back to the default");
    vec![action(words, restyle(Restyle::Reset)).whole().id("reset for good").hold(HOLD).into()]
}
