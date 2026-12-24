//! Görünüm: other looks to choose, and the way back to the default, which nobody takes by accident.

mod world;

use hale_center::{
    app::{Msg, Page},
    design::{self, Restyle},
    model::{Answer, Design, Hours, Status, Trouble},
    pages::look::{HOLD, Sure},
    work::{Ask, Deed, Told},
};
use hale_ui::{Code, Lang, Mood};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};
use world::{Play, World, answer};

fn page() -> Play {
    // High enough for the whole page: what can be pressed has to be in the window.
    let mut play = Play::new(World::ordinary(), Page::Look, (1000, 2200), 1.0, Lang::Tr, Mood::Night);
    play.asked();
    play
}

fn click(play: &mut Play, id: &str) {
    assert!(play.stage.click(id), "{id:?} cannot be pressed: {:#?}", play.stage.words());
    play.stage.advance(300.0);
}

fn restyled(play: &mut Play) -> Vec<Restyle> {
    let one = |(_, deed)| if let Deed::Restyle(r) = deed { Some(r) } else { None };
    play.deeds().into_iter().filter_map(one).collect()
}

#[test]
fn a_ready_look_is_taken_with_one_press_and_taken_back_at_once() {
    let mut play = page();
    for text in ["Lavanta", "Kağıt", "Fosfor", "Şimdiki", "Son değişiklikler"] {
        play.shows(text);
    }
    let (number, deed) = play.press("design kagit");
    assert_eq!(deed, Deed::Restyle(Restyle::Load("kagit".into())));
    play.shows("Görünüm değişiyor");
    // Nothing else is started meanwhile.
    play.stage.click("design cam");
    play.stage.click("hours day");
    assert_eq!(restyled(&mut play), []);
    play.tell(Told::Did(number, Ok(answer(Status::Ok, "20261224-1", ("“Kağıt” görünümü seçildi.", "x")))));
    play.shows("“Kağıt” görünümü seçildi.");
    // The page looks again, and haled is left asleep.
    let asked = play.asked();
    assert!(asked.contains(&Ask::Design) && !asked.contains(&Ask::Pending), "{asked:?}");
    let (_, deed) = play.press("take back");
    assert_eq!(deed, Deed::Restyle(Restyle::Undo("20261224-1".into())));
}

#[test]
fn night_and_day_are_a_choice() {
    let mut play = page();
    assert_eq!(play.world.borrow().design.as_ref().unwrap().hours, Some(Hours::Night));
    play.stage.click("hours night");
    assert_eq!(restyled(&mut play), [], "it is night already");
    let (_, deed) = play.press("hours auto");
    assert_eq!(deed, Deed::Restyle(Restyle::Hours(Hours::Auto)));
}

#[test]
fn an_older_change_says_that_it_takes_the_later_ones_along() {
    let mut play = page();
    let ids: Vec<String> = play.world.borrow().design.as_ref().unwrap().changes.iter().map(|c| c.id.clone()).collect();
    assert!(ids.len() >= 2);
    play.shows("Bundan öncesine dön");
    let (_, deed) = play.press(&format!("undo {}", ids[1]));
    assert_eq!(deed, Deed::Restyle(Restyle::Undo(ids[1].clone())));
}

#[test]
fn one_confirmation_is_not_enough() {
    let mut play = page();
    play.hides("Şu seçimlerin gidecek:");
    click(&mut play, "reset");
    // First: what is lost, in plain words.
    for text in ["Şu seçimlerin gidecek:", "Renkler", "Kısayolların", "Uygulamaların durduğu çizgi"] {
        play.shows(text);
    }
    play.keep("look/first");
    assert!(!play.stage.click("reset for good"), "the last button is there too early");
    click(&mut play, "go on");
    play.shows("Son adım");
    play.keep("look/last");
    assert_eq!(restyled(&mut play), [], "nothing has happened yet");
    // The last button does nothing when it is only pressed, however often.
    for _ in 0..8 {
        assert!(play.stage.click("reset for good"));
        play.stage.advance(60.0);
    }
    play.stage.press(Code::Enter);
    play.stage.advance(2.0 * f64::from(HOLD));
    assert_eq!(restyled(&mut play), []);
    // Held long enough it does.
    play.stage.hold(Code::Enter);
    play.stage.advance(f64::from(HOLD) * 0.7);
    assert_eq!(restyled(&mut play), []);
    play.stage.advance(f64::from(HOLD) * 0.5);
    play.stage.release(Code::Enter);
    play.stage.advance(100.0);
    assert_eq!(restyled(&mut play), [Restyle::Reset]);
}

