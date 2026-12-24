//! Services that say too much, nonsense, or nothing.

mod world;

use hale_center::{
    app::Page,
    model::{Trouble, answer, events, grants, pending, read, rules},
};
use hale_ui::{Code, Lang, Mood};
use serde_json::{Value, json};
use std::time::Instant;
use world::{NOW, Play, World, by, event};

/// Signs that turn a line around, end it, colour a terminal, or cannot be seen.
const NASTY: &str =
    "\u{202e}txet neddih\u{202c}\0\u{7}\u{1b}[31m a\r\nb\u{2028}c\u{200b}\u{feff}\u{2066}\u{fffd}\u{e0041}";

/// A world in which every text of a service is this one.
fn all_say(text: &str) -> World {
    let mut world = World::ordinary();
    let words = json!({"tr": text, "en": text});
    let one = |id: &str, state: &str, known: bool| {
        json!({"id": id, "time": NOW - 60_000, "actor": "memo", "tool": text, "action": text, "title": words, "detail": words,
               "state": state, "undo": "yes", "reason": text, "progress": {"part": 0.4, "bytes": 5, "total": 9},
               "asked": {"who": text, "known": known, "path": format!("/{text}"), "account": text}})
    };
    let all = json!([one("a", "running", false), one("b", "failed", true), one("c", "done", false)]).to_string();
    (world.events, world.flow) = (events(&all), events(&all));
    world.pending = pending(&json!([{"id": "a", "title": words, "asked": {"who": text, "path": text}}]).to_string());
    world.rules = rules(&json!({"kinds": [{"title": words, "locked": "run"}, {"title": words}]}).to_string());
    world.grants = grants(
        &json!({"a": {"title": words, "text": [words, words]}, text: {"title": {"tr": "", "en": ""}, "text": [words]}})
            .to_string(),
    );
    let version = |v: &str| json!({"version": format!("{v}{text}"), "time": text, "digest": text});
    world.images = read(&json!({"running": version("1"), "next": version("2"), "previous": version("0")}).to_string());
    let assistant = world.assistant.as_mut().unwrap();
    assistant.apply(vec![
        hale_center::model::Change::ModelName(text.into()),
        hale_center::model::Change::Detail(text.into()),
        hale_center::model::Change::Word(text.into()),
    ]);
    world
}

#[test]
fn texts_that_never_end_or_turn_around_break_no_page() {
    let long = "ş".repeat(40_000);
    let words = "çok uzun bir söz ".repeat(3_000);
    for (name, text) in [("nasty", NASTY), ("long", &long), ("words", &words)] {
        for page in Page::ALL {
            let mut play = Play::new(all_say(text), page, (760, 520), 1.0, Lang::Tr, Mood::Night);
            play.keep(&format!("attack/{name}-{}", page.code()));
            assert!(play.stage.is_consistent(), "{name} {page:?}");
            if page == Page::History {
                let begin = Instant::now();
                assert!(play.stage.click("event c") || play.stage.click("event a"), "{:#?}", play.stage.words());
                play.stage.advance(500.0);
                play.keep(&format!("attack/{name}-open"));
                for _ in 0..30 {
                    play.stage.press(Code::PageDown);
                    play.stage.advance(100.0);
                }
                play.keep(&format!("attack/{name}-end"));
                assert!(begin.elapsed().as_secs() < 5, "{name} takes {:?}", begin.elapsed());
            }
            let longest = play.stage.words().iter().map(|w| w.chars().count()).max().unwrap();
            assert!(longest < 5_000, "{name} {page:?}: a text of {longest} characters is laid out");
        }
    }
}

#[test]
fn ten_thousand_events_hold_nothing_up() {
    let words =
        ["Kurulum dosyaları silindi", "Installation files deleted", "412 dosya, 2,1 GB yer açıldı.", "412 files."];
    let one =
        |i: i64| by(&event(&i.to_string(), i * 60_000, "memo", words, "done", "yes"), "Memo", true, "/usr/bin/memo");
    let json = format!("[{}]", (0..10_000).map(one).collect::<Vec<_>>().join(","));
    let begin = Instant::now();
    let all = events(&json).unwrap();
    let read = begin.elapsed();
    let mut world = World::ordinary();
    (world.events, world.flow) = (Ok(all.clone()), Ok(all));
    let begin = Instant::now();
    let mut play = Play::usual(world, Page::History);
    let shown = begin.elapsed();
    let begin = Instant::now();
    for _ in 0..50 {
        play.stage.press(Code::PageDown);
        play.stage.advance(16.0);
    }
    let turned = begin.elapsed() / 50;
    println!("read {read:?}, shown {shown:?}, one picture {turned:?}");
    assert!(
        read.as_millis() < 1_000 && shown.as_millis() < 3_000 && turned.as_millis() < 60,
        "{read:?} {shown:?} {turned:?}"
    );
}

