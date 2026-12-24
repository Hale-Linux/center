//! What a person typed, opened or looked up, in the lines of sudo, polkit, systemd, the audit of the kernel
//! and the resolver. The program stays, because it tells what went wrong; its arguments and the names of
//! files go.

use super::{redact::Kind, shapes::Add};

/// Everything of this kind in a line.
pub(super) fn find(line: &str, add: Add) {
    commands(line, add);
    units(line, add);
    looks(line, add);
    // Both `audit: AVC avc: …` and `kernel: audit: type=1400 audit(…): avc: …`.
    if line.contains("audit: ") {
        audit(line, add);
    }
}

/// Takes out what stands behind the program in a command.
fn arguments(line: &str, from: usize, to: usize, add: Add) {
    let Some(space) = line.get(from..to).and_then(|command| command.find(' ')) else { return };
    let first = from + space + 1;
    let rest = line[first..to].trim_end();
    if !rest.is_empty() {
        add(first, first + rest.len(), Kind::Command, rest);
    }
}

/// The lines of sudo, pkexec, cron and polkit.
fn commands(line: &str, add: Add) {
    let end = line.trim_end().len();
    for (at, key) in line.match_indices("COMMAND=") {
        let from = at + key.len();
        // pkexec writes it in brackets.
        let close = if line[..at].ends_with('[') { line[from..].rfind(']') } else { None };
        arguments(line, from, close.map_or(end, |e| from + e), add);
    }
    if let Some(from) = line.find(" ENV=").map(|at| at + 5).filter(|from| *from < end) {
        let to = line[from..end].find(" ; ").map_or(end, |e| from + e);
        add(from, to, Kind::Command, &line[from..to]);
    }
    if let Some(from) = line.find(") CMD (").map(|at| at + 7) {
        arguments(line, from, line[from..].rfind(')').map_or(end, |e| from + e), add);
    }
    // `… for system-bus-name::1.89 [/usr/bin/kate --new] (owned by unix-user:deniz)`
    let asking = line.find("unix-process:").or_else(|| line.find("system-bus-name:"));
    if let Some(asking) = asking
        && let Some(to) = line[asking..].find("] (owned by ").map(|e| asking + e)
        && let Some(from) = line[asking..to].find(" [").map(|e| asking + e + 2)
    {
        arguments(line, from, to, add);
    }
}

/// systemd describes a unit that lives only once by its command: `Started run-u5.service - /usr/bin/tar …`.
fn units(line: &str, add: Add) {
    for kind in [".service - ", ".scope - "] {
        let Some(at) = line.find(kind) else { continue };
        if !line[..at].rsplit(' ').next().is_some_and(|name| name.starts_with("run-")) {
            continue;
        }
        let from = at + kind.len();
        let told = line[from..].starts_with('[').then(|| line[from..].find("] ")).flatten();
        arguments(line, from + told.map_or(0, |e| e + 2), line.trim_end().len(), add);
    }
}

/// The place on the web somebody wanted to go to, and the title of a window.
fn looks(line: &str, add: Add) {
    if let Some(from) = line.find("question ").map(|at| at + 9)
        && let Some(to) = line[from..].find(" IN ").map(|e| from + e)
        && !line[from..to].contains(' ')
        // The kind of the answer follows: `A`, `AAAA`, `DNSKEY`.
        && line[to + 4..].starts_with(|c: char| c.is_ascii_uppercase())
    {
        add(from, to, Kind::Address, &line[from..to]);
    }
    for (at, key) in line.match_indices("caption=\"") {
        let from = at + key.len();
        // A title can have quotes in it: the last one that ends a word of the program closes it.
        let rest = line[from..].split(key).next().unwrap_or_default();
        let closes = |(i, _): &(usize, &str)| rest[i + 1..].chars().next().is_none_or(|c| "),\n".contains(c));
        if let Some((end, _)) = rest.match_indices('"').rfind(closes).filter(|(end, _)| *end > 0) {
            add(from, from + end, Kind::File, &line[from..from + end]);
        }
    }
}

