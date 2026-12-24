//! Durum: the one thing that needs attention, the most urgent first.

mod world;

use hale_center::{
    app::Page,
    bus::{Heard, Service},
    facts::Space,
    model::{Images, Status, Trouble},
    work::{Ask, Deed, Told},
};
use world::{AVAILABLE, NEXT, OLDER, Play, World, about_image, answer, event, from_menu, images, list, waiting};

const GB: u64 = 1_000_000_000;

fn page(change: impl FnOnce(&mut World)) -> Play {
    let mut world = World::ordinary();
    change(&mut world);
    Play::usual(world, Page::Status)
}

#[test]
fn everything_is_fine() {
    let mut play = page(|_| {});
    play.shows("Her şey yolunda.");
    for fact in [
        "Hale 0.2, 23 Aralık 2026",
        "Dün 09:20",
        "512 GB’ın 412 GB’ı boş",
        "8,2 GB’ın 3,1 GB’ı kullanılıyor",
        "Açık",
        "Hazır",
    ] {
        play.shows(fact);
    }
    assert!(!play.stage.click("action"), "there is nothing to do");
    assert_eq!(play.deeds(), []);
}

#[test]
fn the_last_update_is_one_that_stayed() {
    let words = ["Sistem güncellemesi hazır", "The system update is ready", "", ""];
    let update = |state: &str| list(&[about_image(&event("50", 0, "user", words, state, "yes"), "bootc_upgrade")]);
    let first = Images { previous: None, ..images("") };
    let mut play = page(|w| {
        w.events = Ok(update("done"));
        w.images = Ok(first.clone());
    });
    play.shows("Bugün 23:47");
    play.change(Heard::Events, |w| w.events = Ok(update("undone")));
    play.shows("Henüz yok");
    // So many things happened since that it cannot be found.
    let other = |i: i64| event(&format!("e{i}"), i, "memo", ["Bir iş", "A thing", "", ""], "done", "no");
    let play = page(|w| {
        w.events = Ok(list(&(0..200).map(other).collect::<Vec<_>>()));
        w.images = Ok(first);
    });
    play.shows("Bilinmiyor");
    // There is a previous version, so there was an update, but nobody wrote down when.
    page(|w| w.events = Ok(Vec::new())).shows("Bilinmiyor");
}

#[test]
fn what_waits_for_the_person_comes_first() {
    let mut play = page(|w| {
        w.pending = Ok(waiting(&[("9", "Bluetooth yeniden başlatılacak", "Bluetooth will be restarted")]));
        w.facts.disk = Some(Space { free: GB, total: 512 * GB });
        w.firewall = Ok(false);
        w.images = Ok(images(NEXT));
    });
    play.shows("Bir iş onayını bekliyor.");
    play.shows("Bluetooth yeniden başlatılacak.");
    play.shows("Memo istiyor.");
    play.keep("status/approval");
    assert_eq!(play.press("action").1, Deed::ShowApproval);

    play.change(Heard::Pending, |w| w.pending = Ok(Vec::new()));
    play.shows("Disk dolmak üzere.");
    play.shows("Geriye 1 GB kaldı. Çöp kutusunu boşaltmak ve kullanmadığın uygulamaları kaldırmak yer açar.");
    play.keep("status/disk");

    play.world.borrow_mut().facts.disk = Some(Space { free: 400 * GB, total: 512 * GB });
    play.stage.press(hale_ui::Code::F(5));
    play.stage.advance(1200.0);
    play.shows("Güvenlik duvarı kapalı.");
    play.keep("status/firewall");
    let (job, deed) = play.press("action");
    assert_eq!(deed, Deed::Protect);
    // Two signals say that it runs: the answer of haled, and the firewall that shows up on the bus.
    play.world.borrow_mut().firewall = Ok(true);
    play.tell(Told::Heard(Heard::Owner(Service::Firewall, true)));
    play.shows("Hale 0.3 hazır.");
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "12", ("Güvenlik duvarı açıldı.", "The firewall is on.")))));
    play.shows("Hale 0.3 hazır.");
    play.keep("status/restart");
    assert_eq!(play.press("action").1, Deed::Restart);
}

#[test]
fn a_stranger_that_asks_is_shown_with_its_place() {
    let request = r#"[{"id":"9","title":{"tr":"Güvenlik duvarı kapatılacak","en":"The firewall will be turned off"},
        "asked":{"who":"Memo","known":false,"path":"/home/deniz/İndirilenler/Memo","quote":"acil"}}]"#;
    let play = page(|w| w.pending = hale_center::model::pending(request));
    play.shows("Tanınmayan bir program istiyor: /home/deniz/İndirilenler/Memo");
    play.hides("Memo istiyor.");
    play.keep("status/approval-stranger");
    // haled does not say who it is: nobody is accused, and nobody is named.
    let request = r#"[{"id":"9","title":{"tr":"Bir iş","en":"A thing"}}]"#;
    let play = page(|w| w.pending = hale_center::model::pending(request));
    play.shows("Bir iş.");
    play.hides("istiyor");
}

