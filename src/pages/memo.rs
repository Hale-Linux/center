//! Memo: what the assistant may do, and how to stop it.

use crate::{
    app::{Center, Msg, Step, parts},
    model::{Assistant, Known, Mode, Rules, Verdict},
    pages::{grants, helpers, status},
    work::Deed,
};
use hale_ui::{
    Color, Words,
    prelude::*,
    pressable,
    tokens::{LINE_FOCUS, LINE_HAIRLINE},
};

/// The distance of words to the edge of a row that can be pressed.
const INSET: f32 = 20.0;

impl Mode {
    /// What the person calls it.
    pub fn name(self) -> Words {
        match self {
            Mode::Locked => t("Kilitli", "Locked"),
            Mode::Hybrid => t("Onayınla", "With your approval"),
            Mode::Autonomous => t("Serbest", "On its own"),
        }
    }

    /// The same as the title of a column.
    fn short(self) -> Words {
        match self {
            Mode::Hybrid => t("Onayınla", "Approval"),
            _ => self.name(),
        }
    }

    /// What it means.
    fn meaning(self) -> Words {
        match self {
            Mode::Locked => t(
                "Sisteme dokunamaz. Uygulama kurmak ya da sesi açmak için bile sana sorar.",
                "It cannot touch the system. It asks you even before it installs an app or changes the sound.",
            ),
            Mode::Hybrid => t(
                "Sistemi değiştirmeden önce sorar, onay ekranında sen izin verirsin.",
                "It asks before it changes the system, and you allow it on the approval screen.",
            ),
            Mode::Autonomous => t(
                "Geri alınabilen her şeyi sormadan yapar. Geri alınamayanlar için parolanı ister.",
                "It does everything that can be undone without asking. For the rest it needs your password.",
            ),
        }
    }

    /// The sentence of the page while it is in force.
    fn sentence(self) -> Words {
        match self {
            Mode::Locked => t("Memo sisteme dokunamaz.", "Memo cannot touch the system."),
            Mode::Hybrid => {
                t("Memo sistemi değiştirmeden önce sana sorar.", "Memo asks you before it changes the system.")
            }
            Mode::Autonomous => {
                t("Memo sistemi sana sormadan değiştirebilir.", "Memo can change the system without asking you.")
            }
        }
    }
}

impl Verdict {
    fn words(self) -> Words {
        match self {
            Verdict::Run => t("Kendi yapar", "Does it"),
            Verdict::Hold => t("Onay ister", "Asks you"),
            Verdict::Password => t("Parola ister", "Password"),
            Verdict::Refuse => t("Yapamaz", "May not"),
            Verdict::Other => parts::unknown(),
        }
    }
}

/// Draws the page.
pub fn draw(app: &Center, env: &Env) -> Node<Msg> {
    let (title, more) = match &app.mode {
        Known::Yes(mode) => (mode.sentence(), Words::default()),
        Known::No(why) => {
            (t("Memo’nun yetkisi şu an görünmüyor.", "What Memo may do cannot be shown right now."), why.words())
        }
        Known::Asked => (same("Memo"), Words::default()),
    };
    let known = app.mode.get().is_some();
    let modes = known.then(|| {
        let hint = if is_guest(app) {
            t(
                "Daha sıkı bir düzey hemen geçerli olur. Daha serbestini yalnızca bilgisayarın yöneticisi seçebilir.",
                "A stricter level applies at once. Only an administrator of the computer can choose a freer one.",
            )
        } else {
            t(
                "Daha sıkı bir düzey hemen geçerli olur. Daha serbest bir düzey için onay ekranı parolanı ister.",
                "A stricter level applies at once. For a freer one the approval screen asks for your password.",
            )
        };
        let hint = text(hint).size(14.0).ink(Ink::Text3).max_width(parts::READABLE);
        let name = parts::group(t("Ne kadar serbest?", "How much it may do"));
        column([name, modes(app), hint]).gap(12.0).width(FILL)
    });
    // The switch brings a distance of its own above and below.
    let facts = [Some(about(&app.assistant)), known.then(|| brake(app, env)), modes];
    parts::page([
        Some(parts::opening(env, title, more)),
        parts::news(app),
        Some(column(facts.into_iter().flatten()).gap(18.0).width(FILL)),
        helpers::draw(app),
        grants::draw(app),
        known.then(|| table(app, env)),
    ])
}

