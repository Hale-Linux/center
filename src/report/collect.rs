//! What a report is made of.

use super::{Part, Said, journal, names, redact::Redactor, run::Tools};
use crate::{
    facts::{Facts, SecureBoot},
    model::{Event, Image, Images, State},
    time,
};
use hale_ui::{Lang, Words, lang::bytes, t};
use std::{fmt::Write, fs, path::Path, time::Duration};

/// The computer a report is about.
#[derive(Clone, Debug)]
pub struct Place<'a> {
    /// Its files.
    pub root: &'a Path,
    /// Its programs.
    pub tools: Tools,
    /// The language of the report.
    pub lang: Lang,
}

const QUICK: Duration = Duration::from_secs(8);
const LONG: Duration = Duration::from_secs(40);
const MOST: u64 = 2 << 20;
const MOST_LOG: u64 = 64 << 20;

/// All parts, already without anything personal.
pub(super) fn parts(place: &Place, said: &Said) -> (Vec<Part>, Redactor) {
    let mut redactor = Redactor::new(place.lang, &names::known(place.root, &place.tools));
    let nothing = place.word(t("Bilgi alınamadı.", "No information could be read."));
    let mut all = Vec::new();
    let mut add = |title: Words, text: String| {
        let text = redactor.clean(text.trim_end());
        let text = if text.trim().is_empty() { nothing.clone() } else { text };
        let lines = text.lines().count();
        all.push(Part { title, text, lines });
    };
    add(t("Sistem", "System"), place.system(said));
    add(t("Donanım", "Hardware"), place.hardware());
    add(t("Diskler", "Disks"), place.run("lsblk", &["--output", "NAME,SIZE,TYPE,FSTYPE,MODEL,RO"]));
    add(t("Hata veren hizmetler", "Failed services"), place.services());
    add(t("Ağ", "Network"), place.network());
    add(t("Yapılanlar", "What was done"), place.events(said));
    add(t("Kayıtlar", "Log"), place.log());
    (all, redactor)
}

