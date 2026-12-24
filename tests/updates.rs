//! From looking for a new version to the restart, and what can go wrong on the way.

mod world;

use hale_center::{
    app::Page,
    bus::Heard,
    model::{Images, Mode, Status, Trouble},
    work::{Deed, Source, Told},
};
use hale_ui::t;
use world::{AVAILABLE, NEXT, NOW, OLDER, Play, World, about_image, answer, event, from_menu, images, list, waiting};

/// A download as haled tells about it.
fn download(state: &str, detail: &str) -> Vec<hale_center::model::Event> {
    let words = ["Yeni sürüm indiriliyor", "Downloading the new version", detail, detail];
    list(&[about_image(&event("50", 0, "user", words, state, "no"), "bootc_upgrade")])
}

fn page() -> Play {
    let mut play = Play::usual(World::ordinary(), Page::Updates);
    play.world.borrow_mut().events = Ok(Vec::new());
    play.tell(Told::Heard(Heard::Events));
    play.asked();
    play
}

#[test]
fn a_new_version_is_looked_for_downloaded_and_started() {
    let mut play = page();
    play.shows("Bilinen yeni sürüm yok.");
    let (job, deed) = play.press("action");
    assert_eq!(deed, Deed::Look);
    play.shows("Yeni sürüm aranıyor.");
    play.keep("updates/way-1-looking");
    assert!(play.stage.click("action") && play.deeds().is_empty(), "once is enough");

    // There is one. Nothing was downloaded yet.
    play.world.borrow_mut().images = Ok(images(AVAILABLE));
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "", ("", "")))));
    play.shows("Yeni bir sürüm var.");
    play.shows("24 Aralık 2026 sürümü.");
    play.keep("updates/way-2-available");

    // Bringing it in needs the approval screen, which opens by itself.
    let (job, deed) = play.press("action");
    assert_eq!(deed, Deed::Upgrade);
    play.world.borrow_mut().pending =
        Ok(waiting(&[("50", "Yeni sürüm indirilecek", "The new version will be downloaded")]));
    play.tell(Told::Did(
        job,
        Ok(answer(Status::PendingApproval, "50", ("Onay ekranında.", "On the approval screen."))),
    ));
    play.shows("Yeni sürüm için onayın bekleniyor.");
    play.shows("Onayını bekliyor");
    assert_eq!(play.deeds(), [(0, Deed::ShowApproval)]);
    play.keep("updates/way-3-waiting");

    // The person allowed it, and can see how far it is.
    play.world.borrow_mut().events = Ok(download("running", "412 MB’ın 180 MB’ı indi."));
    play.change(Heard::Pending, |w| w.pending = Ok(Vec::new()));
    play.tell(Told::Heard(Heard::Events));
    play.shows("Yeni sürüm indiriliyor.");
    play.shows("412 MB’ın 180 MB’ı indi.");
    play.keep("updates/way-4-downloading");
    let (_, deed) = play.press("stop");
    assert_eq!(deed, Deed::Cancel(Source::System, "50".into()));

    // It is there.
    play.change(Heard::Events, |w| {
        w.events = Ok(download("done", ""));
        w.images = Ok(images(NEXT));
    });
    play.shows("Hale 0.3 hazır.");
    play.keep("updates/way-5-ready");
    let (job, deed) = play.press("action");
    assert_eq!(deed, Deed::Restart);
    // Somebody took the desktop's own question away: the page knows another way.
    play.tell(Told::Did(job, Err(Trouble::Missing)));
    play.shows("Bilgisayar yeniden başlatılamadı.");
    play.shows("Uygulama menüsünden yeniden başlatabilirsin.");
}

#[test]
fn the_page_does_not_flash_what_was_true_before() {
    let mut play = page();
    let (job, _) = play.press("action");
    // The answer is there, the new list of versions is not.
    play.world.borrow_mut().silent = true;
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "", ("", "")))));
    play.shows("Yeni sürüm aranıyor.");
    play.world.borrow_mut().silent = false;
    play.tell(Told::Images(Ok(images(""))));
    play.shows("Sistem güncel.");
}

