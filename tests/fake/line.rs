//! A bus of its own, and the program's side of it without a window.

use hale_center::{
    bus::Heard,
    model::{Answer, Trouble},
    work::{Ask, Backend, Computer, Deed, Told},
};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

/// A bus nobody else is on.
pub struct Daemon {
    process: Child,
    /// A folder of its own, gone with the bus.
    folder: PathBuf,
    pub address: String,
}

impl Daemon {
    pub fn start(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("hale-center-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let config = folder.join("bus.conf");
        let rules = format!(
            "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
             \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\"><busconfig><listen>unix:path={}/bus</listen>\
             <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/>\
             <allow own=\"*\"/></policy></busconfig>",
            folder.display()
        );
        fs::write(&config, rules).unwrap();
        let mut process = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon is needed for this test");
        let mut address = String::new();
        BufReader::new(process.stdout.as_mut().unwrap()).read_line(&mut address).unwrap();
        Self { process, folder, address: address.trim().to_owned() }
    }

    /// A folder below the one of the bus.
    pub fn sub_folder(&self, name: &str) -> PathBuf {
        let path = self.folder.join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = (self.process.kill(), self.process.wait(), fs::remove_dir_all(&self.folder));
    }
}

/// The program's side of the line, without a window.
pub struct Side {
    computer: Computer,
    told: mpsc::Receiver<Told>,
    /// What was said by the way, and nobody has looked at.
    heard: Vec<Heard>,
}

impl Side {
    pub fn at(address: &str) -> Self {
        let (tell, told) = mpsc::channel();
        let tell = Mutex::new(tell);
        let mut computer = Computer::at(address, address);
        computer.begin(Arc::new(move |t| {
            let _ = tell.lock().unwrap().send(t);
        }));
        Self { computer, told, heard: Vec::new() }
    }

    #[track_caller]
    fn next(&self) -> Told {
        self.told.recv_timeout(Duration::from_secs(15)).expect("nobody says anything")
    }

    /// The answer to a question.
    #[track_caller]
    pub fn ask(&mut self, ask: Ask) -> Told {
        self.begin(ask);
        self.answer()
    }

    /// Asks and does not wait for the answer.
    pub fn begin(&mut self, ask: Ask) {
        self.computer.ask(ask);
    }

    /// The next answer.
    #[track_caller]
    pub fn answer(&mut self) -> Told {
        loop {
            match self.next() {
                Told::Heard(heard) => self.heard.push(heard),
                answer => return answer,
            }
        }
    }

    #[track_caller]
    pub fn act(&mut self, deed: Deed) -> Result<Answer, Trouble> {
        let Told::Did(7, answer) = self.ask(Ask::Do(7, deed)) else { panic!("another answer") };
        answer
    }

    /// Waits until this has been said; it may have come before the last answer.
    #[track_caller]
    pub fn hears(&mut self, wanted: Heard) {
        loop {
            if let Some(i) = self.heard.iter().position(|h| *h == wanted) {
                self.heard.drain(..=i);
                return;
            }
            if let Told::Heard(heard) = self.next() {
                self.heard.push(heard);
            }
        }
    }
}
