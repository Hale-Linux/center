//! Memo: what it may do, and the brake.

mod world;

use hale_center::{
    app::Page,
    bus::Heard,
    model::{Change, Known, Mode, Status, Trouble},
    work::{Deed, Told},
};
use world::{Play, World, answer, waiting};

fn page() -> Play {
    let mut play = Play::usual(World::ordinary(), Page::Memo);
    play.asked();
    play
}

#[test]
fn every_kind_of_action_is_shown_for_every_level() {
    let play = page();
    play.shows("Memo sistemi değiştirmeden önce sana sorar.");
    play.shows("Ücretsiz, Llama 3.3 70B");
    let words = play.stage.words();
    let at = words.iter().position(|w| w == "Güvenlik duvarı").expect("the kind is in the table");
    assert_eq!(words[at..at + 4], ["Güvenlik duvarı", "Yapamaz", "Onay ister", "Kendi yapar"]);
}

#[test]
fn a_freer_level_needs_the_password_and_a_stricter_one_applies_at_once() {
    let mut play = page();
    let (job, deed) = play.press("mode autonomous");
    assert_eq!(deed, Deed::Mode(Mode::Autonomous));
    play.world.borrow_mut().pending =
        Ok(waiting(&[("30", "Memo sistemi sormadan değiştirebilecek", "Memo will be able to change the system")]));
    play.tell(Told::Did(job, Ok(answer(Status::PendingApproval, "30", ("", "")))));
    assert_eq!(play.deeds(), [(0, Deed::ShowApproval)], "the approval screen opens by itself");
    play.shows("Onayını bekliyor");
    // Until then nothing has changed, and nothing else can be chosen.
    play.shows("Memo sistemi değiştirmeden önce sana sorar.");
    assert!(play.stage.click("mode locked") && play.deeds().is_empty());
    play.keep("memo/raising");

    // Refused: everything as before.
    let text = ("İzin vermedin, Memo’nun yetkisi aynı kaldı.", "You did not allow it.");
    play.world.borrow_mut().pending = Ok(Vec::new());
    play.tell(Told::Did(job, Ok(answer(Status::Denied, "30", text))));
    play.shows(text.0);
    play.shows("Memo sistemi değiştirmeden önce sana sorar.");

    // Allowed.
    let (job, _) = play.press("mode autonomous");
    play.tell(Told::Did(job, Ok(answer(Status::PendingApproval, "31", ("", "")))));
    play.shows("Onayını bekliyor");
    play.world.borrow_mut().mode = Ok(Mode::Autonomous);
    play.tell(Told::Heard(Heard::Mode));
    play.hides("Onayını bekliyor");
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "31", ("", "")))));
    play.shows("Memo sistemi sana sormadan değiştirebilir.");
    play.hides(text.0);

    let (job, deed) = play.press("mode hybrid");
    assert_eq!(deed, Deed::Mode(Mode::Hybrid));
    play.world.borrow_mut().mode = Ok(Mode::Hybrid);
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "", ("", "")))));
    play.shows("Memo sistemi değiştirmeden önce sana sorar.");
}

#[test]
fn the_brake_stops_everything_and_lets_go_only_with_the_password() {
    let mut play = page();
    let (job, deed) = play.press("brake");
    assert_eq!(deed, Deed::Stop);
    play.world.borrow_mut().mode = Ok(Mode::Locked);
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "", ("", "")))));
    play.shows("Memo sisteme dokunamaz.");
    play.shows("Kapalı");
    play.keep("memo/locked");
    assert_eq!(play.press("brake").1, Deed::Mode(Mode::Hybrid));
}

#[test]
fn a_brake_that_did_not_work_is_said_loudly() {
    let mut play = page();
    let (job, _) = play.press("brake");
    play.tell(Told::Did(job, Err(Trouble::Silent)));
    play.shows("Memo durdurulamadı.");
    play.shows(&Trouble::Silent.words().tr);
    play.keep("memo/not-stopped");
}

#[test]
fn an_assistant_that_is_not_set_up_can_be_set_up() {
    let mut play = Play::usual(World::empty(), Page::Memo);
    play.shows("Henüz kurulmadı");
    play.shows("Memo’yu kur");
    play.shows("Sistemin bu sürümü işlerin ayrıntısını gösteremiyor.");
    assert_eq!(play.press("action").1, Deed::OpenAssistant);
}

#[test]
fn what_the_assistant_does_and_the_colours_follow_the_session() {
    let mut play = page();
    let now =
        vec![Change::State("working".into()), Change::Word("Kayıtları okuyor".into()), Change::Detail("1/4".into())];
    play.tell(Told::Heard(Heard::Assistant(now)));
    play.shows("Kayıtları okuyor");
    play.tell(Told::Heard(Heard::Assistant(vec![Change::Mood(hale_ui::Mood::Day), Change::State("idle".into())])));
    play.keep("memo/day");
    assert_eq!(play.stage.app().assistant.get().unwrap().mood, Some(hale_ui::Mood::Day));
}

#[test]
fn without_the_services_nothing_can_be_pressed_by_mistake() {
    let mut play = Play::usual(World::broken(), Page::Memo);
    play.shows("Memo’nun yetkisi şu an görünmüyor.");
    play.shows("Yanıt vermiyor");
    for id in ["brake", "mode locked", "mode hybrid", "mode autonomous", "action"] {
        assert!(!play.stage.click(id), "{id} is there");
    }
    assert!(matches!(play.stage.app().mode, Known::No(_)));
}
