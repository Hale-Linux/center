//! Finds what can be recognised by its shape or by the words around it.

use super::{
    redact::{Find, HOME, Kind},
    typed,
};

/// Whether nothing that belongs to a word stands directly before or after this place.
pub(super) fn is_word(text: &str, from: usize, to: usize) -> bool {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let before = &text[..from];
    (!letter(before.chars().next_back()) || is_sign(before)) && !letter(text[to..].chars().next())
}

/// Whether a text ends with a sign that is written as a number: `\x20` or `%20`.
fn is_sign(before: &str) -> bool {
    let Some(rest) = before.len().checked_sub(2).and_then(|at| before.split_at_checked(at)) else { return false };
    rest.1.bytes().all(hex) && (rest.0.ends_with("\\x") || rest.0.ends_with('%'))
}

/// Everything in a text that has a telling shape.
pub(super) fn find(text: &str) -> Vec<Find> {
    let mut finds = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let mut add = |from: usize, to: usize, kind: Kind, key: &str| {
            // systemd writes `-` as `\x2d` in the name of a unit; it is the same thing.
            let key = key.to_ascii_lowercase().replace("\\x2d", "-");
            finds.push(Find { from: start + from, to: start + to, kind, key });
        };
        homes(line, &mut add);
        networks(line, &mut add);
        serials(line, &mut add);
        disks(line, &mut add);
        shapes(line, &mut add);
        typed::find(line, &mut add);
        start += line.len();
    }
    finds
}

pub(super) type Add<'a> = &'a mut dyn FnMut(usize, usize, Kind, &str);

fn hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

/// How many bytes from `at` on are digits of a hexadecimal number.
fn run(b: &[u8], at: usize) -> usize {
    b[at..].iter().take_while(|b| hex(**b)).count()
}

/// Goes through a line once and tries every shape where a word begins.
fn shapes(line: &str, add: Add) {
    let b = line.as_bytes();
    let mut before = None;
    let mut last = usize::MAX;
    let mut i = 0;
    while let Some(c) = line[i..].chars().next() {
        // systemd writes `-` inside of a name as `\x2d`; what follows is the beginning of a word.
        if b[i..].starts_with(b"\\x") && i + 4 <= b.len() && run(b, i + 2) >= 2 {
            (i, before) = (i + 4, None);
            continue;
        }
        let fresh = before.is_none_or(|p: char| !p.is_alphanumeric()) && (c.is_alphanumeric() || c == ':');
        // The second of two addresses in `192.168.1.10-192.168.1.50`.
        let ranged = last != usize::MAX && last + 1 == i;
        let found = fresh.then(|| {
            mac(b, i)
                .or_else(|| wired_name(b, i))
                .or_else(|| id(b, i))
                .or_else(|| ipv4(b, i, ranged))
                .or_else(|| ipv6(b, i))
                .or_else(|| mail(line, i))
        });
        if let Some((to, kind)) = found.flatten() {
            let key: String = match kind {
                Kind::Hardware => line[i..to].chars().filter(char::is_ascii_hexdigit).collect(),
                _ => line[i..to].to_owned(),
            };
            add(i, to, kind, &key);
            (i, last, before) = (to, to, Some('x'));
        } else {
            i += c.len_utf8();
            before = Some(c);
        }
    }
}

/// `3c:06:30:12:ab:cd`, with `-` or `_` as well, and longer ones.
fn mac(b: &[u8], from: usize) -> Option<(usize, Kind)> {
    let sign = *b.get(from + 2)?;
    if !b":-_".contains(&sign) {
        return None;
    }
    let (mut at, mut pairs) = (from, 0);
    while at + 2 <= b.len() && run(b, at) == 2 {
        pairs += 1;
        at += 2;
        if b.get(at) != Some(&sign) || b.get(at + 1).is_none_or(|b| !hex(*b)) {
            break;
        }
        at += 1;
    }
    let end = if b.get(at.wrapping_sub(1)) == Some(&sign) { at - 1 } else { at };
    let open = b.get(end).is_some_and(u8::is_ascii_alphanumeric);
    (pairs >= 6 && !open).then_some((end, Kind::Hardware))
}

