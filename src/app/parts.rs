//! What the pages are made of.

use super::{Center, Msg, Page};
use hale_ui::{
    REACH, ROUNDED, Words,
    prelude::*,
    tokens::{LINE_FOCUS, LINE_HAIRLINE},
};

/// Text beside a list never gets wider than this: longer lines are hard to read.
pub const READABLE: f32 = 640.0;
/// The width of the names in a list of facts.
pub const NAMES: f32 = 148.0;

/// The width of the list at the left. The longest word of both languages fits in the font of Hale. A wider
/// one takes from the distance to the content, so that the content of every page begins at the same place.
pub const LIST: f32 = 116.0;
/// What always stays of that distance. The grounds of rows reach into it.
pub const AIR: f32 = 16.0;

/// A window near its smallest size.
pub fn is_narrow(env: &Env) -> bool {
    env.width < 900.0
}

/// The distance to the edge of the window, and that between the list and the content. Both grow with the
/// window, so that the content of a large one does not stick to its edge.
pub fn margins(env: &Env) -> (f32, f32) {
    ((env.width * 0.06).clamp(32.0, 120.0), (env.width * 0.05).clamp(32.0, 88.0))
}

/// How much of the window is left for the content.
pub fn room(env: &Env) -> f32 {
    let (side, gap) = margins(env);
    env.width - 2.0 * side - LIST - gap
}

/// The one sentence a page begins with.
pub fn title(env: &Env, words: impl Into<Words>) -> Node<Msg> {
    heading(words).size(if is_narrow(env) { 26.0 } else { 32.0 }).max_width(760.0)
}

/// What there is to know about it.
pub fn lead(words: impl Into<Words>) -> Node<Msg> {
    text(words).ink(Ink::Text2).max_width(READABLE)
}

/// The title with the text under it.
pub fn opening(env: &Env, words: impl Into<Words>, more: impl Into<Words>) -> Node<Msg> {
    let more = more.into();
    let mut rows = vec![title(env, words)];
    if !more.is_empty() {
        rows.push(lead(more));
    }
    column(rows).gap(12.0).width(FILL)
}

/// A name and what belongs to it.
pub fn fact(name: impl Into<Words>, value: impl Into<Words>) -> Node<Msg> {
    fact_with(name, vec![text(value).width(FILL)])
}

/// A name, and more than words beside it.
pub fn fact_with(name: impl Into<Words>, value: Vec<Node<Msg>>) -> Node<Msg> {
    let name = text(name).size(15.0).ink(Ink::Text3).width(NAMES);
    let mut all = vec![name];
    all.extend(value);
    row(all).gap(20.0).items(Align::Baseline).width(FILL)
}

/// Facts one below the other.
pub fn facts(rows: Vec<Node<Msg>>) -> Node<Msg> {
    column(rows).gap(14.0).width(FILL)
}

/// A small quiet title above a group.
pub fn group(words: impl Into<Words>) -> Node<Msg> {
    text(words).size(14.0).medium().ink(Ink::Text2).node()
}

/// What did not go as asked, if this is the page where it was asked for.
pub fn news(app: &Center) -> Option<Node<Msg>> {
    let n = app.news.as_ref().filter(|n| n.page == app.page)?;
    let mut all = vec![note(n.tone, &n.title, &n.detail)];
    if n.locked {
        let way = link(t("Memo’nun yetkisine bak", "See what Memo may do"), Msg::Go(Page::Memo)).framed().id("unlock");
        // In line with the words of the note, behind its bar.
        all.push(way.node().pad_each(LINE_FOCUS + 14.0, 0.0, 0.0, 0.0));
    }
    Some(column(all).gap(8.0).width(FILL).max_width(READABLE))
}

/// A row to choose: its words, and its round ground around them. A line below it leads to the next one.
pub fn choosable(words: Node<Msg>, ground: Ink, more: bool) -> Node<Msg> {
    let mut layers = vec![space().fill().back(ground).radius(ROUNDED), words.width(FILL).pad_xy(REACH, 12.0)];
    if more {
        let line = space().width(FILL).height(LINE_HAIRLINE).back(Ink::Hairline);
        layers.push(stack([line]).width(FILL).pad_xy(REACH, 0.0).at(Align::Start, Align::End));
    }
    stack(layers).width(FILL)
}

/// Such rows one below the other. Their words are in line with everything else, their grounds reach out.
pub fn choosables(rows: impl IntoIterator<Item = Node<Msg>>) -> Node<Msg> {
    column(rows).width(FILL).pad_each(-REACH, 0.0, -REACH, 0.0).max_width(READABLE)
}

/// The parts of a page, one below the other.
pub fn page(parts: impl IntoIterator<Item = Option<Node<Msg>>>) -> Node<Msg> {
    column(parts.into_iter().flatten()).gap(32.0).width(FILL)
}

/// On or off, as a word.
pub fn on_off(on: bool) -> Words {
    if on { t("Açık", "On") } else { t("Kapalı", "Off") }
}

/// A word for something nobody could tell.
pub fn unknown() -> Words {
    t("Bilinmiyor", "Unknown")
}

/// A number with its thousands apart: `12.480` in Turkish, `12,480` in English.
pub fn number(n: usize) -> Words {
    let digits = n.to_string();
    let apart = |sign: char| {
        let mut all = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                all.push(sign);
            }
            all.push(c);
        }
        all
    };
    t(apart('.'), apart(','))
}

/// Joins two texts with a comma.
pub fn both(a: Words, b: Words) -> Words {
    if b.is_empty() {
        return a;
    }
    if a.is_empty() {
        return b;
    }
    t(format!("{}, {}", a.tr, b.tr), format!("{}, {}", a.en, b.en))
}

/// A title as a sentence of its own.
pub fn sentence(title: &Words) -> Words {
    let end = |s: &str| if s.ends_with(['.', '?', '…']) || s.is_empty() { s.to_owned() } else { format!("{s}.") };
    t(end(title.tr.trim_end()), end(title.en.trim_end()))
}

/// Puts a word of either language into a sentence: `with("{} hazır.", "{} is ready.", name)`.
pub fn with(tr: &str, en: &str, words: &Words) -> Words {
    t(tr.replace("{}", words.get(Lang::Tr)), en.replace("{}", words.get(Lang::En)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_sentences_follow_each_language() {
        assert_eq!(number(12_480), t("12.480", "12,480"));
        assert_eq!((number(7), number(1_000_000)), (same("7"), t("1.000.000", "1,000,000")));
        assert_eq!(both(same("a"), Words::default()), same("a"));
        assert_eq!(with("{} hazır.", "{} is ready.", &t("Yeni", "New")), t("Yeni hazır.", "New is ready."));
        assert_eq!(sentence(&t("İndiriliyor", "Downloading… ")), t("İndiriliyor.", "Downloading…"));
    }
}
