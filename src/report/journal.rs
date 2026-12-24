//! The log of this start, one line for every entry, without what apps and the assistant wrote: that is
//! about the person and not about the computer.

use super::typed;
use crate::time;
use serde::Deserialize;
use serde_json::Value;
use std::fmt::Write;

/// This many of the newest entries are read.
pub(super) const ENTRIES: &str = "20000";
/// Longer entries are cut; the trace of a crash still fits.
const LONGEST: usize = 8_000;

/// What `journalctl` is asked for.
pub(super) const ARGUMENTS: [&str; 7] = [
    "--boot",
    "--no-pager",
    "--quiet",
    "--output=json",
    "--output-fields=MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_COMM,_SYSTEMD_UNIT,_SYSTEMD_USER_UNIT,_SYSTEMD_USER_SLICE",
    "--lines",
    ENTRIES,
];

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    #[serde(rename = "__REALTIME_TIMESTAMP")]
    time: String,
    #[serde(rename = "MESSAGE")]
    message: Value,
    #[serde(rename = "PRIORITY")]
    priority: Value,
    #[serde(rename = "SYSLOG_IDENTIFIER")]
    from: Value,
    #[serde(rename = "_COMM")]
    program: Value,
    #[serde(rename = "_SYSTEMD_UNIT")]
    unit: Value,
    #[serde(rename = "_SYSTEMD_USER_UNIT")]
    user_unit: Value,
    #[serde(rename = "_SYSTEMD_USER_SLICE")]
    slice: Value,
}

/// Turns the output into lines. Errors and worse begin with `!`.
pub(super) fn lines(json: &str) -> String {
    let mut out = String::with_capacity(json.len() / 4);
    let mut day = None;
    for entry in json.lines().filter_map(|l| serde_json::from_str::<Entry>(l).ok()) {
        if is_private(&entry) {
            continue;
        }
        let ms = entry.time.parse::<i64>().unwrap_or(0) / 1000;
        if day.is_none_or(|d| !time::same_day(d, ms)) {
            let _ = writeln!(out, "{}", &time::Moment::of(ms).file_name()[..10]);
            day = Some(ms);
        }
        let from = [&entry.from, &entry.program].into_iter().find_map(text).unwrap_or_else(|| "?".to_owned());
        let grave = text(&entry.priority).and_then(|p| p.parse::<u8>().ok()).is_some_and(|p| p <= 3);
        let message = text(&entry.message).unwrap_or_default();
        let audit = from == "audit" || message.contains("audit(");
        let message = if audit { typed::readable(&message) } else { message };
        let _ = write!(out, "{} {}{}: ", time::exact(ms), if grave { "! " } else { "" }, from.trim());
        push(&mut out, message.trim_end());
        out.push('\n');
    }
    out
}

/// Parts of the desktop that are started like apps, but only tell about the computer.
const PARTS: [&str; 6] =
    ["org.kde.KScreen", "org.kde.kded", "org.kde.powerdevil", "org.kde.polkit", "org.freedesktop.", "org.halelinux."];

/// Apps run in units of their own that begin with `app-`. One that another program asked for on the bus is
/// `dbus-:1.2-org.kde.okular@0.service`, in a slice of the apps. Whatever Memo starts stays in its slice.
fn is_private(e: &Entry) -> bool {
    let unit = [&e.user_unit, &e.unit].into_iter().find_map(text).unwrap_or_default();
    let slice = text(&e.slice).unwrap_or_default();
    let asked_for = unit.starts_with("dbus-") && slice.starts_with("app") && !PARTS.iter().any(|p| unit.contains(p));
    unit.starts_with("app-") || asked_for || unit.starts_with("memo") || slice.starts_with("memo")
}

/// A text, or the list of bytes that stands for one with special characters.
fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Array(bytes) => {
            let bytes: Vec<u8> = bytes.iter().filter_map(|b| u8::try_from(b.as_u64()?).ok()).collect();
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        _ => None,
    }
}

/// Adds a message without colours and other signs for terminals; further lines are moved in.
fn push(out: &mut String, message: &str) {
    let mut chars = message.chars().take(LONGEST).peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' if chars.peek() == Some(&'[') => while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {},
            '\n' => out.push_str("\n    "),
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    if message.chars().nth(LONGEST).is_some() {
        out.push('…');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_become_lines_and_apps_are_left_out() {
        let json = r#"{"__REALTIME_TIMESTAMP":"1766534400123456","MESSAGE":"Linux version 7.1","PRIORITY":"5","SYSLOG_IDENTIFIER":"kernel"}
{"__REALTIME_TIMESTAMP":"1766534401000000","MESSAGE":"secret page","_SYSTEMD_USER_UNIT":"app-firefox@1.service","_SYSTEMD_UNIT":"user@1000.service"}
{"__REALTIME_TIMESTAMP":"1766534401000000","MESSAGE":"secret question","_SYSTEMD_USER_UNIT":"memo.service"}
{"__REALTIME_TIMESTAMP":"1766534401000000","MESSAGE":"secret command","_SYSTEMD_USER_UNIT":"run-u7.scope","_SYSTEMD_USER_SLICE":"memo.slice"}
{"__REALTIME_TIMESTAMP":"1766534401000000","MESSAGE":"secret book","_SYSTEMD_USER_UNIT":"dbus-:1.2-org.kde.okular@0.service","_SYSTEMD_USER_SLICE":"app-dbus\\x2d:1.2\\x2dorg.kde.okular.slice"}
{"__REALTIME_TIMESTAMP":"1766534401000000","MESSAGE":"no screen","_COMM":"kscreen","_SYSTEMD_USER_UNIT":"dbus-:1.2-org.kde.KScreen@0.service","_SYSTEMD_USER_SLICE":"app.slice"}
{"__REALTIME_TIMESTAMP":"1766534401000000","MESSAGE":"PROCTITLE proctitle=6C73002D6C","SYSLOG_IDENTIFIER":"audit"}
{"__REALTIME_TIMESTAMP":"1766534402000000","MESSAGE":[27,91,51,49,109,107,195,182,116,195,188,27,91,48,109,7],"PRIORITY":"3","_COMM":"kwin_wayland"}
not json
{"__REALTIME_TIMESTAMP":"1766534403000000","MESSAGE":"Process 7 dumped core.\n\nStack:\n#0 main","SYSLOG_IDENTIFIER":"systemd-coredump"}
{"__REALTIME_TIMESTAMP":"1766534404000000","MESSAGE":null}
"#;
        let out = lines(json);
        let without_times: Vec<&str> = out.lines().map(|l| l.split_once(' ').map_or(l, |x| x.1)).collect();
        assert_eq!(
            without_times[1..],
            [
                "kernel: Linux version 7.1",
                "kscreen: no screen",
                "audit: PROCTITLE proctitle=\"ls -l\"",
                "! kwin_wayland: kötü",
                "systemd-coredump: Process 7 dumped core.",
                "   ",
                "   Stack:",
                "   #0 main",
                "?: ",
            ]
        );
        assert_eq!(out.lines().next().unwrap().len(), 10, "the day stands above its lines");
        assert!(!out.contains("secret"));
    }

    #[test]
    fn a_very_long_entry_is_cut() {
        let mut out = String::new();
        push(&mut out, &"ş".repeat(LONGEST + 1));
        assert_eq!(out.chars().count(), LONGEST + 1);
        assert!(out.ends_with('…'));
    }
}
