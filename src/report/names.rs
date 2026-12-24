//! The names this computer knows and a report must not tell.

use super::{
    redact::{Kind, Name},
    run::Tools,
};
use crate::facts::setting;
use serde::Deserialize;
use std::{fs, path::Path, time::Duration};

const PATIENCE: Duration = Duration::from_secs(4);
const MOST: u64 = 256 << 10;

/// Collects them. What cannot be read, is left out: the shapes and the words around a name still
/// find most of it.
pub(super) fn known(root: &Path, tools: &Tools) -> Vec<Name> {
    let mut all = List::default();
    people(root, &mut all);
    let text = |name: &str| fs::read_to_string(root.join(name)).unwrap_or_default();
    all.add(Kind::Host, &[text("proc/sys/kernel/hostname").trim(), text("etc/hostname").trim()]);
    all.add(Kind::Host, &[setting(&text("etc/machine-info"), "PRETTY_HOSTNAME").unwrap_or_default()]);
    networks(tools, &mut all);
    for line in tools.run("bluetoothctl", &["--timeout", "2", "devices"], MOST, PATIENCE).unwrap_or_default().lines() {
        // `Device 3C:06:30:12:AB:CD Şeyma’nın kulaklığı`
        if let Some((_, name)) = line.strip_prefix("Device ").and_then(|l| l.split_once(' ')) {
            all.add(Kind::Device, &[name]);
        }
    }
    disks(tools, &mut all);
    serials(root, &mut all);
    all.names
}

#[derive(Default)]
struct List {
    names: Vec<Name>,
    things: usize,
}

impl List {
    /// Different names of one thing.
    fn add(&mut self, kind: Kind, names: &[&str]) {
        self.things += 1;
        for text in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if !self.names.iter().any(|n| n.kind == kind && n.text == text) {
                self.names.push(Name { kind, text: text.to_owned(), same_as: self.things });
            }
        }
    }
}

/// Everybody who has an account, with their full name and the parts of it.
fn people(root: &Path, all: &mut List) {
    for line in fs::read_to_string(root.join("etc/passwd")).unwrap_or_default().lines() {
        let fields: Vec<&str> = line.split(':').collect();
        let [login, _, uid, _, full, ..] = fields[..] else { continue };
        if !uid.parse::<u32>().is_ok_and(|uid| (1000..60_000).contains(&uid)) {
            continue;
        }
        let full = full.split(',').next().unwrap_or_default();
        let mut names = vec![login, full];
        names.extend(full.split_whitespace());
        all.add(Kind::User, &names);
    }
}

/// The networks this computer has been in, and those that are around.
fn networks(tools: &Tools, all: &mut List) {
    let ask = |args: &[&str]| tools.run("nmcli", args, MOST, PATIENCE).unwrap_or_default();
    for line in ask(&["-t", "-f", "TYPE,NAME", "connection", "show"]).lines() {
        let Some((kind, name)) = line.split_once(':') else { continue };
        // `lo` and `Wired connection 1` name nobody.
        if kind != "loopback" && !kind.contains("ethernet") {
            all.add(Kind::Network, &[&unescape(name)]);
        }
    }
    for name in ask(&["-t", "-f", "SSID", "device", "wifi", "list", "--rescan", "no"]).lines() {
        all.add(Kind::Network, &[&unescape(name)]);
    }
}

/// The names people gave their disks.
fn disks(tools: &Tools, all: &mut List) {
    #[derive(Deserialize)]
    struct Disks {
        blockdevices: Vec<Disk>,
    }
    #[derive(Deserialize)]
    struct Disk {
        name: String,
        label: Option<String>,
    }
    let text = tools.run("lsblk", &["--json", "--list", "--output", "NAME,LABEL"], MOST, PATIENCE).unwrap_or_default();
    let Ok(Disks { blockdevices: disks }) = serde_json::from_str(&text) else { return };
    for label in disks.iter().filter_map(|d| d.label.as_deref()) {
        // `zram0` is called like the place it is in, and that is no name.
        if !disks.iter().any(|d| d.name == label) {
            all.add(Kind::Device, &[label]);
        }
    }
}

