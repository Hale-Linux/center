//! Hears when somebody else changes the look: the assistant, or the person at another place. The kernel tells it
//! (inotify); nobody asks again and again.

use rustix::{
    fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags as W},
    io::Errno,
};
use std::{
    mem::MaybeUninit,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
    thread,
};

/// The folder of Hale below the settings of the person, and what `hale-design` replaces in it with every change.
const FOLDER: &str = "hale";
const FILES: [&str; 2] = ["design.json", "look.json"];

/// Where the person's settings are.
pub fn settings() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    set("XDG_CONFIG_HOME").or_else(|| Some(set("HOME")?.join(".config")))
}

/// Calls `changed` on another thread for as long as this program runs. It may be called more often than something has
/// changed. A person whose settings cannot be watched still sees a change with the next look at the page.
pub fn follow(settings: &Path, changed: impl Fn() + Send + 'static) {
    let folder = settings.join(FOLDER);
    let ear = inotify::init(CreateFlags::CLOEXEC).and_then(|ear| {
        // The folder is made with the first design and can go with the last.
        inotify::add_watch(&ear, settings, W::CREATE | W::MOVED_TO | W::ONLYDIR)?;
        listen(&ear, &folder);
        Ok(ear)
    });
    let started = ear.map_err(Into::into).and_then(|ear| {
        thread::Builder::new().name("look".into()).spawn(move || {
            if let Err(e) = hear(&ear, &folder, &changed) {
                eprintln!("hale-center: changes of the look are not heard any more: {e}");
            }
        })
    });
    if let Err(e) = started {
        eprintln!("hale-center: changes of the look are not heard: {e}");
    }
}

/// Listening once more to the same folder changes nothing.
fn listen(ear: &OwnedFd, folder: &Path) {
    let _ = inotify::add_watch(ear, folder, W::CLOSE_WRITE | W::MOVED_TO | W::MOVED_FROM | W::DELETE | W::ONLYDIR);
}

fn hear(ear: &OwnedFd, folder: &Path, changed: &impl Fn()) -> Result<(), Errno> {
    let mut room = [MaybeUninit::uninit(); 4096];
    let mut reader = Reader::new(ear, &mut room);
    loop {
        let event = match reader.next() {
            Ok(event) => event,
            Err(Errno::INTR) => continue,
            Err(e) => return Err(e),
        };
        let missed = event.events().contains(ReadFlags::QUEUE_OVERFLOW);
        let name = event.file_name().and_then(|n| n.to_str().ok()).unwrap_or_default();
        if missed || name == FOLDER {
            listen(ear, folder);
        }
        // What was put into a new folder before it was listened to counts as well.
        if missed || name == FOLDER || FILES.contains(&name) {
            changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::mpsc, time::Duration};

    #[test]
    fn a_change_is_heard_also_when_the_folder_comes_and_goes() {
        let home = std::env::temp_dir().join(format!("hale-center-follow-{}", std::process::id()));
        let folder = home.join(FOLDER);
        fs::create_dir_all(&home).unwrap();
        let (tell, told) = mpsc::channel();
        follow(&home, move || {
            let _ = tell.send(());
        });
        let heard = |what: &str| {
            told.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("{what} was not heard"));
            while told.recv_timeout(Duration::from_millis(200)).is_ok() {}
        };
        for _ in 0..2 {
            fs::create_dir(&folder).unwrap();
            heard("the folder");
            fs::write(folder.join("new"), "{}").unwrap();
            assert!(told.recv_timeout(Duration::from_millis(200)).is_err(), "another file is no change");
            fs::rename(folder.join("new"), folder.join("look.json")).unwrap();
            heard("a change");
            fs::remove_file(folder.join("look.json")).unwrap();
            heard("the way back");
            fs::remove_dir(&folder).unwrap();
            while told.recv_timeout(Duration::from_millis(200)).is_ok() {}
        }
        fs::remove_dir_all(&home).unwrap();
    }
}
