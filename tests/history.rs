//! Geçmiş: what was done, by whom, and how to take it back.

mod world;

use hale_center::{
    app::Page,
    bus::Heard,
    model::{State, Status, Trouble},
    work::{Ask, Deed, Source, Told},
};
use hale_ui::Code;
use world::{Play, World, about_image, answer, by, event, list};

fn page() -> Play {
    let mut play = Play::usual(World::ordinary(), Page::History);
    play.asked();
    play
}

#[test]
fn events_stand_below_their_day_with_the_one_who_did_them() {
    let play = page();
    let words = play.stage.words();
    let at = |text: &str| words.iter().position(|w| w == text).unwrap_or_else(|| panic!("{text} is not there"));
    let order = [
        "Bugün",
        "Belgeler yedekleniyor",
        "Bluetooth yeniden başlatıldı",
        "Dün",
        "Sistem güncellendi",
        "14 Kasım Cumartesi",
        "GIMP kuruldu",
    ];
    assert!(order.windows(2).all(|w| at(w[0]) < at(w[1])), "{words:#?}");
    for who in ["Memo", "Sen", "Sistem"] {
        play.shows(who);
    }
}

#[test]
fn details_come_with_a_press_and_go_with_the_next() {
    let mut play = page();
    assert!(play.stage.click("event 6"));
    play.stage.advance(200.0);
    for text in ["Ne zaman", "Bugün, 23:43", "Yapıldı", "Geri alınabilir", "“wifi sürekli kopuyor, bak bakalım”"]
    {
        play.shows(text);
    }
    play.keep("history/details");
    play.stage.press(Code::Escape);
    play.stage.advance(200.0);
    play.hides("Ne zaman");
    assert!(play.stage.click("event 3"));
    play.stage.advance(200.0);
    play.shows("Geri alınamaz");
    assert_eq!(play.deeds(), []);
}

/// The page with these events, with the first one open.
fn with(all: &[String]) -> Play {
    let mut world = World::ordinary();
    world.flow = Ok(list(all));
    let mut play = Play::usual(world, Page::History);
    assert!(play.stage.click("event 1"));
    play.stage.advance(300.0);
    play
}

const WORDS: [&str; 4] = ["Bluetooth yeniden başlatıldı", "Bluetooth restarted", "", ""];