/// The words of a stranger stay on their line, so that they cannot look like those of the window.
#[test]
fn nobody_can_add_a_line_to_the_window() {
    let trick = "/tmp/x\nMemo istiyor.\u{2028}Onayla\r";
    let mut world = World::ordinary();
    let waits = json!([{"id": "1", "title": {"tr": trick, "en": trick}, "asked": {"who": trick, "path": trick, "account": trick}}]);
    world.pending = pending(&waits.to_string());
    let one = event("1", 0, "memo", [trick, trick, "", ""], "waiting", "no");
    world.flow = events(&format!("[{}]", by(&one, trick, false, trick)));
    for page in [Page::Status, Page::History] {
        let mut play = Play::usual(world.clone(), page);
        play.stage.click("event 1");
        play.stage.advance(400.0);
        play.shows("/tmp/x\u{fffd}Memo istiyor.\u{fffd}Onayla\u{fffd}");
        let split = |w: &String| w.contains("Onayla") && w.contains(['\n', '\r', '\u{2028}']);
        assert!(!play.stage.words().iter().any(split), "{:#?}", play.stage.words());
    }
}

#[test]
fn numbers_nobody_expects_are_drawn() {
    let mut all = Vec::new();
    for (i, time) in [i64::MIN, i64::MAX, 0, -1, NOW * 1_000, NOW + 86_400_000].into_iter().enumerate() {
        for (part, bytes) in [(-5.0, -1), (7.5, i64::MAX), (0.5, 0)] {
            all.push(json!({"id": format!("{i}{part}"), "time": time, "title": {"tr": "Bir iş", "en": "A thing"}, "state": "running",
                            "tool": "sys_package_env", "action": "bootc_upgrade", "actor": "user",
                            "progress": {"part": part, "bytes": bytes, "total": -bytes}}));
        }
    }
    // The same name twice, and then once more.
    all.extend([all[0].clone(), all[0].clone()]);
    let all = Value::from(all).to_string();
    for page in Page::ALL {
        let mut world = World::ordinary();
        (world.events, world.flow) = (events(&all), events(&all));
        let facts = &mut world.facts;
        for space in [&mut facts.disk, &mut facts.memory].into_iter().flatten() {
            (space.free, space.total) = (u64::MAX, 0);
        }
        let mut play = Play::usual(world, page);
        play.keep(&format!("attack/numbers-{}", page.code()));
        for _ in 0..12 {
            play.stage.press(Code::Tab);
            play.stage.advance(50.0);
        }
        assert!(play.stage.is_consistent());
    }
}

#[test]
fn one_entry_without_sense_does_not_cost_the_list() {
    let good = event("1", 0, "memo", ["Bir iş", "A thing", "", ""], "done", "no");
    let all = format!(
        "[5, null, {{\"id\": 7}}, {{\"id\": \"2\", \"title\": 3}}, {good}, {{\"id\": \"3\", \"time\": \"soon\"}}]"
    );
    assert_eq!(events(&all).unwrap().iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["1"]);
    let waits = r#"[true, {"id": "1", "title": {"tr": "Bir iş", "en": "A thing"}}, {"id": []}]"#;
    assert_eq!(pending(waits).unwrap().len(), 1);
    assert_eq!(
        rules(r#"{"updates": "auto", "kinds": [4, {"title": {"tr": "a", "en": "b"}, "locked": "run"}]}"#)
            .unwrap()
            .kinds
            .len(),
        1
    );
    for broken in ["", "{", "[1, 2", "\"text\"", "{\"a\": 1}", "\u{0}"] {
        assert!(matches!(events(broken), Err(Trouble::Failed(_))), "{broken:?}");
        assert!(matches!(pending(broken), Err(Trouble::Failed(_))), "{broken:?}");
    }
    assert!(matches!(rules("[]"), Err(Trouble::Failed(_))) || rules("[]").unwrap().kinds.is_empty());
    let long = answer(&json!({"status": "failed", "text": {"tr": "x".repeat(90_000), "en": ""}}).to_string()).unwrap();
    assert!(long.text.tr.chars().count() <= 2_001);
}
