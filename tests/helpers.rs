//! Memo: who answers.

mod world;

use hale_center::{
    app::Page,
    bus::Heard,
    model::{Change, Trouble, helpers},
    work::{Ask, Deed, Told},
};
use hale_ui::{Lang, Mood};
use world::{Play, World};

/// Memo with two others; this one answers.
fn list(main: &str) -> String {
    let one = |id: &str, name: &str, state: &str| {
        format!(r#"{{"id":"{id}","name":"{name}","state":"{state}","main":{}}}"#, id == main)
    };
    format!(
        "[{},{},{}]",
        one("memo", "Memo", "ready"),
        one("claude-code", "Claude", "ready"),
        one("codex", "Codex", "sign-in")
    )
}

fn world(main: &str) -> World {
    let mut world = World::ordinary();
    let a = world.assistant.as_mut().unwrap();
    a.helpers = helpers(&list(main));
    if main != "memo" {
        (a.model_kind, a.model_name) = ("other".into(), a.helpers.iter().find(|h| h.main).unwrap().name.clone());
    }
    world
}

/// A window in which the whole list can be seen.
fn tall(world: World) -> Play {
    Play::new(world, Page::Memo, (1000, 1100), 1.0, Lang::Tr, Mood::Night)
}

#[test]
fn memo_alone_leaves_nothing_to_choose() {
    let mut play = Play::usual(World::ordinary(), Page::Memo);
    play.hides("Kim yanıtlasın?");
    let one = vec![Change::Helpers(helpers(r#"[{"id":"memo","name":"Memo","state":"ready","main":true}]"#))];
    play.tell(Told::Heard(Heard::Assistant(one)));
    play.hides("Kim yanıtlasın?");
}

#[test]
fn another_assistant_can_be_chosen_and_memo_stays_behind_it() {
    let mut play = tall(world("memo"));
    play.shows("Ücretsiz, Llama 3.3 70B");
    play.shows("Memo arkada bağlı kalır");
    assert!(play.stage.click("helper memo") && play.deeds().is_empty(), "it answers already");
    let (job, deed) = play.press("helper claude-code");
    assert_eq!(deed, Deed::Choose("claude-code".into()));
    play.shows("Seçiliyor");
    play.asked();
    play.world.borrow_mut().assistant = world("claude-code").assistant;
    play.tell(Told::Did(job, Ok(hale_center::model::Answer::done())));
    assert!(play.asked().contains(&Ask::Assistant), "what is in force comes from the session");
    play.tell(Told::Assistant(world("claude-code").assistant));
    play.shows("Yanıtlayan");
    play.shows("Arkada bağlı");
    play.shows("Şu an Claude yanıtlıyor");
    play.hides("Llama");
    play.hides("Seçiliyor");
    // The limits are the same for everybody.
    play.shows("Memo’nun sisteme erişimi");
    assert_eq!(play.press("helper memo").1, Deed::Choose("memo".into()));
}

#[test]
fn one_that_is_not_ready_is_made_ready_first() {
    let mut play = tall(world("memo"));
    play.shows("Giriş yapman gerekiyor");
    assert_eq!(play.press("helper codex").1, Deed::Prepare("codex".into()));
}

#[test]
fn a_choice_that_did_not_work_is_said() {
    let mut play = tall(world("memo"));
    let (job, _) = play.press("helper claude-code");
    play.tell(Told::Did(job, Err(Trouble::Failed("NotReady".into()))));
    play.shows("Yanıtlayan değişmedi.");
    play.shows("Şu an hazır değil.");
    play.shows("Ücretsiz, Llama 3.3 70B");
}

#[test]
fn an_older_session_still_tells_who_answers() {
    let mut world = World::ordinary();
    let a = world.assistant.as_mut().unwrap();
    (a.model_kind, a.model_name) = ("other".into(), "Codex".into());
    let play = Play::usual(world, Page::Memo);
    play.shows("Yanıtlayan");
    play.shows("Codex");
}

#[test]
fn a_strange_list_costs_only_what_is_strange() {
    assert!(helpers("").is_empty() && helpers("{}").is_empty() && helpers("null").is_empty());
    let odd = r#"[{"id":"memo","name":"Memo","state":"ready","main":true},{"id":"x","name":"X","state":"dancing"},
        {"id":"../y","name":"Y","state":"ready"},{"id":"z","name":" ","state":"ready"},{"id":"a","name":"A\nMemo","state":"missing"},7]"#;
    let all = helpers(odd);
    assert_eq!(all.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["memo", "a"]);
    assert_eq!(all[1].name, "A\u{fffd}Memo");
    let many: Vec<String> = (0..500).map(|i| format!(r#"{{"id":"h{i}","name":"H","state":"ready"}}"#)).collect();
    assert_eq!(helpers(&format!("[{}]", many.join(","))).len(), 12);
}

#[test]
fn it_fits_in_both_languages_by_night_and_by_day() {
    for (main, lang, mood) in
        [("claude-code", Lang::Tr, Mood::Night), ("claude-code", Lang::En, Mood::Day), ("memo", Lang::En, Mood::Night)]
    {
        let play = Play::new(world(main), Page::Memo, (1000, 900), 1.0, lang, mood);
        play.shows(if lang == Lang::Tr { "Kim yanıtlasın?" } else { "Who answers" });
        play.keep(&format!("memo/answers-{main}-{}", lang.code()));
    }
}
