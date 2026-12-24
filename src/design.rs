//! Asks `hale-design`, the one program that changes the look of the desktop, and takes it back.

use crate::model::{Answer, Design, Hours, Status, Trouble, restyled};
use std::{
    io::{ErrorKind, Write},
    path::Path,
    process::{Command, Stdio},
};

/// Where it is.
pub const PROGRAM: &str = "/usr/bin/hale-design";

/// A change of the look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restyle {
    /// Takes one of the designs.
    Load(String),
    /// Night, day, or by the time.
    Hours(Hours),
    /// Goes back to how it was before this change.
    Undo(String),
    /// Goes back to what Hale came with.
    Reset,
}

/// Runs it and gives what it printed. It writes its answer also when it refuses.
fn run(program: &Path, args: &[&str], input: &str) -> Result<String, Trouble> {
    let started = Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
    let mut child = started.map_err(|e| match e.kind() {
        ErrorKind::NotFound => Trouble::Missing,
        _ => Trouble::Failed(e.to_string()),
    })?;
    if let Some(mut pipe) = child.stdin.take()
        && let Err(e) = pipe.write_all(input.as_bytes())
        && e.kind() != ErrorKind::BrokenPipe
    {
        eprintln!("hale-center: hale-design did not listen: {e}");
    }
    let out = child.wait_with_output().map_err(|e| Trouble::Failed(e.to_string()))?;
    if out.stdout.is_empty() {
        return Err(Trouble::Failed(format!("hale-design said nothing: {}", out.status)));
    }
    String::from_utf8(out.stdout).map_err(|e| Trouble::Failed(e.to_string()))
}

/// Everything about the look.
pub fn look(program: &Path) -> Result<Design, Trouble> {
    let ask = |what: &str| run(program, &[what], "");
    let shown = ask("show")?;
    Design::read(&shown, &ask("list").unwrap_or_default(), &ask("history").unwrap_or_default())
}

/// Changes the look. The answer names what takes it back.
pub fn restyle(program: &Path, change: &Restyle) -> Result<Answer, Trouble> {
    let json = match change {
        Restyle::Load(name) => run(program, &["load", name], ""),
        Restyle::Hours(h) => run(program, &["apply"], &format!(r#"{{"look":"{}"}}"#, h.code())),
        Restyle::Undo(id) => run(program, &["undo", id], ""),
        Restyle::Reset => run(program, &["reset"], ""),
    }?;
    let (text, id) = restyled(&json)?;
    Ok(Answer { status: Status::Ok, text, snapshot_id: id, ..Answer::default() })
}
