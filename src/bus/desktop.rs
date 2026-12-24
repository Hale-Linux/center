//! What the desktop does for this program: restart the computer, show a file.

use super::{Bus, Peer};
use crate::model::Trouble;

/// Plasma's own question before a restart: it lets open programs save first.
const LOGOUT: Peer = Peer { name: "org.kde.LogoutPrompt", path: "/LogoutPrompt", interface: "org.kde.LogoutPrompt" };
const LOGIN: Peer = Peer {
    name: "org.freedesktop.login1",
    path: "/org/freedesktop/login1",
    interface: "org.freedesktop.login1.Manager",
};
const FILES: Peer = Peer {
    name: "org.freedesktop.FileManager1",
    path: "/org/freedesktop/FileManager1",
    interface: "org.freedesktop.FileManager1",
};

/// Asks the desktop to restart the computer; without a desktop that can, the computer itself.
pub fn restart(session: &Bus, system: &Bus) -> Result<(), Trouble> {
    session.call(&LOGOUT, "promptReboot", &()).or_else(|_| system.call(&LOGIN, "Reboot", &true))
}

/// Shows a file in the file manager.
pub fn show_file(session: &Bus, path: &str) -> Result<(), Trouble> {
    session.call(&FILES, "ShowItems", &(vec![address(path)], ""))
}

/// The address of a file, with everything but plain letters and digits written in the long form.
fn address(path: &str) -> String {
    let mut all = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            all.push(char::from(b));
        } else {
            all.push_str(&format!("%{b:02X}"));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_with_spaces_and_letters_of_ours_becomes_an_address() {
        assert_eq!(address("/home/a/Hale raporu ş.txt"), "file:///home/a/Hale%20raporu%20%C5%9F.txt");
    }
}