#[test]
fn a_new_version_that_could_not_be_downloaded_can_be_tried_again() {
    let mut play = page();
    let why = "İnternet bağlantısı yok. Bağlanınca yeniden dene.";
    // As long as no new version is known, only the look for one failed. The computer looks again.
    play.change(Heard::Events, |w| w.events = Ok(download("failed", why)));
    play.shows("Bilinen yeni sürüm yok.");
    play.change(Heard::Events, |w| {
        w.events = Ok(download("waiting", ""));
        w.images = Ok(images(AVAILABLE));
    });
    play.change(Heard::Events, |w| w.events = Ok(download("failed", why)));
    play.shows("Son güncelleme olmadı.");
    play.shows(why);
    play.keep("updates/failed");
    let (job, deed) = play.press("action");
    assert_eq!(deed, Deed::Upgrade);
    // This time there was nothing new. haled writes that down nowhere; the page must not go on
    // telling about the old failure.
    play.world.borrow_mut().images = Ok(images(""));
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "", ("", "")))));
    play.shows("Sistem güncel.");
    play.hides("Son güncelleme olmadı.");
}

/// haled needs a while to find out what there is to do, and says so in an event.
#[test]
fn the_approval_screen_opens_whatever_is_heard_first() {
    let look = |state| {
        let words = ["Yeni sürüm aranıyor", "Looking for a new version", "", ""];
        list(&[about_image(&event("50", 0, "user", words, state, "no"), "bootc_upgrade")])
    };
    for order in [[Heard::Events, Heard::Pending], [Heard::Pending, Heard::Events]] {
        let mut play = page();
        play.world.borrow_mut().images = Ok(images(AVAILABLE));
        play.stage.press(hale_ui::Code::F(5));
        play.stage.advance(1200.0);
        let (job, deed) = play.press("action");
        assert_eq!(deed, Deed::Upgrade);
        play.world.borrow_mut().events = Ok(look("running"));
        play.tell(Told::Did(job, Ok(answer(Status::Running, "50", ("", "")))));
        play.shows("Yeni sürüm aranıyor.");
        play.shows("Bu pencereyi kapatsan da sürer.");
        assert_eq!(play.deeds(), []);
        play.world.borrow_mut().events = Ok(look("waiting"));
        play.world.borrow_mut().pending = Ok(waiting(&[("50", "Sistem güncellenecek", "The system will be updated")]));
        for heard in order {
            play.tell(Told::Heard(heard));
        }
        play.shows("Yeni sürüm için onayın bekleniyor.");
        assert_eq!(play.deeds(), [(0, Deed::ShowApproval)], "once");
    }
}

#[test]
fn a_look_that_found_nothing_is_no_update() {
    let mut play = page();
    let (job, _) = play.press("action");
    let words = ["Yeni sürüm arandı", "Looked for a new version", "Sistem güncel, sürüm 0.2.", "Up to date."];
    let done = about_image(&event("50", 0, "user", words, "done", "no"), "bootc_upgrade");
    play.world.borrow_mut().events = Ok(list(&[done]));
    play.tell(Told::Did(job, Ok(answer(Status::Running, "50", ("", "")))));
    play.shows("Sistem güncel.");
    assert!(play.stage.click("page status"));
    play.stage.advance(1200.0);
    play.shows("Her şey yolunda.");
    play.shows("Dün 09:20");
}

#[test]
fn a_failure_of_last_week_is_no_news() {
    let mut play = page();
    let words = ["Güncelleme", "Update", "İnternet yoktu.", "There was no internet."];
    let old = about_image(&event("9", 8 * 24 * 3_600_000, "system", words, "failed", "no"), "bootc_upgrade");
    play.world.borrow_mut().images = Ok(images(AVAILABLE));
    play.change(Heard::Events, |w| w.events = Ok(list(&[old])));
    play.shows("Yeni bir sürüm var.");
}