/// `enx3c063012abcd`: a network card that is named after its address.
fn wired_name(b: &[u8], from: usize) -> Option<(usize, Kind)> {
    let start = [b"enx", b"wlx", b"wwx"].into_iter().any(|p| b[from..].starts_with(p));
    (start && run(b, from + 3) == 12 && !b.get(from + 15).is_some_and(u8::is_ascii_alphanumeric))
        .then_some((from + 15, Kind::Hardware))
}

/// An id such as `8c1a0b52-…`, also the way systemd writes it, or 32 digits in one piece.
fn id(b: &[u8], from: usize) -> Option<(usize, Kind)> {
    let first = run(b, from);
    let closed = |to: usize| !b.get(to).is_some_and(u8::is_ascii_alphanumeric);
    if first == 32 && closed(from + 32) {
        return Some((from + 32, Kind::Id));
    }
    if first != 8 {
        return None;
    }
    let mut at = from + 8;
    for size in [4, 4, 4, 12] {
        at += if b[at..].starts_with(b"\\x2d") {
            4
        } else if b.get(at) == Some(&b'-') {
            1
        } else {
            return None;
        };
        if at >= b.len() || run(b, at) != size {
            return None;
        }
        at += size;
    }
    closed(at).then_some((at, Kind::Id))
}

/// `192.168.1.20`, but not the numbers of a version and not this computer itself.
fn ipv4(b: &[u8], from: usize, ranged: bool) -> Option<(usize, Kind)> {
    if !b[from].is_ascii_digit() || from > 0 && b".-_+~".contains(&b[from - 1]) && !ranged {
        return None;
    }
    let (to, parts) = four_numbers(b, from)?;
    let ranges = b.get(to) == Some(&b'-') && b.get(to + 1).is_some() && four_numbers(b, to + 1).is_some();
    let more = !ranges && b.get(to).is_some_and(|c| c.is_ascii_alphanumeric() || b"-_+~".contains(c));
    let version = b.get(to) == Some(&b'.') && b.get(to + 1).is_some_and(u8::is_ascii_digit);
    let public = !matches!(parts, [127, ..] | [0, 0, 0, _] | [255, 255, ..] | [224..=239, ..]);
    (!more && !version && public).then_some((to, Kind::Address))
}

/// Four numbers up to 255 with dots between them, and where they end.
fn four_numbers(b: &[u8], from: usize) -> Option<(usize, [u32; 4])> {
    let (mut at, mut parts) = (from, [0u32; 4]);
    for (n, part) in parts.iter_mut().enumerate() {
        if n > 0 {
            if b.get(at) != Some(&b'.') {
                return None;
            }
            at += 1;
        }
        let digits = b.get(at..)?.iter().take_while(|b| b.is_ascii_digit()).count();
        if !(1..=3).contains(&digits) {
            return None;
        }
        *part = b[at..at + digits].iter().fold(0, |v, d| v * 10 + u32::from(d - b'0'));
        if *part > 255 {
            return None;
        }
        at += digits;
    }
    Some((at, parts))
}

/// `fe80::3e06:30ff:fe12:abcd`, but neither a time nor a name in a program.
fn ipv6(b: &[u8], from: usize) -> Option<(usize, Kind)> {
    let mut to = from + b[from..].iter().take_while(|c| hex(**c) || **c == b':').count();
    while to > from + 2 && b[to - 1] == b':' && b[to - 2] != b':' {
        to -= 1;
    }
    let word = std::str::from_utf8(&b[from..to]).ok()?;
    let colons = word.matches(':').count();
    let short = word.contains("::");
    let sized = word.split(':').all(|g| g.len() <= 4);
    let digits = word.bytes().any(|c| c.is_ascii_digit()) && word.len() > 3;
    let open = b.get(to).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    if !sized || !digits || open || !(colons == 7 || short && (2..=7).contains(&colons)) {
        return None;
    }
    // `::ffff:192.168.1.20` ends like the older kind.
    let group = to - word.rsplit(':').next().map_or(0, str::len);
    let to = if b.get(to) == Some(&b'.') { four_numbers(b, group).map_or(to, |f| f.0) } else { to };
    Some((to, Kind::Address))
}