#[test]
fn a_double_click_gets_nowhere() {
    let mut play = page();
    // As fast as a hand can, at every place that leads there, again and again.
    for _ in 0..5 {
        for id in ["reset", "reset", "go on", "go on", "reset for good", "reset for good"] {
            play.stage.click(id);
            play.stage.advance(20.0);
        }
    }
    assert_eq!(restyled(&mut play), []);
    // And two clicks at the same place never pass the first question and the second.
    let mut play = page();
    click(&mut play, "reset");
    assert_eq!(play.stage.app().look.sure, Sure::Told);
}

#[test]
fn every_way_out_starts_from_the_beginning() {
    for step in [Sure::Told, Sure::Read] {
        for out in ["key", "word", "page", "deed"] {
            let mut play = page();
            play.stage.engine().send(Msg::Sure(step));
            play.stage.advance(300.0);
            match out {
                "key" => play.stage.press(Code::Escape),
                "word" => click(&mut play, "keep"),
                "page" => {
                    click(&mut play, "page history");
                    click(&mut play, "page look");
                }
                _ => click(&mut play, "design cam"),
            }
            play.stage.advance(300.0);
            assert_eq!(play.stage.app().look.sure, Sure::No, "{step:?} {out}");
            assert!(!play.stage.click("reset for good"), "{step:?} {out}");
        }
    }
}

#[test]
fn who_changed_nothing_has_nothing_to_go_back_to() {
    let play = Play::new(World::empty(), Page::Look, (1000, 2200), 1.0, Lang::Tr, Mood::Day);
    play.shows("Hale’nin kendi görünümü");
    play.shows("Her şey zaten Hale’nin geldiği gibi.");
    play.hides("Varsayılana dön…");
    play.hides("Son değişiklikler");
}

#[test]
fn what_does_not_work_is_said_without_the_words_for_the_assistant() {
    let mut play = page();
    let (number, _) = play.press("design cam");
    play.tell(Told::Did(number, Err(Trouble::Failed(r#"[{"field":"icons","text":"there are no icons"}]"#.into()))));
    play.shows("Görünüm değişmedi.");
    play.hides("icons");
    // An older system without the program.
    let play = Play::usual(World::broken(), Page::Look);
    play.shows("Sistemin bu sürümünde görünümü değiştiren parça yok.");
}

/// A `hale-design` that keeps its state in a file: everything is as before after a reset is taken back.
fn fake(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("hale-center-look-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let state = dir.join("state");
    fs::write(&state, "mine\n").unwrap();
    let program = dir.join("hale-design");
    let text = format!(
        r#"#!/bin/sh
state='{}'
say() {{ printf '{{"ok":true,"id":"%s","text":{{"tr":"%s","en":"%s"}}}}' "$1" "$2" "$2"; }}
case "$1" in
show) if [ "$(tail -n 1 "$state")" = default ]; then echo '{{"choice":"night","design":{{"version":1}}}}'
      else echo '{{"choice":"night","design":{{"version":1,"name":"'"$(tail -n 1 "$state")"'","colors":{{}}}}}}'; fi ;;
list) echo '{{"designs":[]}}' ;;
history) echo '{{"history":[]}}' ;;
reset) echo default >> "$state"; say r-1 reset ;;
undo) [ "$2" = r-1 ] || {{ echo '{{"ok":false,"errors":[{{"field":"id","text":"no"}}]}}'; exit 1; }}
      sed -i '$d' "$state"; say u-1 undone ;;
apply) cat >> "$state"; echo >> "$state"; say a-1 applied ;;
load) echo "$2" >> "$state"; say l-1 loaded ;;
esac
"#,
        state.display()
    );
    fs::write(&program, text).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    (program, state)
}