#[test]
fn what_the_computer_does_by_itself_is_shown_but_cannot_be_stopped() {
    let mut play = page();
    let words = ["Yeni sürüm indiriliyor", "Downloading the new version", "", ""];
    let own = |state| list(&[about_image(&event("9", 0, "system", words, state, "no"), "bootc_upgrade")]);
    play.change(Heard::Events, |w| w.events = Ok(own("running")));
    play.shows("Yeni sürüm indiriliyor.");
    play.hides("Durdur");
    // When it is done, the versions are asked for although nobody here wanted it.
    play.change(Heard::Events, |w| {
        w.events = Ok(own("done"));
        w.images = Ok(images(NEXT));
    });
    play.shows("Hale 0.3 hazır.");
}

#[test]
fn what_came_new_with_this_version_is_named() {
    let mut play = page();
    // The assistant first, whatever the order of the list.
    play.shows("Memo 5.3.1, Hale Merkezi 0.2");
    play.keep("updates/renewed");
    // Every part at once, without the one that is not in the system.
    play = Play::usual(World::long(), Page::Updates);
    play.shows("Memo 0.2.10, Hale Merkezi 0.2.10, Masaüstü 0.2.10");
    play.hides("tooling");
    play.keep("updates/all-renewed");
    // An image that nobody wrote a list for.
    play = Play::usual(World::empty(), Page::Updates);
    play.hides("Yenilenen");
}

#[test]
fn the_previous_version_is_one_press_away() {
    let mut play = page();
    play.shows("Sistem programları eski sürümüne döner. Dosyaların, uygulamaların, parolan ve ayarların kalır.");
    let (job, deed) = play.press("go back");
    assert_eq!(deed, Deed::GoBack);
    play.shows("Önceki sürüm hazırlanıyor.");
    play.world.borrow_mut().images = Ok(Images { goes_back: true, ..images("") });
    let words = ["Önceki sürüm seçildi", "The previous version was chosen", "", ""];
    let back = about_image(&event("51", 0, "user", words, "done", "yes"), "bootc_rollback");
    play.world.borrow_mut().events = Ok(list(&[back]));
    play.tell(Told::Did(job, Ok(answer(Status::Ok, "51", ("", "")))));
    play.shows("Önceki sürüme dönülecek.");
    play.shows("Bilgisayar yeniden başlayınca sistem programları eski sürümüne döner.");
    play.shows("Sırada");
    play.keep("updates/goes-back");
    // And back again.
    assert_eq!(play.press("call off").1, Deed::Undo(Source::System, "51".into()));
}

/// Nobody chose to go back: the newer version starts again with the next restart, unless the person stays.
#[test]
fn the_version_from_the_boot_menu_can_stay() {
    let mut play = page();
    let words = ["Sistem güncellemesi hazır", "The system update is ready", "", ""];
    let update = about_image(&event("50", 3_600_000, "system", words, "done", "yes"), "bootc_upgrade");
    play.change(Heard::Events, |w| {
        w.events = Ok(list(std::slice::from_ref(&update)));
        w.images = Ok(from_menu());
    });
    play.shows("Bu bilgisayar önceki sürümle çalışıyor.");
    play.shows("Bilgisayar yeniden başlayınca Hale 0.2 yine açılır. Sorun çıkardıysa bu sürümde kalabilirsin.");
    play.shows("Sırada");
    play.hides("Önceki sürüme dönülecek.");
    play.hides("Vazgeç");
    play.keep("updates/from-menu");
    assert_eq!(play.press("action").1, Deed::Restart);

    let (job, deed) = play.press("stay");
    assert_eq!(deed, Deed::Stay);
    play.shows("Bu sürümde kalınıyor.");
    play.world.borrow_mut().pending = Ok(waiting(&[("51", "Sürüm 0.1 kullanılacak", "Version 0.1 will be used")]));
    play.tell(Told::Did(job, Ok(answer(Status::PendingApproval, "51", ("", "")))));
    play.shows("Bu sürümde kalmak için onayın bekleniyor.");
    play.keep("updates/stays-waiting");
    let words = ["Sürüm 0.1 seçildi", "Version 0.1 was chosen", "", ""];
    let stays = about_image(&event("51", 0, "user", words, "done", "yes"), "bootc_rollback");
    // haled knows that the server has the newer one.
    let Images { running, next, .. } = from_menu();
    play.world.borrow_mut().pending = Ok(Vec::new());
    play.change(Heard::Events, |w| {
        w.events = Ok(list(&[stays, update]));
        w.images = Ok(Images { running, available: next.clone(), previous: next, ..Images::default() });
    });
    play.shows("Başka yeni sürüm yok.");
    play.hides("Sırada");
    // The other one is still there, and it is not the older one of the two.
    play.shows("Dosyaların, uygulamaların, parolan ve ayarların kalır.");
    play.hides("eski sürümüne döner");
    play.keep("updates/stayed");
    assert_eq!(play.press("go back").1, Deed::GoBack);
}