impl Place<'_> {
    fn word(&self, words: Words) -> String {
        words.get(self.lang).to_owned()
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.root.join(name)).unwrap_or_default().trim().to_owned()
    }

    fn run(&self, program: &str, args: &[&str]) -> String {
        self.tools.run(program, args, MOST, QUICK).unwrap_or_default()
    }

    fn system(&self, said: &Said) -> String {
        let facts = Facts::read(self.root);
        let mut out = String::new();
        let mut line = |name: Words, value: String| {
            if !value.is_empty() {
                let _ = writeln!(out, "{}: {value}", name.get(self.lang));
            }
        };
        let image = |i: &Image| [i.version.as_str(), &i.time, &i.digest].join("  ").trim().to_owned();
        line(t("Sürüm", "Version"), facts.system.clone());
        if let Some(Images { running, next, previous, goes_back, .. }) = &said.images {
            line(t("Çalışan", "Running"), image(running));
            line(
                t("Sırada", "Next"),
                next.as_ref().or(previous.as_ref().filter(|_| *goes_back)).map(image).unwrap_or_default(),
            );
            line(t("Önceki", "Previous"), previous.as_ref().map(image).unwrap_or_default());
        }
        line(t("Çekirdek", "Kernel"), self.file("proc/sys/kernel/osrelease"));
        line(t("Başlatma satırı", "Kernel command line"), self.file("proc/cmdline"));
        let variable = |name: &str| std::env::var(name).unwrap_or_default();
        let desktop = [variable("XDG_CURRENT_DESKTOP"), variable("XDG_SESSION_TYPE")].join(" ");
        line(t("Masaüstü", "Desktop"), desktop.trim().to_owned());
        line(t("Dil", "Language"), variable("LANG"));
        let up = self.file("proc/uptime").split('.').next().and_then(|s| s.parse::<u64>().ok());
        line(
            t("Açık kaldığı süre", "Running for"),
            up.map(|s| format!("{}:{:02}", s / 3600, s / 60 % 60)).unwrap_or_default(),
        );
        let space =
            |s: crate::facts::Space| format!("{} / {}", bytes(s.free).get(self.lang), bytes(s.total).get(self.lang));
        line(t("Boş yer", "Free space"), facts.disk.map(space).unwrap_or_default());
        line(t("Boş bellek", "Free memory"), facts.memory.map(space).unwrap_or_default());
        let boot = match facts.secure_boot {
            SecureBoot::On => t("açık", "on"),
            SecureBoot::Off => t("kapalı", "off"),
            SecureBoot::Absent => t("yok", "not there"),
        };
        line(t("Güvenli önyükleme", "Secure Boot"), self.word(boot));
        let selinux = match self.file("sys/fs/selinux/enforce").as_str() {
            "1" => "enforcing",
            "0" => "permissive",
            _ => "",
        };
        line("SELinux".into(), selinux.to_owned());
        out
    }

    fn hardware(&self) -> String {
        let dmi = |name: &str| self.file(&format!("sys/class/dmi/id/{name}"));
        let mut out = String::new();
        let computer = [dmi("sys_vendor"), dmi("product_name"), dmi("product_version")].join(" ");
        let board = [dmi("board_vendor"), dmi("board_name")].join(" ");
        let firmware = [dmi("bios_vendor"), dmi("bios_version"), dmi("bios_date")].join(" ");
        let info = self.file("proc/cpuinfo");
        let model = info.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(": "));
        let count = info.lines().filter(|l| l.starts_with("processor")).count();
        let cpu = model.map(|m| format!("{count} x {}", m.1)).unwrap_or_default();
        for (name, value) in [
            (t("Bilgisayar", "Computer"), computer),
            (t("Anakart", "Board"), board),
            (t("Donanım yazılımı", "Firmware"), firmware),
            (t("İşlemci", "Processor"), cpu),
        ] {
            if !value.trim().is_empty() {
                let _ = writeln!(out, "{}: {}", name.get(self.lang), value.trim());
            }
        }
        for list in [self.run("lspci", &["-nnk"]), self.run("lsusb", &[])] {
            if !list.is_empty() {
                let _ = write!(out, "\n{list}");
            }
        }
        out
    }

    fn services(&self) -> String {
        let list = ["--failed", "--plain", "--no-legend", "--no-pager"];
        let of_user = ["--user", "--failed", "--plain", "--no-legend", "--no-pager"];
        let all = [self.run("systemctl", &list), self.run("systemctl", &of_user)].concat();
        if all.trim().is_empty() { self.word(t("Hata veren hizmet yok.", "No service has failed.")) } else { all }
    }

    fn network(&self) -> String {
        let state = self.run("nmcli", &["-t", "-f", "STATE,CONNECTIVITY", "general"]);
        let devices = self.run("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "device"]);
        [state, devices].concat()
    }

    /// What haled did. What the person asked the assistant for is not in here, nor what others wrote: haled
    /// describes a command by the command, and a restore point by the name somebody gave it.
    fn events(&self, said: &Said) -> String {
        let line = |e: &Event| {
            let state = match e.state {
                State::Running => "running",
                State::Waiting => "waiting",
                State::Done => "done",
                State::Failed => "failed",
                State::Refused => "refused",
                State::Undone => "undone",
                State::Other => "?",
            };
            let when = time::Moment::of(e.time).file_name();
            let foreign = ["sandbox_run", "distrobox_exec"].contains(&e.action.as_str()) || e.is_about_point();
            let (title, detail) = (e.title.get(self.lang), if foreign { "" } else { e.detail.get(self.lang) });
            format!("{when}  {}.{}  {state}  {title} {detail}", e.tool, e.action).trim_end().to_owned()
        };
        if said.events.is_empty() {
            return self.word(t("Henüz bir şey yapılmadı.", "Nothing has been done yet."));
        }
        said.events.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    fn log(&self) -> String {
        let json = self.tools.run("journalctl", &journal::ARGUMENTS, MOST_LOG, LONG).unwrap_or_default();
        journal::lines(&json)
    }
}