#[test]
fn taking_the_reset_back_restores_everything() {
    let (program, _) = fake("reset");
    let before = design::look(&program).unwrap();
    assert!(!before.is_default());
    let Answer { status, snapshot_id, .. } = design::restyle(&program, &Restyle::Reset).unwrap();
    assert_eq!(status, Status::Ok);
    assert!(design::look(&program).unwrap().is_default());
    design::restyle(&program, &Restyle::Undo(snapshot_id)).unwrap();
    assert_eq!(design::look(&program).unwrap(), before);
    assert!(matches!(design::restyle(&program, &Restyle::Undo("gone".into())), Err(Trouble::Failed(_))));
}

#[test]
fn the_program_gets_what_it_understands() {
    let (program, state) = fake("words");
    design::restyle(&program, &Restyle::Hours(Hours::Auto)).unwrap();
    design::restyle(&program, &Restyle::Load("gün batımı".into())).unwrap();
    assert_eq!(fs::read_to_string(state).unwrap(), "mine\n{\"look\":\"auto\"}\ngün batımı\n");
    assert_eq!(design::look(&program.with_file_name("nothing")), Err(Trouble::Missing));
}

#[test]
fn the_real_answers_are_understood() {
    let d = Design::read(world::SHOW, world::LOOKS, world::CHANGES).unwrap();
    assert_eq!(d.ready.len(), 8);
    assert!(d.ready.iter().all(|r| !r.title.is_empty() && !r.about.is_empty()));
    assert_eq!(d.ready.iter().filter(|r| r.present).count(), 0, "the person went on from one of them");
    assert!(d.changes.iter().all(|c| c.time > 0 && !c.text.is_empty()));
    assert!(d.own.len() >= 4);
}

#[test]
fn a_look_changed_elsewhere_is_shown_at_once() {
    let mut play = page();
    let (number, _) = play.press("design kagit");
    let id = play.world.borrow().design.as_ref().unwrap().changes[0].id.clone();
    play.tell(Told::Did(number, Ok(answer(Status::Ok, &id, ("“Kağıt” görünümü seçildi.", "x")))));
    play.stage.advance(1000.0);
    play.asked();
    play.shows("“Kağıt” görünümü seçildi.");
    // The assistant goes back to the default.
    {
        let mut world = play.world.borrow_mut();
        let design = world.design.as_mut().unwrap();
        design.ready.iter_mut().for_each(|r| r.present = false);
        design.own.clear();
        let text = hale_ui::t("Hale'nin varsayılan görünümüne dönüldü.", "Back to the default.");
        design.changes.insert(0, hale_center::model::Restyled { id: "20261224-9".into(), time: 0, text });
    }
    play.tell(Told::NewLook);
    play.stage.advance(1000.0);
    assert!(play.asked().contains(&Ask::Design));
    play.shows("Hale’nin kendi görünümü");
    play.shows("Hale'nin varsayılan görünümüne dönüldü.");
    assert_eq!(play.stage.app().look.done, None, "it is no longer the last thing that was done");
    let (_, deed) = play.press("undo 20261224-9");
    assert_eq!(deed, Deed::Restyle(Restyle::Undo("20261224-9".into())));
}

#[test]
fn nobody_asks_for_a_look_that_is_not_shown() {
    let mut play = Play::new(World::ordinary(), Page::Status, (1000, 800), 1.0, Lang::Tr, Mood::Night);
    play.asked();
    play.stage.advance(1000.0);
    play.tell(Told::NewLook);
    play.stage.advance(1000.0);
    assert!(!play.asked().contains(&Ask::Design));
}

/// Hale Center wears the design as every window does. The files are what `hale-design` writes for the ready ones.
#[test]
fn the_page_works_in_every_design() {
    for (name, look, mood) in [
        ("lavanta", include_str!("looks/lavanta.json"), Mood::Night),
        ("kagit", include_str!("looks/kagit.json"), Mood::Day),
        ("fosfor", include_str!("looks/fosfor.json"), Mood::Night),
    ] {
        let mut play = Play::new(World::ordinary(), Page::Look, (1000, 1400), 1.0, Lang::Tr, mood);
        play.asked();
        play.keep(&format!("look/in-hale-{name}"));
        play.stage.follow(look, (760, 520));
        play.stage.advance(1000.0);
        play.keep(&format!("look/in-{name}"));
        play.shows("Hazır görünümler");
        let (_, deed) = play.press("design cam");
        assert_eq!(deed, Deed::Restyle(Restyle::Load("cam".into())), "{name}");
    }
}
