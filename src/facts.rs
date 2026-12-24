//! What this program can see for itself: the version, the disk, the memory, how the computer started.

use std::{fs, path::Path};

/// How much there is, and how much of it is free, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Space {
    /// Free for the person's files, or for more programs.
    pub free: u64,
    /// All of it.
    pub total: u64,
}

impl Space {
    /// What is in use.
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }

    /// Whether so little is left that things begin to fail.
    pub fn is_scarce(&self) -> bool {
        const GB: u64 = 1_000_000_000;
        self.total > 0 && (self.free < 2 * GB || self.free < 10 * GB && self.free < self.total / 20)
    }
}

/// Whether the firmware checked the system before it started it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SecureBoot {
    /// It did.
    On,
    /// It can, but it is switched off.
    Off,
    /// This computer has no such thing.
    #[default]
    Absent,
}

/// The facts of one look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The name and number of the system: `Hale 0.1`.
    pub system: String,
    /// The disk with the person's files and the programs.
    pub disk: Option<Space>,
    /// The memory; free is what programs could still have.
    pub memory: Option<Space>,
    /// How the computer started.
    pub secure_boot: SecureBoot,
    /// The parts that came new with this version of the system: the repository and its version.
    pub renewed: Vec<(String, String)>,
}

impl Facts {
    /// Looks at the computer whose files are below `root`: `/`, or a made-up one in a test.
    pub fn read(root: &Path) -> Self {
        let text = |name: &str| fs::read_to_string(root.join(name)).unwrap_or_default();
        Facts {
            system: system(&text("etc/os-release")),
            disk: disk(root),
            memory: memory(&text("proc/meminfo")),
            secure_boot: secure_boot(root),
            renewed: renewed(&text("usr/share/hale/versions.txt")),
        }
    }
}

/// The release line of Hale writes a line for every part: the repository, its version, the commit, and the version
/// before it if that was another one.
fn renewed(versions: &str) -> Vec<(String, String)> {
    let line = |l: &str| match l.split_whitespace().collect::<Vec<_>>()[..] {
        [name, version, _, _] if !name.starts_with('#') => {
            Some((name.to_owned(), version.trim_start_matches('v').to_owned()))
        }
        _ => None,
    };
    versions.lines().filter_map(line).collect()
}

/// The value of a line such as `NAME="Hale"`.
pub fn setting<'a>(file: &'a str, key: &str) -> Option<&'a str> {
    let value = file.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?.trim();
    let bare = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value);
    Some(bare).filter(|v| !v.is_empty())
}

fn system(os_release: &str) -> String {
    let name = setting(os_release, "NAME").unwrap_or("Hale");
    match setting(os_release, "VERSION") {
        Some(version) => format!("{name} {version}"),
        None => setting(os_release, "PRETTY_NAME").unwrap_or(name).to_owned(),
    }
}

/// The part of the disk that changes: everything a person adds is below `/var`.
fn disk(root: &Path) -> Option<Space> {
    let s = rustix::fs::statvfs(root.join("var").as_path()).ok()?;
    let block = if s.f_frsize > 0 { s.f_frsize } else { s.f_bsize };
    let space = Space { free: s.f_bavail.saturating_mul(block), total: s.f_blocks.saturating_mul(block) };
    (space.total > 0).then_some(space)
}

fn memory(meminfo: &str) -> Option<Space> {
    let size = |key: &str| {
        let line = meminfo.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
        line.split_whitespace().next()?.parse::<u64>().ok().map(|kib| kib.saturating_mul(1024))
    };
    Some(Space { free: size("MemAvailable")?, total: size("MemTotal")? }).filter(|m| m.total > 0)
}

/// The variable of the firmware has four bytes of attributes, then 1 or 0.
fn secure_boot(root: &Path) -> SecureBoot {
    let name = "sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
    match fs::read(root.join(name)).ok().as_deref() {
        Some([_, _, _, _, 1]) => SecureBoot::On,
        Some([_, _, _, _, _]) => SecureBoot::Off,
        _ => SecureBoot::Absent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn the_version_comes_from_the_system() {
        assert_eq!(system("NAME=\"Hale\"\nVERSION=\"0.1\"\nPRETTY_NAME=\"Hale 0.1\"\n"), "Hale 0.1");
        assert_eq!(system("NAME=Hale\nPRETTY_NAME=\"Hale (test)\"\n"), "Hale (test)");
        assert_eq!(system(""), "Hale");
        assert_eq!(setting("VERSION_ID=45\nVERSION=\"\"\n", "VERSION"), None);
    }

    #[test]
    fn a_part_with_a_version_before_it_came_new() {
        let list = "# what it is\ncore v0.2.1 5fd9adf\nmemo v5.3.1 50823be v5.3.0\ncenter v0.2.2 abc -\n\nbad\n";
        let all = [("memo".to_owned(), "5.3.1".to_owned()), ("center".to_owned(), "0.2.2".to_owned())];
        assert_eq!(renewed(list), all);
        assert!(renewed("").is_empty());
    }

    #[test]
    fn memory_is_what_programs_could_still_have() {
        let m =
            memory("MemTotal:        8000000 kB\nMemFree:          100000 kB\nMemAvailable:    5000000 kB\n").unwrap();
        assert_eq!((m.total, m.used()), (8_192_000_000, 3_072_000_000));
        assert_eq!(memory("MemTotal: a lot\n"), None);
    }

    #[test]
    fn a_disk_is_scarce_when_little_is_left_of_a_lot() {
        let scarce = |free, total| Space { free, total }.is_scarce();
        assert!(scarce(GB, 64 * GB) && scarce(9 * GB, 512 * GB));
        assert!(!scarce(11 * GB, 1000 * GB) && !scarce(5 * GB, 64 * GB) && !scarce(0, 0));
    }

    #[test]
    fn a_computer_without_the_firmware_has_no_secure_boot() {
        let root = std::env::temp_dir().join(format!("hale-center-facts-{}", std::process::id()));
        let dir = root.join("sys/firmware/efi/efivars");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(root.join("var")).unwrap();
        assert_eq!(Facts::read(&root).secure_boot, SecureBoot::Absent);
        let file = dir.join("SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c");
        for (value, wanted) in [(1, SecureBoot::On), (0, SecureBoot::Off)] {
            fs::write(&file, [6, 0, 0, 0, value]).unwrap();
            assert_eq!(Facts::read(&root).secure_boot, wanted);
        }
        assert!(Facts::read(&root).disk.unwrap().total > 0);
        fs::remove_dir_all(root).unwrap();
    }
}