/// Whoever calls off a version that waits does not go back.
#[test]
fn an_update_that_waits_can_be_called_off() {
    let mut play = page();
    play.change(Heard::Events, |w| {
        let words = ["Sistem güncellemesi hazır", "The system update is ready", "", ""];
        w.events = Ok(list(&[about_image(&event("50", 0, "system", words, "done", "yes"), "bootc_upgrade")]));
        w.images = Ok(images(NEXT));
    });
    let (job, deed) = play.press("call off");
    assert_eq!(deed, Deed::Undo(Source::System, "50".into()));
    let words = ["Bekleyen güncelleme iptal edilecek", "The waiting update will be dropped", "", ""];
    let off = about_image(&event("52", 0, "user", words, "waiting", "no"), "bootc_undo_upgrade");
    play.world.borrow_mut().events.as_mut().unwrap().insert(0, list(&[off]).remove(0));
    play.tell(Told::Did(job, Ok(answer(Status::PendingApproval, "52", ("", "")))));
    play.shows("Bu sürümde kalmak için onayın bekleniyor.");
    play.hides("Önceki sürüm için onayın bekleniyor.");
}

/// Somebody said no on the approval screen, or the computer looked in vain: the next version is still the same.
#[test]
fn what_changed_nothing_does_not_take_the_way_out_away() {
    let words = ["Sistem güncellemesi hazır", "The system update is ready", "", ""];
    let update = about_image(&event("50", 3_600_000, "system", words, "done", "yes"), "bootc_upgrade");
    let later = |words, state, action| about_image(&event("51", 60_000, "system", words, state, "no"), action);
    for nothing in [
        later(["Bekleyen güncelleme iptal edilmedi", "It was not dropped", "", ""], "refused", "bootc_undo_upgrade"),
        later(["Yeni sürüm arandı", "Looked for a new version", "", ""], "done", "bootc_upgrade"),
        later(["Sistem güncellenemedi", "The system could not be updated", "", ""], "failed", "bootc_upgrade"),
    ] {
        let mut play = page();
        play.change(Heard::Events, |w| {
            w.events = Ok(list(&[nothing, update.clone()]));
            w.images = Ok(images(NEXT));
        });
        play.shows("Hale 0.3 hazır.");
        assert_eq!(play.press("call off").1, Deed::Undo(Source::System, "50".into()));
    }
}

#[test]
fn an_older_version_on_the_server_is_no_new_one() {
    let mut play = page();
    play.change(Heard::Events, |w| {
        w.events = Ok(download("waiting", ""));
        w.images = Ok(images(OLDER));
    });
    play.change(Heard::Events, |w| w.events = Ok(download("failed", "İnternet yoktu.")));
    play.shows("Bilinen yeni sürüm yok.");
    assert_eq!(play.press("action").1, Deed::Look);
}