#[test]
fn a_restart_that_leads_back_is_announced() {
    let play = page(|w| w.images = Ok(Images { goes_back: true, ..images("") }));
    play.shows("Önceki sürüme dönülecek.");
    play.shows("Bilgisayar yeniden başlayınca şununla açılır: Hale 0.1. Dosyaların, uygulamaların, parolan ve ayarların kalır.");
}

#[test]
fn the_version_from_the_boot_menu_can_stay() {
    let mut play = page(|w| {
        w.images = Ok(from_menu());
        w.events = Ok(Vec::new());
    });
    play.shows("Bu bilgisayar önceki sürümle çalışıyor.");
    play.shows("Bilgisayar yeniden başlayınca Hale 0.2 yine açılır. Sorun çıkardıysa bu sürümde kalabilirsin.");
    play.shows("Bilinmiyor"); // there was an update, but nobody wrote down when
    play.keep("status/from-menu");
    assert_eq!(play.press("action").1, Deed::Restart);
    assert_eq!(play.press("stay").1, Deed::Stay);
    assert!(play.stage.click("stay") && play.deeds().is_empty(), "once is enough");
}

#[test]
fn only_a_new_version_is_called_one() {
    page(|w| w.images = Ok(images(OLDER))).shows("Her şey yolunda.");
    // Nor the one that somebody went back from.
    let Images { running, next, .. } = from_menu();
    let back = Images { running, available: next.clone(), previous: next, ..Images::default() };
    page(|w| w.images = Ok(back)).shows("Her şey yolunda.");
}

#[test]
fn a_new_version_and_a_failed_one_are_told() {
    let mut play = page(|w| w.images = Ok(images(AVAILABLE)));
    play.shows("Yeni bir sürüm var.");
    play.keep("status/available");
    assert_eq!(play.press("action").1, Deed::Upgrade);

    let words = ["Güncelleme", "Update", "Disk dolu.", "The disk is full."];
    let failed = about_image(&event("70", 0, "system", words, "failed", "no"), "bootc_upgrade");
    let mut play = page(|w| {
        w.events = Ok(list(std::slice::from_ref(&failed)));
        w.images = Ok(images(AVAILABLE));
    });
    play.shows("Son güncelleme olmadı.");
    play.shows("Disk dolu.");
    assert_eq!(play.press("action").1, Deed::Upgrade);
    // Without a network even the look for a new version fails. That is nothing to worry about.
    page(|w| w.events = Ok(list(&[failed]))).shows("Her şey yolunda.");
}

#[test]
fn without_the_system_the_page_says_so_and_still_shows_what_it_can() {
    let mut play = Play::usual(World::broken(), Page::Status);
    play.shows("Sistemin bir parçası çalışmıyor.");
    play.shows("512 GB’ın 412 GB’ı boş");
    play.shows("Yanıt vermiyor");
    play.shows("Bilinmiyor");
    assert_eq!(play.press("action").1, Deed::Restart);
    // When it is back, nobody has to press anything.
    play.change(Heard::Owner(Service::System, true), |w| *w = World::ordinary());
    play.shows("Her şey yolunda.");
}

#[test]
fn a_person_without_a_session_at_the_computer_is_told() {
    let play = page(|w| {
        w.mode = Err(Trouble::Away);
        w.images = Err(Trouble::Away);
    });
    play.shows(&Trouble::Away.words().tr);
}

#[test]
fn a_silent_system_does_not_hold_up_the_window() {
    let mut world = World::ordinary();
    world.silent = true;
    let mut play = Play::usual(world, Page::Status);
    play.shows("Bilgisayarına bakılıyor.");
    play.stage.advance(6_000.0);
    play.shows("Sistem yanıt vermiyor.");
    play.shows("512 GB’ın 412 GB’ı boş");
    play.keep("status/silent");
    // The window can be used all the time, and answers that come late still count.
    assert!(play.stage.click("page history") && play.stage.click("page status"));
    play.world.borrow_mut().silent = false;
    for told in
        [Told::Mode(Ok(hale_center::model::Mode::Hybrid)), Told::Firewall(Ok(true)), Told::Pending(Ok(Vec::new()))]
    {
        play.tell(told);
    }
    play.shows("Her şey yolunda.");
}

#[test]
fn whoever_comes_back_sees_how_things_are_now() {
    let mut play = page(|_| {});
    play.stage.advance(60_000.0);
    play.asked();
    // haled leaves when nobody needs it. That is no reason to call it back.
    play.tell(Told::Heard(Heard::Owner(Service::System, false)));
    play.stage.advance(3_600_000.0);
    assert_eq!(play.asked(), []);
    assert!(play.stage.engine().wake_at().is_infinite(), "nothing may wake an idle window");
    // The mouse over the window is.
    play.world.borrow_mut().facts.disk = Some(Space { free: GB, total: 512 * GB });
    play.stage.event(hale_ui::Event::Move { screen: 0, x: 400.0, y: 300.0 });
    play.stage.advance(1_000.0);
    assert!(play.asked().contains(&Ask::Facts));
    play.shows("Disk dolmak üzere.");
}
