//! Memo: what it may do, and the brake.

mod world;

use hale_center::{
    app::Page,
    bus::Heard,
    model::{Change, Known, Mode, Status, Trouble, Verdict},
    work::{Deed, Told},
};
use hale_ui::{Code, Lang, Mood};
use world::{Play, World, answer, waiting};

fn page() -> Play {
    let mut play = Play::usual(World::ordinary(), Page::Memo);
    play.asked();
    play
}

/// What haled says to somebody who does not administer the computer.
fn guests_world() -> World {
    let mut world = World::ordinary();
    let kinds = &mut world.rules.as_mut().unwrap().kinds;
    for kind in kinds.iter_mut().filter(|k| k.locked == Verdict::Refuse || k.title.en.contains("apps")) {
        (kind.locked, kind.hybrid, kind.autonomous) = (Verdict::Refuse, Verdict::Refuse, Verdict::Refuse);
    }
    world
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
fn the_words_of_the_table_are_explained() {
    let approval = [
        [
            "Onay ister yazan işlerde Enter’ı basılı tutman yeter.",
            "Ekran kilitlendikten sonraki ilk onay parolanı da ister.",
        ],
        [
            "Where it asks you, holding Enter is enough.",
            "The first approval after the screen was locked needs your password too.",
        ],
    ];
    let guests = ["Bu hesap bilgisayarın yöneticisi değil.", "Only an administrator can ask for what it may not do."];
    for guest in [false, true] {
        for (i, (lang, mood)) in [(Lang::Tr, Mood::Night), (Lang::En, Mood::Day)].into_iter().enumerate() {
            let world = if guest { guests_world() } else { World::ordinary() };
            let mut play = Play::new(world, Page::Memo, (1000, 720), 1.0, lang, mood);
            approval[i].iter().for_each(|sentence| play.shows(sentence));
            assert_eq!(play.has(guests[i]), guest);
            (0..4).for_each(|_| play.stage.press(Code::PageDown));
            play.stage.advance(700.0);
            play.keep(&format!("memo/rules-{}-{}", if guest { "guest" } else { "admin" }, lang.code()));
        }
    }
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
fn somebody_who_may_not_let_go_is_told_who_may() {
    let mut play = Play::usual(guests_world(), Page::Memo);
    play.asked();
    play.shows("Daha serbestini yalnızca bilgisayarın yöneticisi seçebilir.");
    // Everybody can pull the brake.
    let (job, deed) = play.press("brake");
    assert_eq!(deed, Deed::Stop);
    play.world.borrow_mut().mode = Ok(Mode::Locked);
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "", ("", "")))));
    play.shows("Yalnızca bilgisayarın yöneticisi yeniden açabilir.");
    play.hides("onay ekranı parolanı ister");
    // haled decides, not this program.
    let (job, deed) = play.press("brake");
    assert_eq!(deed, Deed::Mode(Mode::Hybrid));
    let text =
        ("Bunu yalnızca bilgisayarın yöneticisi yapabilir.", "Only an administrator of this computer can do this.");
    play.tell(Told::Did(job, Ok(answer(Status::Denied, "", text))));
    play.shows(text.0);
    play.shows("Kapalı");
    play.keep("memo/locked-guest");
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
    play.tell(Told::Heard(Heard::Assistant(vec![Change::Mood(Mood::Day), Change::State("idle".into())])));
    play.keep("memo/day");
    assert_eq!(play.stage.app().assistant.get().unwrap().mood, Some(Mood::Day));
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

#[test]
fn a_permission_of_a_widget_can_be_taken_back() {
    let mut play = Play::new(World::ordinary(), Page::Memo, (1000, 1500), 1.0, Lang::Tr, Mood::Night);
    play.hides("İzin verdiğin parçalar");
    play.stage.advance(1_000.0);
    play.change(Heard::Grants, |w| w.grants = Ok(world::allowed()));
    play.shows("İzin verdiğin parçalar");
    play.shows("Döviz");
    play.shows("Takvimini okuyabilir. Değiştiremez, internete gönderemez.");
    let (job, deed) = play.press("revoke ajanda");
    assert_eq!(deed, Deed::Revoke("ajanda".into()));
    play.stage.click("revoke ajanda");
    assert!(play.deeds().is_empty(), "once is enough");
    // The system says no: it stays, and the page says so.
    play.tell(Told::Did(job, Ok(answer(Status::Failed, "", ("Olmadı.", "It did not work.")))));
    play.shows("İzin geri alınamadı.");
    play.shows("Bugün");
    // It works.
    play.stage.advance(1_000.0);
    let (job, _) = play.press("revoke ajanda");
    play.world.borrow_mut().grants.as_mut().unwrap().remove(0);
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "", ("", "")))));
    play.stage.advance(1_000.0);
    play.hides("Bugün");
    play.shows("Döviz");
    // A haled that knows no permissions is no reason for a word about it.
    play.change(Heard::Grants, |w| w.grants = Err(Trouble::Unknown));
    play.stage.advance(1_000.0);
    play.hides("İzin verdiğin parçalar");
}

#[test]
fn permissions_read_well_in_both_languages() {
    for (lang, mood) in [(Lang::Tr, Mood::Night), (Lang::En, Mood::Day)] {
        let usual = World { grants: Ok(world::allowed()), ..World::ordinary() };
        for (name, world) in [("usual", usual), ("long", World::long())] {
            let mut play = Play::new(world, Page::Memo, (1000, 1500), 1.0, lang, mood);
            play.stage.advance(700.0);
            play.keep(&format!("memo/grants-{name}-{}", lang.code()));
            assert!(play.stage.is_consistent());
        }
    }
}
