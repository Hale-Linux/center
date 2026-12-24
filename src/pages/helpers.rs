//! Who answers: Memo itself or another assistant that Memo runs.

use crate::{
    app::{Center, Msg, parts},
    model::{Assistant, Helper, Standing},
    work::Deed,
};
use hale_ui::{Color, Words, prelude::*, pressable, tokens::LINE_FOCUS};

/// The distance of words to the edge of a row that can be pressed.
const INSET: f32 = 20.0;

/// The list to choose from. Without another assistant there is nothing to choose.
pub fn draw(app: &Center) -> Option<Node<Msg>> {
    let a = app.assistant.get().filter(|a| a.helpers.len() > 1)?;
    let wanted = app.jobs.iter().find_map(|j| if let Deed::Choose(id) = &j.deed { Some(id.as_str()) } else { None });
    let rows = a.helpers.iter().map(|h| line(h, wanted)).collect::<Vec<_>>();
    let quiet = |words: Words| text(words).size(14.0).ink(Ink::Text3).max_width(parts::READABLE);
    Some(
        column([
            parts::group(t("Kim yanıtlasın?", "Who answers")),
            column(rows).width(FILL).max_width(parts::READABLE),
            quiet(meaning(a)),
            quiet(t(
                "Seçimin yeni sohbetler için geçerlidir. Süren sohbetler başladığı yardımcıyla devam eder.",
                "Your choice is for new chats. A chat that has begun stays with the assistant it began with.",
            )),
        ])
        .gap(12.0)
        .width(FILL),
    )
}

/// What it means that this one answers.
fn meaning(a: &Assistant) -> Words {
    match a.other() {
        Some(name) => parts::with(
            "Şu an {} yanıtlıyor, yazdıkların oraya gider. Memo arkada bağlı kalır: sistemi değiştiren işler yine Memo’dan ve bu sayfadaki sınırlardan geçer.",
            "{} answers now, and what you write goes there. Memo stays connected behind it: whatever changes the system still goes through Memo and the limits on this page.",
            &same(name.to_owned()),
        ),
        None => t(
            "Başka bir yardımcı seçsen de Memo arkada bağlı kalır ve bu sayfadaki sınırlar geçerli olur.",
            "If you choose another assistant, Memo stays connected behind it and the limits on this page still apply.",
        ),
    }
}

/// One assistant. A press chooses it, or opens the place where it is made ready.
fn line(h: &Helper, wanted: Option<&str>) -> Node<Msg> {
    let (chosen, ready) = (h.main, h.state == Standing::Ready);
    let deed = if ready { Deed::Choose(h.id.clone()) } else { Deed::Prepare(h.id.clone()) };
    let on = ((!chosen || !ready) && wanted.is_none()).then_some(Msg::Do(deed));
    let state = match (h.state, chosen) {
        _ if wanted == Some(h.id.as_str()) => t("Seçiliyor", "Being chosen"),
        (Standing::Ready, true) => t("Yanıtlıyor", "Answers"),
        (Standing::Ready, false) => t("Hazır", "Ready"),
        (Standing::SignIn, _) if h.id == "memo" => t("Henüz kurulmadı", "Not set up yet"),
        (Standing::SignIn, _) => t("Giriş yapman gerekiyor", "You need to sign in"),
        (Standing::Missing, _) => t("Kurulu değil", "Not installed"),
    };
    let name = same(h.name.clone());
    pressable(&*format!("helper {}", h.id), on, move |look| {
        let name = text(name.clone());
        let name = if chosen { name.strong() } else { name.medium() };
        let words = row([name.width(FILL), text(state.clone()).size(15.0).ink(Ink::Text2).node()]);
        let back = match (look.focused, look.hovered) {
            (true, _) => Ink::Selection,
            (_, true) if !chosen || !ready => Ink::Hairline,
            _ => Ink::Raw(Color::CLEAR),
        };
        let mut layers = vec![words.gap(20.0).items(Align::Baseline).width(FILL).pad_xy(INSET, 12.0)];
        if chosen {
            layers.push(space().width(LINE_FOCUS).height(FILL).back(Ink::Accent));
        }
        stack(layers).width(FILL).back(back)
    })
    .width(FILL)
}
