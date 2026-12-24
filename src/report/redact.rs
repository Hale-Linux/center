//! Takes everything out of a text that tells who somebody is or where they are.
//!
//! Three kinds of finds: names this computer knows (the person, the networks, the serial numbers),
//! things that can be recognised by their shape (addresses of hardware and of networks, ids,
//! e-mails), and names that stand in a place where only a name can be. The same find always gets
//! the same number, so a report can still tell two networks apart.

use super::shapes;
use hale_ui::{Lang, Words, t};
use std::collections::HashMap;

/// What was taken out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// The name of a person.
    User,
    /// The name of this computer.
    Host,
    /// The name of a network.
    Network,
    /// The address of a piece of hardware.
    Hardware,
    /// A serial number.
    Serial,
    /// The name of a device that is connected by radio.
    Device,
    /// An address on the network.
    Address,
    /// An e-mail address.
    Mail,
    /// A number that names one disk, one connection or this computer.
    Id,
    /// A file or folder of the person.
    File,
    /// What was typed behind the name of a program.
    Command,
}

impl Kind {
    /// All of them, the most personal first.
    pub const ALL: [Kind; 11] = [
        Kind::User,
        Kind::Host,
        Kind::Network,
        Kind::Hardware,
        Kind::Serial,
        Kind::Device,
        Kind::Address,
        Kind::Mail,
        Kind::Id,
        Kind::File,
        Kind::Command,
    ];

    /// What stands in its place.
    pub fn word(self) -> Words {
        match self {
            Kind::User => t("kullanıcı", "user"),
            Kind::Host => t("bilgisayar adı", "computer name"),
            Kind::Network => t("ağ adı", "network name"),
            Kind::Hardware => t("donanım adresi", "hardware address"),
            Kind::Serial => t("seri numarası", "serial number"),
            Kind::Device => t("aygıt adı", "device name"),
            Kind::Address => t("ağ adresi", "network address"),
            Kind::Mail => t("e-posta", "e-mail address"),
            Kind::Id => t("kimlik", "id"),
            Kind::File => t("dosya", "file"),
            Kind::Command => t("komut", "command"),
        }
    }
}

/// A name this computer knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    /// What it names.
    pub kind: Kind,
    /// The name.
    pub text: String,
    /// Names the same thing as others with this number.
    pub same_as: usize,
}

/// A place in the text, and what is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Find {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
    /// Tells two finds of a kind apart.
    pub key: String,
}

/// The key of a person whose folder was found begins with this.
pub(super) const HOME: &str = "home ";

/// One way to write a name, in small letters.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Spelling {
    text: String,
    kind: Kind,
    key: String,
    /// An ordinary word, see [`ORDINARY`].
    ordinary: bool,
    /// So long that it is the name even as a part of another word.
    telling: bool,
}

/// Remembers what it has found, over all the parts of a report.
#[derive(Clone, Debug)]
pub struct Redactor {
    lang: Lang,
    spellings: Vec<Spelling>,
    numbers: HashMap<(Kind, String), usize>,
    counts: HashMap<Kind, usize>,
}

/// Words that are everywhere in the log of a computer. A person or a network with such a name is only
/// looked for where a name has to be; elsewhere the word says nothing about them.
const ORDINARY: &str = " access account active admin administrator agent alarm audio auto backup base bin block boot \
    bridge bus business cable camera can card case change channel chip clean client close cloud code config connect \
    connection console control core cups daemon data date dbus default depo desktop device disk display dock done down drive \
    error event fast fedora file files fire firewall first flat free game group guest hale help home host hotspot \
    hub image info input internet journal kablosuz kde kernel key keyboard kwin last launch laptop light link linux \
    list live load local lock login loop mail main manager mark master may media memo memory menu mobile mode model \
    monitor mount mouse name net network new next node none normal null office open other ozel panel pass phone pilot \
    plasma play port power print printer private profile proxy public query quick radio range ready recovery release remote \
    reset restart root router running safe scan screen search secure security server service session set shell side \
    signal silver site sky sleep smart socket sound source space speed start state station status stop storage store stream \
    super swap switch system table tablet target task team temp test time token tool touch tower tree trust tunnel type \
    unit update user users value video view virtual volume wan wayland web wheel wifi will win window windows wire wired wireless \
    wlan work workstation world write yedek zone ";

/// Whether a name cannot be told from an ordinary word.
fn is_ordinary(name: &str) -> bool {
    name.chars().count() < 4 || ORDINARY.contains(&format!(" {name} "))
}

impl Redactor {
    /// Will look for these names.
    pub fn new(lang: Lang, names: &[Name]) -> Self {
        let mut spellings = Vec::new();
        for n in names {
            let plain = plain(&n.text);
            let trimmed = plain.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ordinary = is_ordinary(&trimmed.to_lowercase());
            // A serial number is part of longer names anyway, such as those of disks.
            let telling = n.kind == Kind::Serial || !ordinary && trimmed.chars().count() >= 6;
            let key = format!("name {}", n.same_as);
            let spelled = |text: String| Spelling { text, kind: n.kind, key: key.clone(), ordinary, telling };
            spellings.extend(spell(trimmed).into_iter().map(spelled));
        }
        Self { lang, spellings, numbers: HashMap::new(), counts: HashMap::new() }
    }