const UNITS: [&str; 11] =
    ["service", "socket", "scope", "slice", "timer", "mount", "automount", "target", "path", "device", "swap"];

/// `deniz@example.org`, but not the name of a unit such as `user@1000.service`.
fn mail(line: &str, from: usize) -> Option<(usize, Kind)> {
    let rest = &line[from..];
    let name = rest.find(|c: char| !(c.is_alphanumeric() || "._%+-".contains(c)))?;
    let after = rest[name..].strip_prefix('@')?;
    let host = after.find(|c: char| !(c.is_alphanumeric() || ".-".contains(c))).unwrap_or(after.len());
    let host = after[..host].trim_end_matches(['.', '-']);
    let last = host.rsplit_once('.')?.1;
    let real = name > 0 && last.len() > 1 && last.chars().all(char::is_alphabetic) && !UNITS.contains(&last);
    real.then_some((from + name + 1 + host.len(), Kind::Mail))
}

/// Files and folders of a person: `/home/deniz/Belgeler/…`. Hidden ones hold settings and stay
/// readable, the others are cut.
fn homes(line: &str, add: Add) {
    for root in ["/home/", "/run/media/"] {
        for (at, _) in line.match_indices(root) {
            let person = at + root.len();
            let rest = &line[person..];
            let end = rest.find(|c: char| c == '/' || is_end(c) || c == ' ').unwrap_or(rest.trim_end().len());
            if end == 0 {
                continue;
            }
            add(person, person + end, Kind::User, &format!("{HOME}{}", &rest[..end]));
            let Some(inside) = rest[end..].strip_prefix('/') else { continue };
            const PRIVATE: [&str; 4] =
                [".local/share/Trash/", ".local/share/RecentDocuments/", ".cache/thumbnails/", ".thunderbird/"];
            let hidden = inside.starts_with('.') && root == "/home/";
            let from = match PRIVATE.iter().find(|p| inside.starts_with(**p)) {
                Some(p) => p.len(),
                None if hidden => continue,
                None => 0,
            };
            let first = person + end + 1 + from;
            let to = first + path_end(&line[first..], line[..at].chars().next_back());
            if to > first {
                add(first, to, Kind::File, &line[first..to]);
            }
        }
    }
}

fn is_end(c: char) -> bool {
    c.is_control() || "\"'`,;:()[]{}<>|’”".contains(c)
}

/// Where the name of a file ends. It may have spaces: in quotes it goes to the closing one, else to
/// the next sign that ends a part of a sentence.
fn path_end(rest: &str, before: Option<char>) -> usize {
    let quote = before.and_then(|c| match c {
        '"' | '\'' | '`' => Some(c),
        '“' => Some('”'),
        '‘' => Some('’'),
        '(' => Some(')'),
        _ => None,
    });
    let line = rest.trim_end_matches(['\n', '\r']).len();
    if let Some(end) = quote.and_then(|q| rest[..line].find(q)) {
        return end;
    }
    let ends = [": ", ", ", "; ", "\"", "' ", " (", ") ", " -> ", " => "];
    ends.iter().filter_map(|e| rest[..line].find(e)).min().unwrap_or(line)
}

/// Names of networks where a program says that one follows.
fn networks(line: &str, add: Add) {
    // Before a name in quotes.
    const QUOTED: [&str; 12] = [
        "ssid=",
        "ssid ",
        "ssid: ",
        "'ssid' value ",
        "connection ",
        "wireless network ",
        "wi-fi network ",
        "network ",
        "access point ",
        "policy: set ",
        "hotspot ",
        "vpn ",
    ];
    let low = line.to_ascii_lowercase();
    for key in QUOTED {
        for (at, _) in low.match_indices(key) {
            let from = at + key.len();
            let Some(quote @ ('\'' | '"')) = line[from..].chars().next() else { continue };
            let inside = &line[from + 1..];
            // A name can have quotes in it; the last one that ends a word closes it.
            let closes = |(i, _): &(usize, &str)| {
                !inside[i + 1..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '\'')
            };
            let Some((end, _)) = inside.match_indices(quote).find(closes) else { continue };
            if end > 0 {
                add(from + 1, from + 1 + end, Kind::Network, &inside[..end]);
            }
        }
    }
    // iwd writes them without quotes.
    if let Some(at) = low.find("ssid: ").map(|at| at + 6).filter(|at| !line[*at..].starts_with(['\'', '"'])) {
        let end = line[at..].find(", ").unwrap_or(line[at..].trim_end().len());
        if end > 0 {
            add(at, at + end, Kind::Network, &line[at..at + end]);
        }
    }
    // What the person does with a connection is written down with its name.
    if low.contains("op=\"connection")
        && let Some(from) = low.find(" name=\"").map(|at| at + 7)
        && let Some(end) = line[from..].find('"').filter(|end| *end > 0)
    {
        add(from, from + end, Kind::Network, &line[from..from + end]);
    }
}