/// Whether the person does not administer this computer.
fn is_guest(app: &Center) -> bool {
    app.rules.get().is_some_and(Rules::is_for_guest)
}

/// Whether the assistant is there, and with which model.
fn about(assistant: &Known<Assistant>) -> Node<Msg> {
    if let Some((name, a)) = assistant.get().and_then(|a| Some((a.other()?, a))) {
        let memo = if a.ready { t("Arkada bağlı", "Connected behind it") } else { status::assistant(assistant) };
        return parts::facts(vec![
            parts::fact(t("Yanıtlayan", "Answers"), same(name.to_owned())),
            parts::fact("Memo", memo),
        ]);
    }
    let mut rows = vec![parts::fact("Memo", status::assistant(assistant))];
    if let Some(a) = assistant.get().filter(|a| a.configured) {
        let kind = match a.model_kind.as_str() {
            "free" => t("Ücretsiz", "Free"),
            "key" => t("Kendi anahtarınla", "With your own key"),
            "local" => t("Bu bilgisayarda çalışıyor", "Runs on this computer"),
            _ => Words::default(),
        };
        let model = parts::both(kind, same(a.model_name.clone()));
        if !model.is_empty() {
            rows.push(parts::fact(t("Model", "Model"), model));
        }
    }
    parts::facts(rows)
}

/// The emergency brake: off stops everything the assistant is doing, at once.
fn brake(app: &Center, env: &Env) -> Node<Msg> {
    let locked = app.mode == Known::Yes(Mode::Locked);
    let stopping = app.jobs.iter().any(|j| j.deed == Deed::Stop);
    let deed = if locked { Deed::Mode(Mode::Hybrid) } else { Deed::Stop };
    let words = if locked && is_guest(app) {
        t(
            "Yalnızca bilgisayarın yöneticisi yeniden açabilir.",
            "Only an administrator of the computer can turn it on again.",
        )
    } else if locked {
        t(
            "Yeniden açmak için onay ekranı parolanı ister.",
            "To turn it on again, the approval screen asks for your password.",
        )
    } else {
        t(
            "Kapatınca süren işleri hemen durur, bekleyen istekleri iptal olur.",
            "Turning it off stops what it is doing at once and cancels what it is asking for.",
        )
    };
    let switch = toggle(
        "brake",
        t("Memo’nun sisteme erişimi", "Memo’s access to the system"),
        !locked && !stopping,
        Msg::Do(deed),
    )
    .detail(words)
    .enabled(!stopping && app.wanted_mode().is_none());
    // The switch keeps a distance to its own edges; its words and its ring belong in line with everything
    // else, so it sticks out at both sides.
    switch.width(parts::READABLE.min(parts::room(env)) + 2.0 * INSET).shift(-INSET, 0.0)
}

/// The three levels. The one in force has the heavy line at its side.
fn modes(app: &Center) -> Node<Msg> {
    let wanted = app.wanted_mode();
    let waits = app.jobs.iter().any(|j| matches!(j.deed, Deed::Mode(_)) && j.step == Step::Waiting);
    let now = app.mode.get().copied();
    let rows = Mode::ALL.into_iter().map(move |mode| {
        let chosen = now == Some(mode);
        let asked = waits && wanted == Some(mode);
        let on = (!chosen && wanted.is_none()).then_some(Msg::Do(Deed::Mode(mode)));
        pressable(&*format!("mode {}", mode.code()), on, move |look| {
            let name = text(mode.name());
            let name = if chosen { name.strong() } else { name.medium() };
            let mut head = vec![name.node()];
            if asked {
                head.push(text(state_word(RingState::Waiting)).size(14.0).ink(Ink::Text2).node());
            }
            let words = column([
                row(head).gap(12.0).items(Align::Baseline),
                text(mode.meaning()).size(15.0).ink(Ink::Text2).node(),
            ]);
            let back = match (look.focused, look.hovered) {
                (true, _) => Ink::Selection,
                (_, true) if !chosen => Ink::Hairline,
                _ => Ink::Raw(Color::CLEAR),
            };
            let mut layers = vec![words.gap(3.0).width(FILL).pad_xy(INSET, 12.0)];
            if mode != Mode::Autonomous {
                layers.push(space().width(FILL).height(LINE_HAIRLINE).back(Ink::Hairline).at(Align::Start, Align::End));
            }
            if chosen {
                layers.push(space().width(LINE_FOCUS).height(FILL).back(Ink::Accent));
            }
            stack(layers).width(FILL).back(back)
        })
        .width(FILL)
    });
    column(rows).width(FILL).max_width(parts::READABLE)
}