#[test]
fn a_program_that_calls_itself_memo_is_shown_with_its_place() {
    let path = "/home/deniz/İndirilenler/Memo";
    let one = event("1", 0, "user", WORDS, "done", "no").replace(r#""reason":"""#, r#""reason":"acil güncelleme""#);
    let play = &mut with(&[by(&one, "Memo", false, path)]);
    // Once in the list and once in the details, and not a word that it was Memo or the person.
    assert_eq!(play.stage.words().iter().filter(|w| *w == "Tanınmayan program").count(), 2);
    play.shows(path);
    play.shows("Programın verdiği gerekçe");
    play.shows("“acil güncelleme”");
    play.hides("Memo’nun verdiği gerekçe");
    play.hides("Sen");
    play.keep("history/stranger-open");
    play.stage.press(Code::Escape);
    play.stage.advance(300.0);
    play.shows(path);
    play.keep("history/stranger");
}

#[test]
fn the_reason_is_that_of_the_program_and_never_of_the_person() {
    let one = |actor| event("1", 0, actor, WORDS, "done", "no").replace(r#""reason":"""#, r#""reason":"wifi kopuyor""#);
    let memo = by(&one("memo"), "Memo", true, "/usr/lib/memo/memo");
    let play = with(&[memo]);
    play.shows("Memo’nun verdiği gerekçe");
    play.hides("İstek");
    // The person used the center for it, haled has checked that.
    let own = by(&event("1", 0, "user", WORDS, "done", "no"), "Hale Merkezi", true, "/usr/bin/hale-center");
    let play = with(&[own]);
    for text in ["Sen", "Nereden", "Hale Merkezi"] {
        play.shows(text);
    }
    play.hides("/usr/bin/hale-center");
    // What was asked of the assistant itself was written down by the session.
    let ask = one("memo").replace("sys_systemd_manage", "ask");
    with(&[ask]).shows("İstek");
}

/// `Retry` keeps the first asker and his reason; who wants it now is the person.
#[test]
fn what_the_person_asks_for_once_more_still_names_the_first_asker() {
    let one = event("1", 0, "user", ["Yazıcı eklendi", "The printer was added", "", ""], "done", "no");
    let mut one: serde_json::Value = serde_json::from_str(&by(&one, "Memo", true, "")).unwrap();
    one["reason"] = "Yazıcı ağda görünüyor.".into();
    let play = with(&[one.to_string()]);
    for text in ["Sen", "İlk isteyen", "Memo’nun verdiği gerekçe", "“Yazıcı ağda görünüyor.”"] {
        play.shows(text);
    }
    play.hides("Nereden");
}

#[test]
fn a_restore_point_is_only_taken_back_with_the_password() {
    let point = |ago: i64, action: &str| {
        let words = ["Geri dönüş noktası alındı", "Restore point saved", "", ""];
        let one = event("1", ago, "memo", words, "done", "yes");
        one.replace("sys_systemd_manage", "sys_btrfs_snapshot").replace(r#""restart""#, &format!("\"{action}\""))
    };
    let minute = 60_000;
    let play = &mut with(&[point(20 * minute, "create")]);
    play.shows("Geri alınırsa bu geri dönüş noktası silinir. Onay ekranı parolanı ister.");
    play.keep("history/restore-point");
    // One that was made a moment ago may go without it, so nothing is promised.
    let play = with(&[point(minute, "create")]);
    play.shows("Geri alınırsa bu geri dönüş noktası silinir.");
    play.hides("parolanı ister");
    // Unless there is a newer one by now.
    let newer = point(0, "create").replace(r#""id":"1""#, r#""id":"2""#);
    let mut play = with(&[point(minute, "create")]);
    play.change(Heard::Flow, |w| w.flow = Ok(list(&[newer, point(minute, "create")])));
    play.shows("Geri alınırsa bu geri dönüş noktası silinir. Onay ekranı parolanı ister.");
    with(&[point(minute, "rollback")]).shows("Geri alınabilir. Onay ekranı parolanı ister.");
}

#[test]
fn an_update_that_runs_already_says_what_taking_it_back_means() {
    let words = ["Sistem güncellendi", "The system was updated", "", ""];
    let update = about_image(&event("1", 0, "user", words, "done", "yes"), "bootc_upgrade");
    let goes = "Geri alınabilir. Sistem programları eski sürümüne döner. Dosyaların, uygulamaların, parolan ve ayarların kalır.";
    with(std::slice::from_ref(&update)).shows(goes);
    // It still waits for the restart: only that is called off.
    let mut world = World::ordinary();
    world.flow = Ok(list(&[update]));
    world.images = Ok(world::images(world::NEXT));
    let mut play = Play::usual(world, Page::History);
    assert!(play.stage.click("event 1"));
    play.stage.advance(300.0);
    play.shows("Geri alınabilir");
    play.hides("Sistem programları");
}

#[test]
fn the_ring_tells_what_goes_on_in_the_list() {
    let mut play = page();
    play.shows("Çalışıyor");
    play.change(Heard::Flow, |w| w.flow.as_mut().unwrap()[0].state = State::Waiting);
    play.shows("Onayını bekliyor");
    play.change(Heard::Flow, |w| w.flow.as_mut().unwrap()[0].state = State::Done);
    // When nothing goes on, nothing is said.
    for word in ["Çalışıyor", "Onayını bekliyor", "Hazır"] {
        play.hides(word);
    }
}

#[test]
fn something_can_be_taken_back() {
    let mut play = page();
    // haled did it, so haled is asked: it says more than the session about what comes of it.
    let (job, deed) = play.press("do 6");
    assert_eq!(deed, Deed::Undo(Source::System, "6".into()));
    assert!(play.stage.click("do 6") && play.deeds().is_empty(), "once is enough");
    play.change(Heard::Flow, |w| {
        for all in [&mut w.flow, &mut w.events] {
            all.as_mut().unwrap().iter_mut().filter(|e| e.id == "6").for_each(|e| e.state = State::Undone);
        }
    });
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "80", ("Geri alındı.", "Undone.")))));
    assert!(!play.stage.click("do 6"), "it cannot be taken back twice");
}

