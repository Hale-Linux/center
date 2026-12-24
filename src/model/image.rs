//! The versions of the system on this computer.

use hale_ui::{Words, same};
use serde::Deserialize;

/// The tool of the system image.
pub const IMAGE_TOOL: &str = "sys_package_env";

/// One version of the system.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Image {
    /// The number of the version, may be empty.
    pub version: String,
    /// When it was made, as RFC 3339, may be empty.
    pub time: String,
    /// The one name that is never the same twice.
    pub digest: String,
    /// It is on the server and was not made after the one that runs, or nobody can tell.
    pub older: bool,
}

impl Image {
    /// The version as people see it: its number, else the beginning of its digest.
    pub fn label(&self) -> Words {
        let clean = |s: &str| s.chars().filter(|c| !c.is_control()).take(40).collect::<String>();
        if self.version.trim().is_empty() {
            let digest = self.digest.trim_start_matches("sha256:");
            return same(clean(digest).chars().take(12).collect::<String>());
        }
        same(clean(self.version.trim()))
    }

    /// When it was made, in milliseconds since 1970.
    pub fn made(&self) -> Option<i64> {
        crate::time::parse(&self.time)
    }
}

/// The versions on this computer: the output of `sys_package_env.bootc_status`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Images {
    /// The one that runs.
    pub running: Image,
    /// It starts after a restart.
    pub next: Option<Image>,
    /// It can be gone back to.
    pub previous: Option<Image>,
    /// It is known and not downloaded.
    pub available: Option<Image>,
    /// The previous one starts after a restart.
    pub goes_back: bool,
    /// An older version was started from the boot menu, and `next` is the newer one that starts again
    /// after a restart.
    pub returns: bool,
}

impl Images {
    /// The version on the server, if it is a new one. The one that somebody went back from is not: it is
    /// still on this computer.
    pub fn newer(&self) -> Option<&Image> {
        let is_here = |i: &Image| self.previous.as_ref().is_some_and(|p| p.digest == i.digest);
        self.available.as_ref().filter(|i| !i.older && !is_here(i))
    }

    /// Whether somebody went back: the previous version is the newer one.
    pub fn went_back(&self) -> bool {
        let previous = self.previous.as_ref().and_then(Image::made);
        matches!((previous, self.running.made()), (Some(a), Some(b)) if a > b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_always_has_a_name() {
        let numbered = Image { version: " 0.2\u{7} ".into(), ..Image::default() };
        assert_eq!(numbered.label(), same("0.2"));
        let bare = Image { digest: "sha256:0123456789abcdef0123".into(), ..Image::default() };
        assert_eq!(bare.label(), same("0123456789ab"));
    }
}