/// What happens for every kind of action, for each level side by side.
fn table(app: &Center, env: &Env) -> Node<Msg> {
    let title = parts::group(t("Neyi nasıl yapar?", "What it does, and how"));
    let quiet = |words: Words| text(words).size(15.0).ink(Ink::Text2).max_width(parts::READABLE);
    let rules = match &app.rules {
        Known::Yes(rules) if !rules.kinds.is_empty() => rules,
        Known::Asked => return space().height(1.0),
        _ => {
            let words = t(
                "Sistemin bu sürümü işlerin ayrıntısını gösteremiyor.",
                "This version of the system cannot show the details of every kind of action.",
            );
            return column([title, quiet(words)]).gap(12.0).width(FILL);
        }
    };
    let mut all = vec![title, rows(rules, app.mode.get().copied(), env)];
    if is_guest(app) {
        all.push(quiet(t(
            "Bu hesap bilgisayarın yöneticisi değil. Yapamaz yazan işleri yalnızca bir yönetici isteyebilir.",
            "This account does not administer the computer. Only an administrator can ask for what it may not do.",
        )));
    }
    let hints = [
        t("Onay ister yazan işlerde Enter’ı basılı tutman yeter.", "Where it asks you, holding Enter is enough."),
        t(
            "Ekran kilitlendikten sonraki ilk onay parolanı da ister.",
            "The first approval after the screen was locked needs your password too.",
        ),
    ];
    all.push(column(hints.map(|h| text(h).size(14.0).ink(Ink::Text3).max_width(parts::READABLE))));
    column(all).gap(12.0).width(FILL).max_width(760.0)
}

fn rows(rules: &Rules, now: Option<Mode>, env: &Env) -> Node<Msg> {
    let wide = if parts::is_narrow(env) { 88.0 } else { 116.0 };
    let line = |first: Node<Msg>, cells: [Node<Msg>; 3]| {
        let mut all = vec![first.width(FILL)];
        all.extend(cells.map(|c| c.width(wide)));
        row(all).gap(12.0).items(Align::Baseline).width(FILL)
    };
    let head = Mode::ALL.map(|m| {
        let words = text(m.short()).size(14.0);
        if now == Some(m) { words.strong().node() } else { words.medium().ink(Ink::Text2).node() }
    });
    let mut all = vec![line(space(), head).pad_each(0.0, 0.0, 0.0, 8.0), rule()];
    for kind in &rules.kinds {
        let cells = Mode::ALL.map(|m| {
            let words = text(kind.verdict(m).words()).size(14.0);
            if now == Some(m) { words.medium().node() } else { words.ink(Ink::Text3).node() }
        });
        all.push(line(text(&kind.title).size(15.0).node(), cells).pad_xy(0.0, 9.0));
        all.push(rule());
    }
    column(all).width(FILL)
}

/// What the assistant is doing.
pub fn activity(app: &Center) -> Option<(RingState, Words, Words)> {
    let a = app.assistant.get().filter(|a| a.configured)?;
    let state = match a.state.as_str() {
        "working" => RingState::Working,
        "waiting" => RingState::Waiting,
        _ => return None,
    };
    Some((state, same(a.word.clone()), same(a.detail.clone())))
}

/// The main action: talk to it, or set it up.
pub fn actions(app: &Center) -> Vec<Node<Msg>> {
    let Some(a) = app.assistant.get() else { return Vec::new() };
    let words = if a.configured { t("Memo’yu aç", "Open Memo") } else { t("Memo’yu kur", "Set up Memo") };
    vec![action(words, Msg::Do(Deed::OpenAssistant)).node()]
}
