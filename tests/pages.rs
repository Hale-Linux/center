//! Draws every page in both languages and both moods, with ordinary, long and empty content, in
//! small and large windows. The pictures are kept in `HALE_CENTER_OUT` when it is set.

mod world;

use hale_center::app::{Msg, Page};
use hale_ui::{Lang, Mood};
use world::{Play, World};

type Make = fn() -> World;

const WORLDS: [(&str, Make); 4] =
    [("ordinary", World::ordinary), ("long", World::long), ("empty", World::empty), ("broken", World::broken)];

/// Width and height in pixels, and the scale. The last two are a half and a quarter of a small screen,
/// where KWin puts a window that is dragged to the edge without asking for its smallest size.
const SCREENS: [(u32, u32, f32); 8] = [
    (760, 520, 1.0),
    (1000, 720, 1.0),
    (1366, 768, 1.0),
    (1920, 1080, 1.25),
    (1140, 780, 1.5),
    (3840, 2160, 2.0),
    (683, 676, 1.0),
    (683, 316, 1.0),
];

#[test]
fn every_page_can_be_drawn() {
    for page in Page::ALL {
        for (name, world) in WORLDS {
            for (w, h, scale) in SCREENS {
                for (lang, mood) in
                    [(Lang::Tr, Mood::Night), (Lang::En, Mood::Day), (Lang::Tr, Mood::Day), (Lang::En, Mood::Night)]
                {
                    // Everything in the usual window; one language and mood are enough for the rest.
                    if (w, h) != (1000, 720)
                        && (lang, mood) != (Lang::Tr, Mood::Night)
                        && (lang, mood) != (Lang::En, Mood::Day)
                    {
                        continue;
                    }
                    let mut play = Play::new(world(), page, (w, h), scale, lang, mood);
                    let file = format!("{}/{name}-{w}x{h}-{}-{mood:?}", page.code(), lang.code());
                    play.keep(&file);
                    assert!(play.stage.is_consistent(), "partial drawing left something behind in {file}");
                }
            }
        }
    }
}

#[test]
fn a_report_can_be_read() {
    for (lang, mood, size, scale) in [
        (Lang::Tr, Mood::Night, (1000, 720), 1.0),
        (Lang::En, Mood::Day, (760, 520), 1.0),
        (Lang::Tr, Mood::Day, (1366, 768), 1.0),
        (Lang::Tr, Mood::Night, (1520, 1040), 2.0),
    ] {
        let mut play = Play::new(World::ordinary(), Page::Help, size, scale, lang, mood);
        play.stage.engine().send(Msg::Collect);
        play.stage.advance(700.0);
        play.keep(&format!("help/report-{}x{}-{}-{mood:?}", size.0, size.1, lang.code()));
        play.stage.engine().send(Msg::Part(6));
        play.stage.advance(700.0);
        play.keep(&format!("help/log-{}x{}-{}-{mood:?}", size.0, size.1, lang.code()));
        assert!(play.stage.is_consistent());
    }
}
