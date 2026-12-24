//! Yardım: a report is made, read, kept and found again.

mod world;

use hale_center::{
    app::Page,
    work::{Ask, Deed, Told},
};
use hale_ui::{Code, Lang, t};
use std::path::PathBuf;
use world::{Play, World};

fn page() -> Play {
    Play::usual(World::ordinary(), Page::Help)
}

fn ready() -> Play {
    let mut play = page();
    assert!(play.stage.click("action"));
    play.stage.advance(500.0);
    play.shows("Rapor hazır.");
    play
}

#[test]
fn nothing_is_collected_before_somebody_asks() {
    let mut play = page();
    play.shows("Sorun raporu");
    play.shows("Kaydetmeden önce her satırını okuyabilirsin. Rapor hiçbir yere gönderilmez.");
    assert!(!play.asked().iter().any(|a| matches!(a, Ask::Report(_))));
    play.world.borrow_mut().silent = true;
    assert!(play.stage.click("action"));
    play.stage.advance(300.0);
    assert_eq!(play.asked().last(), Some(&Ask::Report(Lang::Tr)));
    play.shows("Rapor hazırlanıyor.");
    play.keep("help/collecting");
}

#[test]
fn every_line_can_be_read() {
    let mut play = ready();
    play.shows("Metinden silinenler: 1 kullanıcı, 1 bilgisayar adı, 2 ağ adı, 4 donanım adresi, 1 seri numarası.");
    play.shows("Çekirdek: 7.1.0-200.fc45.x86_64");
    assert!(play.stage.click("part 6"));
    play.stage.advance(300.0);
    play.shows("1–200 / 12.480 satır");
    play.shows("(try 199)");
    play.hides("(try 200)");
    assert!(play.stage.click("above on"));
    play.stage.advance(300.0);
    play.shows("201–400 / 12.480 satır");
    play.shows("(try 200)");
    assert!(play.stage.click("above back") && play.stage.click("part 0"));
    play.stage.advance(300.0);
    play.shows("Çekirdek: 7.1.0-200.fc45.x86_64");
}

#[test]
fn a_report_is_kept_and_can_be_found() {
    let mut play = ready();
    play.asked();
    assert!(play.stage.click("action"));
    play.stage.advance(300.0);
    assert!(matches!(play.asked()[..], [Ask::Save(_)]));
    assert!(play.stage.click("action") && play.asked().is_empty(), "once is enough");
    let file = PathBuf::from("/home/deniz/Belgeler/Hale raporu 2026-12-24 23.47.txt");
    play.tell(Told::Saved(Ok(file.clone())));
    play.shows("Rapor kaydedildi.");
    play.shows("Belgeler klasöründe: Hale raporu 2026-12-24 23.47.txt. Sen göndermedikçe kimse görmez.");
    play.keep("help/saved");
    assert_eq!(play.press("action").1, Deed::ShowFile(file));
}

#[test]
fn a_report_that_cannot_be_kept_can_be_tried_again() {
    let mut play = ready();
    assert!(play.stage.click("action"));
    play.stage.advance(300.0);
    play.tell(Told::Saved(Err(t("Diskte yer kalmadı.", "The disk is full."))));
    play.shows("Rapor kaydedilemedi.");
    play.shows("Diskte yer kalmadı.");
    play.keep("help/not-saved");
    play.asked();
    assert!(play.stage.click("action"));
    play.stage.advance(300.0);
    assert!(matches!(play.asked()[..], [Ask::Save(_)]));
}

#[test]
fn the_report_waits_while_other_pages_are_open() {
    let mut play = ready();
    play.stage.press_with(Code::Char('1'), hale_ui::Mods { ctrl: true, ..Default::default() });
    play.stage.advance(300.0);
    play.shows("Her şey yolunda.");
    play.stage.press_with(Code::Char('5'), hale_ui::Mods { ctrl: true, ..Default::default() });
    play.stage.advance(300.0);
    play.shows("Rapor hazır.");
}
