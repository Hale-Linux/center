//! The look of the desktop, as `hale-design` tells it.

use super::{cut, list, one_line, shorten, title};
use hale_ui::{Color, Words, t};
use serde::Deserialize;
use serde_json::{Map, Value};

/// How many of the last changes are shown.
const CHANGES: usize = 6;
/// More designs than anybody looks through.
const DESIGNS: usize = 60;

/// Night, day, or by the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hours {
    /// Always night.
    Night,
    /// Always day.
    Day,
    /// As the sun has it.
    Auto,
}

impl Hours {
    /// All of them, in the order they are shown.
    pub const ALL: [Hours; 3] = [Hours::Night, Hours::Day, Hours::Auto];

    /// Its name in a design.
    pub fn code(self) -> &'static str {
        match self {
            Hours::Night => "night",
            Hours::Day => "day",
            Hours::Auto => "auto",
        }
    }
}

/// What a small picture of a design is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sketch {
    /// Behind everything: the sky, or the plain colour of the wallpaper.
    pub sky: Color,
    /// The same from top to bottom, when the sky has colours of its own.
    pub heights: Option<[Color; 3]>,
    /// A window.
    pub sheet: Color,
    /// Its title.
    pub panel: Color,
    /// Main words.
    pub text: Color,
    /// Quiet words.
    pub quiet: Color,
    /// What is active.
    pub accent: Color,
    /// The ring and the line.
    pub ring: Color,
    /// The strip is at the top.
    pub top: bool,
    /// It is only as wide as what stands on it.
    pub compact: bool,
    /// It keeps a distance from the edge.
    pub floating: bool,
    /// Its height in pixels.
    pub height: f32,
    /// Windows are round.
    pub round: bool,
}

/// A design that can be taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    /// Names it.
    pub name: String,
    /// What people call it.
    pub title: Words,
    /// What it is like.
    pub about: Words,
    /// It is the one in use.
    pub present: bool,
    /// Its picture.
    pub sketch: Sketch,
}

/// A change that can be taken back.
#[derive(Clone, Debug, PartialEq)]
pub struct Restyled {
    /// Names it.
    pub id: String,
    /// When it was, in milliseconds since 1970.
    pub time: i64,
    /// What changed.
    pub text: Words,
}