/// nmcli writes `\:` for a colon and `\\` for a backslash.
fn unescape(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        all.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
    }
    all
}

/// The serial numbers of disks, batteries and whatever is plugged in.
fn serials(root: &Path, all: &mut List) {
    const PLACES: [(&str, &str); 5] = [
        ("sys/block", "device/serial"),
        ("sys/block", "wwid"),
        ("sys/bus/usb/devices", "serial"),
        ("sys/class/power_supply", "serial_number"),
        ("sys/class/dmi", "product_serial"),
    ];
    for (folder, file) in PLACES {
        for entry in fs::read_dir(root.join(folder)).into_iter().flatten().flatten() {
            let text = fs::read_to_string(entry.path().join(file)).unwrap_or_default();
            // `nvme.144d-5336…` and `t10.ATA …`: the parts tell as much as the whole.
            for part in text.split([' ', '.', '\n', '\0']).filter(|p| is_serial(p)) {
                all.add(Kind::Serial, &[part]);
            }
        }
    }
}

/// Whether this can only belong to one device. The controllers of the computer have the place they
/// are plugged in instead: `0000:00:14.0`.
fn is_serial(text: &str) -> bool {
    text.len() >= 6
        && text.bytes().any(|b| b.is_ascii_digit())
        && text.bytes().any(|b| b != b'0')
        && !text.contains(':')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_and_everything_with_a_name_is_known() {
        let root = std::env::temp_dir().join(format!("hale-center-names-{}", std::process::id()));
        let write = |name: &str, text: &str| {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            "etc/passwd",
            "root:x:0:0:Super User:/root:/bin/bash\nsdenizk:x:1000:1000:Şeyma Kaya,,:/home/sdenizk:/bin/bash\nnobody:x:65534:65534:Kernel:/:/sbin/nologin\n",
        );
        write("etc/hostname", "seyma-dizustu\n");
        write("etc/machine-info", "PRETTY_HOSTNAME=\"Şeyma’nın bilgisayarı\"\n");
        write("sys/block/nvme0n1/device/serial", "S64DNX0R312345      \n");
        write("sys/bus/usb/devices/usb1/serial", "0000:00:14.0\n");
        write(
            "bin/nmcli",
            "#!/bin/sh\ncase \"$*\" in *connection*) printf 'loopback:lo\\n802-3-ethernet:Wired connection 1\\n802-11-wireless:Kafe\\\\: Mola\\n';; *) printf 'Komşu\\n\\n';; esac\n",
        );
        write("bin/bluetoothctl", "#!/bin/sh\necho 'Device 3C:06:30:12:AB:CD Buds of Can'\n");
        write(
            "bin/lsblk",
            r#"#!/bin/sh
echo '{"blockdevices":[{"name":"zram0","label":"zram0"},{"name":"sda1","label":"Can’s photos"},{"name":"sdb","label":null}]}'
"#,
        );
        for tool in ["nmcli", "bluetoothctl", "lsblk"] {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(root.join("bin").join(tool), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let names = known(&root, &Tools { folder: Some(root.join("bin")) });
        let all: Vec<(Kind, &str)> = names.iter().map(|n| (n.kind, n.text.as_str())).collect();
        assert_eq!(
            all,
            [
                (Kind::User, "sdenizk"),
                (Kind::User, "Şeyma Kaya"),
                (Kind::User, "Şeyma"),
                (Kind::User, "Kaya"),
                (Kind::Host, "seyma-dizustu"),
                (Kind::Host, "Şeyma’nın bilgisayarı"),
                (Kind::Network, "Kafe: Mola"),
                (Kind::Network, "Komşu"),
                (Kind::Device, "Buds of Can"),
                (Kind::Device, "Can’s photos"),
                (Kind::Serial, "S64DNX0R312345"),
            ]
        );
        assert_eq!(names[0].same_as, names[3].same_as, "one person has one number");
        fs::remove_dir_all(root).unwrap();
    }
}