/// Files in these places belong to the system. Those of a person are found by the name of the folder.
const KNOWN: [&str; 14] = [
    "/usr/",
    "/etc/",
    "/var/lib/",
    "/var/log/",
    "/run/",
    "/proc/",
    "/sys/",
    "/dev/",
    "/boot/",
    "/ostree/",
    "/sysroot/",
    "/bin/",
    "/lib",
    "/home/",
];

/// Kinds of files that can be those of a person, in the words of SELinux.
const PERSONAL: [&str; 11] =
    ["home", "tmp", "dosfs", "fusefs", "removable", "nfs", "cifs", "ntfs", "mnt_t", "unlabeled", "share_t"];

fn audit(line: &str, add: Add) {
    // An AVC tells only the last part of a path; what kind of file it is stands in `tcontext`.
    let context = line.split("tcontext=").nth(1).and_then(|c| c.split(' ').next());
    let personal = context.is_none_or(|c| PERSONAL.iter().any(|p| c.contains(p)));
    for (equals, _) in line.match_indices('=') {
        let key = line[..equals].rsplit(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
        let from = equals + 1;
        if key == "saddr" {
            let digits = line[from..].bytes().take_while(u8::is_ascii_hexdigit).count();
            add(from, from + digits, Kind::Address, &line[from..from + digits]);
            continue;
        }
        let Some(inside) = line[from..].strip_prefix('"') else { continue };
        let Some(end) = inside.find('"').filter(|end| *end > 0) else { continue };
        let (from, to, value) = (from + 1, from + 1 + end, &inside[..end]);
        match key {
            "proctitle" | "cmd" => arguments(line, from, to, add),
            "cwd" | "path" | "name" => {
                let known = value == "/" || value.contains(":[") || KNOWN.iter().any(|k| value.starts_with(k));
                if !known && (personal || value.starts_with('/')) {
                    add(from, to, Kind::File, value);
                }
            }
            // The words of a command one by one; the first is the program.
            _ if is_word_of_command(key) && key != "a0" => add(from, to, Kind::Command, value),
            _ => {}
        }
    }
}

fn is_word_of_command(key: &str) -> bool {
    key.strip_prefix('a').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The audit writes a text with a space or a special letter as a row of digits. Nobody could read that
/// before saving the report, and no name would be found in it: this writes it as a text again.
pub(super) fn readable(message: &str) -> String {
    const TEXTS: [&str; 9] = ["proctitle", "cmd", "cwd", "path", "name", "comm", "ocomm", "exe", "acct"];
    let words = message.starts_with("EXECVE") || message.contains("type=1309");
    let mut out = String::with_capacity(message.len());
    for word in message.split_inclusive(' ') {
        let body = word.trim_end_matches([' ', '\'', '\n']);
        let text = body.rsplit_once('=').and_then(|(before, digits)| {
            let key = before.rsplit(|c: char| !c.is_ascii_alphanumeric()).next()?;
            let holds = TEXTS.contains(&key) || words && is_word_of_command(key);
            holds.then(|| decoded(digits)).flatten().map(|text| (before, text))
        });
        match text {
            Some((before, text)) => {
                out.extend([before, "=\"", &text, "\"", &word[body.len()..]]);
            }
            None => out.push_str(word),
        }
    }
    out
}

/// `4B6F79` is `Koy`.
fn decoded(digits: &str) -> Option<String> {
    let b = digits.as_bytes();
    let fits = b.len() >= 2 && b.len().is_multiple_of(2) && b.iter().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F'));
    if !fits {
        return None;
    }
    let value = |d: u8| if d.is_ascii_digit() { d - b'0' } else { d - b'A' + 10 };
    let bytes: Vec<u8> = b.as_chunks().0.iter().map(|[high, low]| value(*high) << 4 | value(*low)).collect();
    let sign = |c: char| match c {
        '"' => '\'',
        c if c.is_control() => ' ',
        c => c,
    };
    Some(String::from_utf8_lossy(&bytes).trim_end_matches('\0').chars().map(sign).collect())
}

#[cfg(test)]
#[path = "typed_test.rs"]
mod tests;