/// Everything about the look.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    /// What the person calls it, may be empty.
    pub name: String,
    /// Its picture.
    pub sketch: Sketch,
    /// Night, day, or by the time.
    pub hours: Option<Hours>,
    /// What the person has made their own; empty when everything is as Hale came.
    pub own: Vec<Words>,
    /// The designs that can be taken.
    pub ready: Vec<Ready>,
    /// The last changes, newest first.
    pub changes: Vec<Restyled>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Preview {
    moods: Map<String, Value>,
    sky: Map<String, Value>,
    strip: Strip,
    wallpaper: Paper,
    radius: f32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Strip {
    position: String,
    width: String,
    floating: bool,
    height: f32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Paper {
    kind: String,
    color: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Shown {
    choice: String,
    mood: String,
    design: Map<String, Value>,
    result: Preview,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Listed {
    name: String,
    title: Words,
    about: Words,
    present: bool,
    mood: String,
    preview: Preview,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    id: String,
    time: String,
    text: Words,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Lists {
    designs: Option<Vec<Value>>,
    history: Option<Vec<Value>>,
}

fn color(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6 || h.len() == 8)?;
    let part = |i: usize| hex.get(i..i + 2).and_then(|p| u8::from_str_radix(p, 16).ok());
    Some(Color::rgba(part(0)?, part(2)?, part(4)?, if hex.len() == 8 { part(6)? } else { 255 }))
}

impl Preview {
    fn sketch(&self, mood: &str) -> Sketch {
        let day = mood == "day";
        let colors = self.moods.get(if day { "day" } else { "night" });
        // The colours of Hale stand in for one that is missing.
        let one = |name: &str, night: u32, light: u32| {
            let n = if day { light } else { night };
            let own = colors.and_then(|c| c.get(name)).and_then(Value::as_str).and_then(color);
            own.unwrap_or(Color::rgba((n >> 16) as u8, (n >> 8) as u8, n as u8, 255))
        };
        let sky = self.sky.get(if day { "day" } else { "night" });
        let height = |name: &str| sky.and_then(|s| s.get(name)).and_then(Value::as_str).and_then(color);
        let heights = || Some([height("top")?, height("middle")?, height("bottom")?]);
        Sketch {
            heights: matches!(self.wallpaper.kind.as_str(), "" | "sky").then(heights).flatten(),
            sky: color(&self.wallpaper.color).unwrap_or_else(|| one("sky", 0x1a_1c_1f, 0xe3_e6_e6)),
            sheet: one("sheet", 0x21_23_28, 0xff_ff_ff),
            panel: one("panel", 0x25_28_2d, 0xfa_f7_f2),
            text: one("text", 0xec_e9_e3, 0x2a_27_23),
            quiet: one("text3", 0x9a_96_8e, 0x65_5f_56),
            accent: one("accent", 0xc6_a0_6a, 0x92_70_3e),
            ring: one("ring", 0xec_e9_e3, 0x92_70_3e),
            top: self.strip.position == "top",
            compact: self.strip.width == "compact",
            floating: self.strip.floating,
            height: if self.strip.height.is_finite() { self.strip.height.clamp(40.0, 96.0) } else { 56.0 },
            round: self.radius >= 1.0,
        }
    }
}

/// The parts of a design, in the words of a person.
fn part(name: &str) -> Option<Words> {
    Some(match name {
        "colors" => t("Renkler", "Colours"),
        "wallpaper" => t("Duvar kağıdı", "Wallpaper"),
        "strip" => t("Uygulamaların durduğu çizgi", "The strip with your apps"),
        "fonts" => t("Yazı tipi ve yazıların boyu", "Fonts and the size of text"),
        "windows" => t("Pencerelerin biçimi", "The shape of windows"),
        "terminal" => t("Komut penceresi", "The window for commands"),
        "icons" => t("Simgeler", "Icons"),
        "cursor" => t("İmleç", "The pointer"),
        "motion" => t("Hareketlerin hızı", "How fast things move"),
        "keys" => t("Kısayolların", "Your shortcuts"),
        "look" => t("Gece ve gündüz seçimin", "Your choice of night or day"),
        _ => return None,
    })
}

const PARTS: [&str; 11] =
    ["colors", "wallpaper", "strip", "fonts", "windows", "terminal", "icons", "cursor", "motion", "keys", "look"];

impl Design {
    /// Reads the answers to `show`, `list` and `history`.
    pub fn read(show: &str, designs: &str, history: &str) -> Result<Self, super::Trouble> {
        let shown: Shown = super::read(show)?;
        // Without these two the page still shows the look and the way back.
        let lists = |json: &str| {
            super::read::<Lists>(json)
                .inspect_err(|e| eprintln!("hale-center: a list of the look: {e:?}"))
                .unwrap_or_default()
        };
        let mut name = shown.design.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
        one_line(&mut name, 60);
        let ready = list::<Listed>(lists(designs).designs).into_iter().filter(|l| is_plain(&l.name)).take(DESIGNS);
        let ready = ready.map(|mut l| {
            title(&mut l.title, 60);
            shorten(&mut l.about, 160);
            Ready {
                sketch: l.preview.sketch(&l.mood),
                name: l.name,
                title: l.title,
                about: l.about,
                present: l.present,
            }
        });
        let changes = list::<Entry>(lists(history).history).into_iter().filter(|e| is_plain(&e.id)).take(CHANGES);
        let changes = changes.map(|mut e| {
            shorten(&mut e.text, 300);
            Restyled { time: crate::time::parse(&e.time).unwrap_or_default(), id: e.id, text: e.text }
        });
        Ok(Design {
            sketch: shown.result.sketch(&shown.mood),
            hours: Hours::ALL.into_iter().find(|h| h.code() == shown.choice),
            own: PARTS.into_iter().filter(|p| shown.design.contains_key(*p)).filter_map(part).collect(),
            ready: ready.collect(),
            changes: changes.collect(),
            name,
        })
    }

    /// Nothing was chosen: this is what Hale came with.
    pub fn is_default(&self) -> bool {
        self.own.is_empty()
    }
}

/// Whether a name can be handed to the program again: never something that it could take for an option.
fn is_plain(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_alphanumeric())
        && name.len() <= 200
        && chars.all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
}

/// What came of a change.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Outcome {
    ok: bool,
    id: String,
    text: Words,
    errors: Vec<Value>,
}

/// Reads the answer to a change: what was done, and what takes it back.
pub fn restyled(json: &str) -> Result<(Words, String), super::Trouble> {
    let mut o: Outcome = super::read(json)?;
    if !o.ok {
        // These sentences are for the assistant, not for the person.
        let mut why = Value::from(o.errors).to_string();
        cut(&mut why, 2000);
        return Err(super::Trouble::Failed(why));
    }
    shorten(&mut o.text, 300);
    Ok((o.text, if is_plain(&o.id) { o.id } else { String::new() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_is_missing_or_wrong_the_page_has_something_to_show() {
        let d = Design::read("{}", "nothing", r#"{"history":null}"#).unwrap();
        assert!(d.is_default() && d.ready.is_empty() && d.changes.is_empty() && d.hours.is_none());
        assert_eq!(d.sketch.sky, Color::rgba(0x1a, 0x1c, 0x1f, 255));
        assert!(Design::read("half {", "{}", "{}").is_err());
        let list = r##"{"designs":[{"name":"--help"},{"name":"../x"},{"name":""},5,
            {"name":"a b","mood":"day","preview":{"moods":{"day":{"sky":"#010203","text":"red"}},"strip":{"height":9000}}}]}"##;
        let d = Design::read("{}", list, r#"{"history":[{"id":"-x"},{"id":"1-a","time":"?"}]}"#).unwrap();
        assert_eq!(d.ready.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["a b"]);
        let s = d.ready[0].sketch;
        assert_eq!((s.sky, s.text, s.height), (Color::rgba(1, 2, 3, 255), Color::rgba(0x2a, 0x27, 0x23, 255), 96.0));
        assert_eq!((d.changes.len(), d.changes[0].time), (1, 0));
    }

    #[test]
    fn a_sky_is_shown_only_whole_and_only_where_it_is_the_wallpaper() {
        let of = |kind: &str, sky: &str| {
            let list = format!(
                r#"{{"designs":[{{"name":"a","mood":"night","preview":{{"sky":{{"night":{sky}}},"wallpaper":{{"kind":"{kind}"}}}}}}]}}"#
            );
            Design::read("{}", &list, "{}").unwrap().ready[0].sketch.heights
        };
        let whole = r##"{"top":"#010101","middle":"#020202","bottom":"#030303"}"##;
        assert_eq!(of("sky", whole), Some([1, 2, 3].map(|n| Color::rgba(n, n, n, 255))));
        assert_eq!(of("picture", whole), None);
        assert_eq!(of("sky", r##"{"top":"#010101","middle":"red","bottom":"#030303"}"##), None);
        assert_eq!(of("sky", r##"{"haze":"#010101"}"##), None);
    }

    #[test]
    fn every_part_that_the_person_chose_is_named() {
        let d =
            Design::read(r#"{"choice":"auto","design":{"version":1,"name":"x","keys":{},"colors":{}}}"#, "{}", "{}");
        let d = d.unwrap();
        assert_eq!(d.own.iter().map(|w| w.en.as_ref()).collect::<Vec<_>>(), ["Colours", "Your shortcuts"]);
        assert_eq!((d.name.as_str(), d.hours), ("x", Some(Hours::Auto)));
        assert!(Design::read(r#"{"design":{"version":1,"name":"x"}}"#, "{}", "{}").unwrap().is_default());
    }

    #[test]
    fn a_refusal_is_no_sentence_for_the_person() {
        let no = restyled(r#"{"ok":false,"errors":[{"field":"name","text":"there is no design"}]}"#);
        assert!(matches!(no, Err(crate::model::Trouble::Failed(why)) if why.contains("there is no design")));
        let (text, id) = restyled(r#"{"ok":true,"id":"2026-a","text":{"tr":"a","en":"b"}}"#).unwrap();
        assert_eq!((text, id.as_str()), (t("a", "b"), "2026-a"));
        assert_eq!(restyled(r#"{"ok":true,"id":"--x"}"#).unwrap().1, "");
    }
}