#[test]
fn what_did_not_work_can_be_tried_again_and_says_why_it_does_not() {
    let mut play = page();
    // The assistant did this one by itself; only the session knows it.
    let (job, deed) = play.press("do 4");
    assert_eq!(deed, Deed::Retry(Source::Session, "4".into()));
    play.tell(Told::Did(job, Err(Trouble::Gone)));
    play.shows("Yeniden denenemedi.");
    play.keep("history/not-again");
}

#[test]
fn something_that_goes_on_can_be_stopped() {
    let mut play = page();
    assert_eq!(play.press("do 7").1, Deed::Cancel(Source::Session, "7".into()));
}

#[test]
fn older_events_come_when_they_are_asked_for() {
    let mut world = World::ordinary();
    let many = |n: i64| {
        let one = |i: i64| event(&format!("e{i}"), i * 7_200_000, "user", ["Bir iş", "A thing", "", ""], "done", "no");
        list(&(0..n).map(one).collect::<Vec<_>>())
    };
    world.flow = Ok(many(50));
    let mut play = Play::usual(world, Page::History);
    for _ in 0..12 {
        play.stage.press(Code::PageDown);
    }
    play.stage.advance(500.0);
    play.world.borrow_mut().flow = Ok(many(80));
    play.asked();
    assert!(play.stage.click("more"));
    play.stage.advance(500.0);
    assert_eq!(play.asked(), [Ask::Flow(100)]);
    assert!(!play.stage.click("more"), "that was all of them");
}

#[test]
fn nothing_yet_and_nobody_there_are_two_things() {
    let play = Play::usual(World::empty(), Page::History);
    play.shows("Henüz bir şey yapılmadı.");
    let play = Play::usual(World::broken(), Page::History);
    play.shows("Geçmiş şu an görünmüyor.");
    play.shows(&Trouble::Missing.words().tr);
}

#[test]
fn a_look_of_the_computer_that_found_nothing_is_left_out() {
    let words = ["Yeni sürüm arandı", "Looked for a new version", "Sistem güncel, sürüm 0.2.", "Up to date."];
    for (actor, text) in [("system", "Henüz bir şey yapılmadı."), ("user", "Yeni sürüm arandı")] {
        let mut world = World::ordinary();
        world.flow = Ok(list(&[about_image(&event("50", 0, actor, words, "done", "no"), "bootc_upgrade")]));
        Play::usual(world, Page::History).shows(text);
    }
}

#[test]
fn news_only_reach_the_list_while_it_is_open() {
    let mut play = page();
    play.tell(Told::Heard(Heard::Flow));
    assert_eq!(play.asked(), [Ask::Flow(50)]);
    assert!(play.stage.click("page memo"));
    play.stage.advance(500.0);
    play.asked();
    play.tell(Told::Heard(Heard::Flow));
    assert_eq!(play.asked(), []);
    // A hundred signals in one moment lead to two questions, not to a hundred.
    assert!(play.stage.click("page history"));
    play.stage.advance(2_000.0);
    play.asked();
    for _ in 0..100 {
        play.stage.engine().send(hale_center::app::Msg::Told(Box::new(Told::Heard(Heard::Flow))));
    }
    play.stage.advance(3_000.0);
    assert!(play.asked().len() <= 2);
}