    /// The text without anything personal.
    pub fn clean(&mut self, text: &str) -> String {
        let text = &plain(text);
        let mut finds = shapes::find(text);
        self.find_names(text, &mut finds);
        // What begins first counts; of two that begin together, the longer one.
        finds.sort_by(|a, b| a.from.cmp(&b.from).then(b.to.cmp(&a.to)));
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for f in finds {
            if f.from < at {
                // Two finds overlap: what is left of the second one goes too.
                at = at.max(f.to);
                continue;
            }
            out.push_str(&text[at..f.from]);
            out.push_str(&self.token(&f));
            at = f.to;
        }
        out.push_str(&text[at..]);
        out
    }

    /// How many different things of each kind were taken out.
    pub fn counts(&self) -> Vec<(Kind, usize)> {
        Kind::ALL.into_iter().filter_map(|k| Some((k, *self.counts.get(&k)?))).collect()
    }

    fn token(&mut self, f: &Find) -> String {
        // The same name was perhaps found by the words around it: then it is the one that is known.
        let bare = f.key.strip_prefix(HOME).unwrap_or(&f.key);
        let known = self.spellings.iter().find(|s| s.kind == f.kind && s.text == bare);
        let key = known.map_or_else(|| f.key.clone(), |s| s.key.clone());
        let count = self.counts.entry(f.kind).or_default();
        let number = *self.numbers.entry((f.kind, key)).or_insert_with(|| {
            *count += 1;
            *count
        });
        let word = f.kind.word();
        match f.kind {
            // There is one of these on most computers, and the others are not told apart.
            Kind::Host | Kind::File | Kind::Command => format!("[{}]", word.get(self.lang)),
            _ => format!("[{} {number}]", word.get(self.lang)),
        }
    }

    fn find_names(&self, text: &str, finds: &mut Vec<Find>) {
        // Only letters of ASCII change, so places in this copy are places in the text.
        let low = text.to_ascii_lowercase();
        for s in &self.spellings {
            // An ordinary word is the name of a network or a device only where a name has to be, and
            // that was looked at already.
            if s.ordinary && s.kind != Kind::User {
                continue;
            }
            for (from, _) in low.match_indices(s.text.as_str()) {
                let to = from + s.text.len();
                let fits = s.telling || shapes::is_word(text, from, to) && (!s.ordinary || is_named(&low, from, to));
                if fits {
                    finds.push(Find { from, to, kind: s.kind, key: s.key.clone() });
                }
            }
        }
    }
}

/// A text without signs that nobody sees. They could turn a line around, or stand in the middle of a name
/// so that it is not found.
fn plain(text: &str) -> String {
    let unseen = |c: char| {
        c.is_control() && c != '\n' && c != '\t'
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}')
            || matches!(c, '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    text.chars().filter(|c| !unseen(*c)).collect()
}

/// Whether a word stands where the name of a person has to be.
fn is_named(low: &str, from: usize, to: usize) -> bool {
    const BEFORE: [&str; 13] = [
        "/home/",
        "/run/media/",
        "user ",
        "user=",
        "user:",
        "user: ",
        "logname=",
        "login ",
        "account ",
        "owner=",
        "owner ",
        "acct=",
        "unix-user:",
    ];
    let before = low[..from].trim_end_matches(['"', '\'', '‘', '“']);
    let after = &low[to..];
    // `1000(deniz)`, as programs write a number with its name.
    let numbered = before.strip_suffix('(').is_some_and(|b| b.ends_with(|c: char| c.is_ascii_digit()));
    BEFORE.iter().any(|b| before.ends_with(b))
        || after.starts_with('@') && !after[1..].starts_with(|c: char| c.is_ascii_digit())
        || after.starts_with("(uid")
        || numbered && after.starts_with(')')
}

/// The ways a name can be written in a log, in small letters.
fn spell(name: &str) -> Vec<String> {
    let low = |s: &str| s.to_ascii_lowercase();
    let mut all = vec![low(name), low(&name.to_lowercase()), low(&name.to_uppercase())];
    let plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if !plain {
        let as_bytes = |keep: &dyn Fn(u8) -> bool, mark: &str| {
            let one = |b: u8| if keep(b) { char::from(b).to_string() } else { format!("{mark}{b:02x}") };
            name.bytes().map(one).collect::<String>()
        };
        // As wpa_supplicant, systemd and web addresses write what is not a plain letter.
        all.push(low(&as_bytes(&|b| (32..127).contains(&b) && b != b'\\' && b != b'"', "\\x")));
        all.push(low(&as_bytes(&|b| b.is_ascii_alphanumeric() || b"_.:".contains(&b), "\\x")));
        all.push(low(&as_bytes(&|b| b.is_ascii_alphanumeric() || b"-_.~".contains(&b), "%")));
        all.push(low(&name.replace(' ', "_")));
        all.push(low(&name.replace(' ', "-")));
    }
    all.sort();
    all.dedup();
    all
}

#[cfg(test)]
#[path = "redact_test.rs"]
mod tests;
