//! A report for a problem: facts about this computer and the log of this start in one text, without
//! anything that tells whose computer it is. It never leaves the computer by itself.

mod collect;
mod journal;
mod names;
mod redact;
mod run;
mod shapes;
mod typed;

pub use collect::Place;
pub use redact::Kind;
pub use run::Tools;

use crate::{
    facts::setting,
    model::{Event, Images},
    time,
};
use hale_ui::{Lang, Words, t};
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

/// What the services know and the report tells.
#[derive(Clone, Debug, Default)]
pub struct Said {
    /// The versions on this computer.
    pub images: Option<Images>,
    /// What haled did.
    pub events: Vec<Event>,
}

/// A part of a report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// What is in it.
    pub title: Words,
    /// The text, exactly as it is saved.
    pub text: String,
    /// How many lines that are.
    pub lines: usize,
}

/// A report, ready to be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// When it was made, in milliseconds since 1970.
    pub made: i64,
    /// The language it is written in.
    pub lang: Lang,
    /// Its parts.
    pub parts: Vec<Part>,
    /// What was taken out, and how many different ones.
    pub hidden: Vec<(Kind, usize)>,
}

/// Collects everything. Takes a few seconds.
pub fn collect(place: &Place, said: &Said, now: i64) -> Report {
    let (parts, redactor) = collect::parts(place, said);
    Report { made: now, lang: place.lang, parts, hidden: redactor.counts() }
}

impl Report {
    /// What was taken out: `2 ağ adı, 1 kullanıcı`.
    pub fn hidden(&self) -> Words {
        let list = |lang: Lang| {
            let one = |(kind, n): &(Kind, usize)| {
                let word = kind.word();
                let word = word.get(lang);
                let many = if lang == Lang::En && *n > 1 { plural(word) } else { word.to_owned() };
                format!("{n} {many}")
            };
            self.hidden.iter().map(one).collect::<Vec<_>>().join(", ")
        };
        t(list(Lang::Tr), list(Lang::En))
    }

    /// The whole text.
    pub fn text(&self) -> String {
        let word = |w: &Words| w.get(self.lang).to_owned();
        let when = time::Moment::of(self.made).file_name();
        let mut out = format!("{} {when}\n", word(&t("Hale sorun raporu", "Hale problem report")));
        if !self.hidden.is_empty() {
            let title = word(&t("Metinden silinenler", "Taken out of the text"));
            out.push_str(&format!("{title}: {}\n", word(&self.hidden())));
        }
        for part in &self.parts {
            out.push_str(&format!("\n== {} ==\n\n{}\n", word(&part.title), part.text));
        }
        out
    }
}

fn plural(word: &str) -> String {
    match word.strip_suffix("ess") {
        Some(stem) => format!("{stem}esses"),
        None => format!("{word}s"),
    }
}

/// Why a report was not written.
pub fn why(e: &std::io::Error) -> Words {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => t("Diskte yer kalmadı.", "The disk is full."),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            t("Belgeler klasörüne yazılamıyor.", "The Documents folder cannot be written to.")
        }
        _ => t("Belgeler klasöründe beklenmeyen bir hata oldu.", "Something went wrong in the Documents folder."),
    }
}

/// Writes the report into the documents of the person whose home this is. Only they can read it, and
/// nothing that is there already is touched.
pub fn save(report: &Report, home: &Path) -> std::io::Result<PathBuf> {
    let folder = documents(home);
    if !folder.is_dir() {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
    }
    let name = match report.lang {
        Lang::Tr => "Hale raporu",
        Lang::En => "Hale report",
    };
    let name = format!("{name} {}", time::Moment::of(report.made).file_name());
    for n in 1..100 {
        let more = if n == 1 { String::new() } else { format!(" ({n})") };
        let path = folder.join(format!("{name}{more}.txt"));
        match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
            Ok(mut file) => {
                let written = file.write_all(report.text().as_bytes()).and_then(|()| file.sync_all());
                if let Err(e) = written {
                    // Half a report helps nobody.
                    let _ = fs::remove_file(&path);
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Where the desktop keeps documents, in the words of `user-dirs.dirs`.
fn documents(home: &Path) -> PathBuf {
    let file = fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    match setting(&file, "XDG_DOCUMENTS_DIR") {
        Some(path) => match path.strip_prefix("$HOME") {
            Some(inside) => home.join(inside.trim_matches('/')),
            None if path.starts_with('/') => PathBuf::from(path),
            None => home.join("Documents"),
        },
        None => home.join("Documents"),
    }
}

#[cfg(test)]
#[path = "report_test.rs"]
mod tests;