/// What a program calls a serial number.
fn serials(line: &str, add: Add) {
    const KEYS: [(&str, Kind); 11] = [
        ("serialnumber", Kind::Serial),
        ("serial number", Kind::Serial),
        ("serial no", Kind::Serial),
        ("serial", Kind::Serial),
        ("s/n", Kind::Serial),
        ("wwn", Kind::Serial),
        ("wwid", Kind::Serial),
        ("eui", Kind::Serial),
        ("naa", Kind::Serial),
        ("partuuid", Kind::Id),
        ("uuid", Kind::Id),
    ];
    let low = line.to_ascii_lowercase();
    for (key, kind) in KEYS {
        for (at, _) in low.match_indices(key) {
            let after = &line[at + key.len()..];
            let skipped = after.len() - after.trim_start_matches([' ', ':', '=', '#', '"', '\'', '.', '_', '-']).len();
            let from = at + key.len() + skipped;
            let rest = &line[from..];
            let end = rest.find(|c: char| !(c.is_alphanumeric() || "-_.".contains(c))).unwrap_or(rest.len());
            let word = rest[..end].trim_end_matches(['.', '-']);
            let numbered = word.bytes().any(|b| b.is_ascii_digit());
            // `serial8250`, `serial port 3`: that is not a number of this one device.
            if skipped > 0 && word.len() >= 6 && numbered && !word.contains(".service") {
                add(from, from + word.len(), kind, word);
            }
        }
    }
}

/// The names of a disk in `/dev/disk/by-…/`, also in the way systemd writes them for a unit:
/// `dev-disk-by\x2duuid-1A2B\x2d3C4D.device`.
fn disks(line: &str, add: Add) {
    for (name, kind) in [("uuid", Kind::Id), ("partuuid", Kind::Id), ("label", Kind::Device), ("id", Kind::Serial)] {
        for place in [format!("by-{name}/"), format!("by\\x2d{name}-")] {
            for (at, _) in line.match_indices(&place) {
                let from = at + place.len();
                let disk = &line[from..][..disk_end(&line[from..])];
                if kind != Kind::Serial {
                    if !disk.is_empty() {
                        add(from, from + disk.len(), kind, disk);
                    }
                    continue;
                }
                // `usb-SanDisk_Cruzer_4C530001160510115270-0:0`: only the number names this one alone.
                let mut start = from;
                for piece in disk.split("\\x2d") {
                    for part in piece.split(['_', '-']) {
                        if part.len() >= 8 && part.bytes().filter(u8::is_ascii_digit).count() >= 4 {
                            add(start, start + part.len(), kind, part);
                        }
                        start += part.len() + 1;
                    }
                    // The last part had no sign behind it, but `\x2d`.
                    start += 3;
                }
            }
        }
    }
}

/// Where the name of a disk ends: before the dots of a sentence, and before the kind of the unit.
fn disk_end(rest: &str) -> usize {
    let mut at = 0;
    while let Some(c) = rest[at..].chars().next() {
        if rest[at..].starts_with("\\x") || c.is_alphanumeric() || "-_.:+".contains(c) {
            at += c.len_utf8();
        } else {
            break;
        }
    }
    let name = rest[..at].trim_end_matches(['.', ':']);
    UNITS.iter().find_map(|u| name.strip_suffix(u)?.strip_suffix('.')).unwrap_or(name).len()
}
