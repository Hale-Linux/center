//! The whole window with nothing but a keyboard, and at rest.

mod world;

use hale_center::{
    app::{Msg, Page},
    bus::{Heard, Service},
    model::Mode,
    work::{Deed, Told},
};
use hale_ui::{Code, Lang, Mods, Mood};
use world::{Play, World};

fn open(page: Page) -> Play {
    let mut play = Play::usual(World::ordinary(), page);
    play.asked();
    play
}

/// Presses Tab until something has the focus, and says how often that took.
#[track_caller]
fn tab_to(play: &mut Play, id: &str) -> usize {
    for n in 1..60 {
        play.stage.press(Code::Tab);
        if play.stage.focused(id) {
            return n;
        }
    }
    panic!("{id:?} is never reached: {:#?}", play.stage.words());
}

#[test]
fn the_list_comes_first_and_the_arrows_go_through_it() {
    let mut play = open(Page::Status);
    assert_eq!(tab_to(&mut play, "page status"), 1);
    for page in [Page::Updates, Page::Look, Page::Memo, Page::History, Page::Help] {
        play.stage.press(Code::Down);
        play.stage.press(Code::Enter);
        play.stage.advance(300.0);
        assert_eq!(play.stage.app().page, page);
    }
    play.stage.press(Code::Up);
    play.stage.press(Code::Space);
    assert_eq!(play.stage.app().page, Page::History);
}

#[test]
fn everything_on_every_page_can_be_reached_and_pressed() {
    let mut play = open(Page::Updates);
    tab_to(&mut play, "go back");
    play.stage.press(Code::Enter);
    assert_eq!(play.deeds().remove(0).1, Deed::GoBack);

    let mut play = open(Page::Memo);
    tab_to(&mut play, "brake");
    play.keep("window/focus-brake");
    tab_to(&mut play, "mode autonomous");
    play.keep("window/focus-mode");
    play.stage.press(Code::Space);
    assert_eq!(play.deeds().remove(0).1, Deed::Mode(Mode::Autonomous));

    let mut play = open(Page::History);
    tab_to(&mut play, "event 5");
    play.stage.press(Code::Enter);
    play.stage.advance(300.0);
    play.shows("Ne zaman");
    play.keep("window/focus-event");
    tab_to(&mut play, "do 6");
    play.stage.press(Code::Enter);
    assert!(matches!(play.deeds().remove(0).1, Deed::Undo(..)));

    let mut play = open(Page::Help);
    play.stage.press(Code::Enter);
    play.stage.advance(500.0);
    tab_to(&mut play, "part 6");
    play.stage.press(Code::Enter);
    play.stage.advance(300.0);
    tab_to(&mut play, "above on");
    play.stage.press(Code::Enter);
    play.stage.advance(300.0);
    play.shows("201–400 / 12.480 satır");
}

#[test]
fn enter_presses_the_main_action_from_anywhere() {
    let mut play = open(Page::Updates);
    play.stage.press(Code::Enter);
    assert_eq!(play.deeds().remove(0).1, Deed::Look);
}

#[test]
fn keys_lead_to_the_pages_and_out() {
    let mut play = open(Page::Status);
    for (key, page) in ('1'..='6').zip(Page::ALL) {
        play.stage.press_with(Code::Char(key), Mods { ctrl: true, ..Mods::default() });
        assert_eq!(play.stage.app().page, page);
        play.stage.press_with(Code::Char(key), Mods { alt: true, ..Mods::default() });
        assert_eq!(play.stage.app().page, page);
    }
    play.stage.press(Code::Char('1'));
    assert_eq!(play.stage.app().page, Page::Help, "a letter alone does nothing");
    play.asked();
    play.stage.press(Code::F(5));
    assert!(!play.asked().is_empty());
    assert_eq!(play.stage.ended(), None);
    play.stage.press_with(Code::Char('q'), Mods { ctrl: true, ..Mods::default() });
    assert_eq!(play.stage.ended(), Some(0));
}

#[test]
fn an_idle_window_never_wakes() {
    for page in Page::ALL {
        for world in [World::ordinary(), World::empty(), World::broken()] {
            let mut world = world;
            // The ring of something that goes on turns.
            if let Ok(flow) = &mut world.flow {
                flow.retain(|e| !e.is_open());
            }
            let mut play = Play::usual(world, page);
            play.stage.advance(10_000.0);
            play.asked();
            assert!(play.stage.engine().wake_at().is_infinite(), "{page:?} wakes");
            play.stage.advance(24.0 * 3_600_000.0);
            assert_eq!(play.asked(), [], "{page:?} asks");
        }
    }
}

#[test]
fn a_window_that_lost_the_bus_tells_what_is_so_now() {
    let mut play = open(Page::Status);
    play.shows("Her şey yolunda.");
    play.asked();
    play.change(Heard::Lost, |w| *w = World { asked: Vec::new(), ..World::broken() });
    play.shows("Sistemin bir parçası çalışmıyor.");
    assert!(play.asked().len() < 12);
    play.stage.advance(600_000.0);
    assert_eq!(play.asked(), [], "it does not ask again and again");
    play.change(Heard::Owner(Service::System, true), |w| *w = World { asked: Vec::new(), ..World::ordinary() });
    play.shows("Her şey yolunda.");
}

#[test]
fn a_long_page_begins_at_its_top() {
    let mut play = Play::new(World::ordinary(), Page::Memo, (760, 520), 1.0, Lang::Tr, Mood::Night);
    for _ in 0..4 {
        play.stage.press(Code::PageDown);
    }
    play.stage.advance(500.0);
    play.keep("window/memo-end");
    play.stage.press_with(Code::Char('5'), Mods { ctrl: true, ..Mods::default() });
    play.stage.advance(500.0);
    play.keep("window/history-begins");
    assert!(play.stage.click("event 7"), "the newest event is on screen");
}

#[test]
fn a_flood_of_news_does_not_become_a_flood_of_questions() {
    let mut play = open(Page::Status);
    for i in 0..1_000 {
        let heard = [Heard::Events, Heard::Pending, Heard::Mode, Heard::Flow][i % 4].clone();
        play.stage.engine().send(Msg::Told(Box::new(Told::Heard(heard))));
        play.stage.advance(1.0);
    }
    play.stage.advance(2_000.0);
    assert!(play.asked().len() < 20);
}

/// Whoever reports a fault has to be able to say which version it is.
#[test]
fn the_program_knows_which_version_was_built() {
    let said = std::process::Command::new(env!("CARGO_BIN_EXE_hale-center")).arg("--version").output().unwrap();
    let built = option_env!("HALE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8_lossy(&said.stdout), format!("hale-center {built}\n"));
}