#[test]
fn a_refusal_is_said_and_leaves_everything_as_it_was() {
    let mut play = page();
    let (job, _) = play.press("action");
    let text = (
        "Bu isteği az önce geri çevirdin. Bir dakika sonra yeniden sorulabilir.",
        "You turned this down a moment ago.",
    );
    play.tell(Told::Did(job, Ok(answer(Status::Denied, "", text))));
    play.shows(text.0);
    play.shows("Bilinen yeni sürüm yok.");
    play.keep("updates/refused");
    // It is gone with the next page.
    assert!(play.stage.click("page status") && play.stage.click("page updates"));
    play.stage.advance(300.0);
    play.hides(text.0);
}

/// The lock is meant for Memo, but it holds up everybody. Whoever asked here has to know where to go.
#[test]
fn while_memo_is_locked_the_refusal_leads_to_the_lock() {
    let mut world = World::ordinary();
    world.mode = Ok(Mode::Locked);
    world.images = Ok(images(AVAILABLE));
    let mut play = Play::usual(world, Page::Updates);
    play.asked();
    let text = ("Memo kilitli, sisteme dokunamaz.", "Memo is locked and cannot touch the system.");
    let (job, _) = play.press("action");
    play.tell(Told::Did(job, Ok(answer(Status::Denied, "", text))));
    play.shows("Kilitliyken sistem buradan da değiştirilemez.");
    play.keep("updates/locked");
    assert!(play.stage.click("unlock"));
    play.stage.advance(500.0);
    play.shows("Memo sisteme dokunamaz.");

    // Where the person was asked and said no, the lock has nothing to do with it.
    assert!(play.stage.click("page updates"));
    play.stage.advance(500.0);
    play.asked();
    let (job, _) = play.press("action");
    play.tell(Told::Did(job, Ok(answer(Status::PendingApproval, "50", ("", "")))));
    play.change(Heard::Events, |w| w.events = Ok(download("refused", "İzin vermedin, hiçbir şey değişmedi.")));
    play.shows("İzin vermedin, hiçbir şey değişmedi.");
    play.hides("Kilitliyken sistem buradan da değiştirilemez.");
}

#[test]
fn a_job_nobody_hears_of_any_more_is_looked_for() {
    let mut play = page();
    let (job, _) = play.press("action");
    play.tell(Told::Did(job, Ok(answer(Status::Running, "50", ("", "")))));
    play.shows("Yeni sürüm aranıyor.");
    play.asked();
    // The signal got lost.
    play.world.borrow_mut().events = Ok(download("done", ""));
    play.world.borrow_mut().images = Ok(images(NEXT));
    play.stage.advance(21_000.0);
    play.shows("Hale 0.3 hazır.");
    play.asked();
    play.stage.advance(3_600_000.0);
    assert_eq!(play.asked(), [], "nothing is asked while nothing happens");
}

#[test]
fn versions_that_cannot_be_read_can_be_asked_again() {
    let mut world = World::ordinary();
    let why = t("Sürümler okunamadı, hiçbir şey değişmedi.", "The versions could not be read. Nothing was changed.");
    world.images = Err(Trouble::Said(why.clone()));
    let mut play = Play::usual(world, Page::Updates);
    play.shows("Sürümler şu an görünmüyor.");
    play.shows(&why.tr);
    play.keep("updates/unknown");
    play.world.borrow_mut().images = Ok(images(""));
    assert!(play.stage.click("action"));
    play.stage.advance(1000.0);
    play.shows("Bilinen yeni sürüm yok.");
}

#[test]
fn two_versions_of_one_day_are_told_apart_by_the_time() {
    let mut world = World::ordinary();
    let same = r#","next":{"version":"0.2","time":"2026-12-23T20:30:00Z","digest":"sha256:aa"}"#;
    world.images = Ok(images(same));
    let play = Play::usual(world, Page::Updates);
    play.shows("23 Aralık 2026, 23:30");
    play.shows("23 Aralık 2026, 21:04");
    play.keep("updates/one-day");
    assert_eq!(hale_center::time::date(NOW).tr, "24 Aralık 2026");
}
