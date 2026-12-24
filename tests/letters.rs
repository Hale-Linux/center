//! A person can choose a font with wide letters. No word may break inside for that.

mod world;

use hale_center::app::Page;
use hale_ui::{Id, Lang, Mood};
use world::{Play, World};

const FOSFOR: &str = include_str!("looks/fosfor.json");

/// The smallest window, the usual ones, and a half and a quarter of a small screen.
const SCREENS: [(u32, u32); 6] = [(760, 520), (1000, 720), (1280, 800), (1920, 1080), (683, 676), (683, 316)];

/// Every page in every window, in letters as large as `scale` says.
fn every_page(scale: &str, look: impl Fn(&mut Play, Lang, &str)) {
    let design = FOSFOR.replace("\"scale\": 1,", &format!("\"scale\": {scale},"));
    for (name, world) in
        [("ordinary", World::ordinary as fn() -> World), ("long", World::long), ("broken", World::broken)]
    {
        for page in Page::ALL {
            for size in SCREENS {
                // Large letters need a large window: in the others they stay smaller than the person wants.
                if scale != "1" && size.0 < 1280 {
                    continue;
                }
                for lang in [Lang::Tr, Lang::En] {
                    let mut play = Play::new(world(), page, size, 1.0, lang, Mood::Night);
                    play.stage.follow(&design, (760, 520));
                    play.stage.follow_mono();
                    play.stage.advance(700.0);
                    let file = format!("{}/mono-{name}-{scale}-{}x{}-{}", page.code(), size.0, size.1, lang.code());
                    play.keep(&file);
                    look(&mut play, lang, &file);
                }
            }
        }
    }
}

/// Paths and names from outside have no better place to break.
fn has_to_break(words: &str) -> bool {
    words.split_whitespace().any(|w| w.contains('/') || w.chars().count() > 24)
}

#[test]
fn no_word_breaks_in_wide_letters() {
    for scale in ["1", "2"] {
        every_page(scale, |play, _, file| {
            let broken: Vec<_> = play.stage.broken().iter().filter(|w| !has_to_break(w)).collect();
            assert!(broken.is_empty(), "{file}: {broken:?}");
        });
    }
}

#[test]
fn the_list_shows_its_words_whole() {
    every_page("1", |play, lang, file| {
        for page in Page::ALL {
            let all = play.stage.reach();
            let word = all
                .iter()
                .find(|r| r.id == Id::from(&*format!("page {}", page.code())))
                .unwrap_or_else(|| panic!("{page:?} in {file}"));
            // Every letter of JetBrains Mono is 0.6 of its size wide, and the size is 16.
            let title = page.title();
            let title = if lang == Lang::Tr { title.tr } else { title.en };
            let wide = title.chars().count() as f32 * 9.6;
            assert!((word.seen[2] - wide).abs() < 1.5, "{page:?} is {} wide in {file}, not {wide}", word.seen[2]);
        }
    });
}
