//! Runs the small programs that know more about the computer than its files tell.

use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

/// Where the programs are.
#[derive(Clone, Debug, Default)]
pub struct Tools {
    /// Only programs in this folder, for tests; without it, those of the system.
    pub folder: Option<PathBuf>,
}

impl Tools {
    /// What a program prints, at most `most` bytes of it. Nothing if it is not there, fails to say
    /// anything, or takes longer than `patience`.
    pub(super) fn run(&self, program: &str, args: &[&str], most: u64, patience: Duration) -> Option<String> {
        let path = self.folder.as_ref().map_or_else(|| PathBuf::from(program), |f| f.join(program));
        let mut child = Command::new(path)
            .args(args)
            .env("LC_ALL", "C.UTF-8")
            .env_remove("LANGUAGE")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let out = child.stdout.take()?;
        let (tell, told) = mpsc::channel();
        thread::spawn(move || {
            let mut all = Vec::new();
            let _ = out.take(most).read_to_end(&mut all);
            let _ = tell.send(all);
        });
        let all = told.recv_timeout(patience);
        // It may still be writing what nobody reads, or hang.
        let _ = child.kill();
        let _ = child.wait();
        let text = String::from_utf8(all.ok()?).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
        (!text.trim().is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_program_that_hangs_or_never_stops_does_no_harm() {
        let tools = Tools::default();
        let begin = Instant::now();
        assert_eq!(tools.run("sleep", &["20"], 100, Duration::from_millis(200)), None);
        assert_eq!(tools.run("yes", &[], 6, Duration::from_secs(5)).as_deref(), Some("y\ny\ny\n"));
        assert_eq!(tools.run("no-such-program", &[], 6, Duration::from_secs(5)), None);
        assert_eq!(tools.run("true", &[], 6, Duration::from_secs(5)), None);
        assert!(begin.elapsed() < Duration::from_secs(5));
    }
}
