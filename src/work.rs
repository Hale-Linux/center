//! What the window asks for and what it is told. The window never waits: every question goes to a
//! thread of its own, and the answer comes back as a message.

use crate::{
    bus::{Bus, Heard, Which, desktop, session::Session, system::System},
    design::{self, Restyle},
    facts::Facts,
    follow,
    model::{Answer, Assistant, Design, Event, Grant, IMAGE_TOOL, Images, Mode, Pending, Rules, Status, Trouble, read},
    report::{self, Place, Report, Said, Tools},
};
use hale_ui::{Lang, Words, t};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

/// Where a list of events comes from. An event is taken back where it was found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// haled.
    #[default]
    System,
    /// hale-session, with the work of the assistant.
    Session,
}

/// A question.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The version, the disk, the memory.
    Facts,
    /// Whether the firewall runs.
    Firewall,
    /// How much the assistant may do alone.
    Mode,
    /// The rules in force.
    Rules,
    /// What widgets were allowed.
    Grants,
    /// The versions on this computer.
    Images,
    /// The last things haled did: at most this many.
    Events(u32),
    /// The last things done, the assistant's own work included.
    Flow(u32),
    /// What waits for the person.
    Pending,
    /// Everything about the assistant.
    Assistant,
    /// How the desktop looks and what can be chosen.
    Design,
    /// Something to be done; the number comes back with the answer.
    Do(u64, Deed),
    /// Collects a report about this computer, in this language.
    Report(Lang),
    /// Writes the report into the person's documents.
    Save(Arc<Report>),
}

/// Something that is done when the person asks for it.
#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    /// Looks for a newer version.
    Look,
    /// Downloads the newer version.
    Upgrade,
    /// Lets the previous version start next.
    GoBack,
    /// Starts the firewall.
    Protect,
    /// Takes something back.
    Undo(Source, String),
    /// Asks once more for something that did not work.
    Retry(Source, String),
    /// Withdraws something that waits, or stops something that runs.
    Cancel(Source, String),
    /// Lets the assistant do more or less alone.
    Mode(Mode),
    /// Takes from the widget with this name what it was allowed.
    Revoke(String),
    /// Stops the assistant at once.
    Stop,
    /// Opens the approval screen.
    ShowApproval,
    /// Opens the assistant.
    OpenAssistant,
    /// Lets this assistant answer from now on.
    Choose(String),
    /// Opens the place where this assistant is made ready.
    Prepare(String),
    /// Restarts the computer, after the desktop asked.
    Restart,
    /// Changes the look of the desktop.
    Restyle(Restyle),
    /// Shows a file in the file manager.
    ShowFile(PathBuf),
}

/// An answer, or something nobody asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// Said by a service itself.
    Heard(Heard),
    /// The look of the desktop may have changed.
    NewLook,
    /// See [`Ask::Facts`].
    Facts(Facts),
    /// See [`Ask::Firewall`].
    Firewall(Result<bool, Trouble>),
    /// See [`Ask::Mode`].
    Mode(Result<Mode, Trouble>),
    /// See [`Ask::Rules`].
    Rules(Result<Rules, Trouble>),
    /// See [`Ask::Grants`].
    Grants(Result<Vec<Grant>, Trouble>),
    /// See [`Ask::Images`].
    Images(Result<Images, Trouble>),
    /// See [`Ask::Events`].
    Events(Result<Vec<Event>, Trouble>),
    /// See [`Ask::Flow`]; tells where the list came from.
    Flow(Source, Result<Vec<Event>, Trouble>),
    /// See [`Ask::Pending`].
    Pending(Result<Vec<Pending>, Trouble>),
    /// See [`Ask::Assistant`].
    Assistant(Result<Assistant, Trouble>),
    /// See [`Ask::Design`].
    Design(Result<Design, Trouble>),
    /// See [`Ask::Do`].
    Did(u64, Result<Answer, Trouble>),
    /// See [`Ask::Report`].
    Report(Arc<Report>),
    /// See [`Ask::Save`].
    Saved(Result<PathBuf, Words>),
}

/// Hands an answer to the window; called on any thread.
pub type Tell = Arc<dyn Fn(Told) + Send + Sync>;

/// Everything outside this program.
pub trait Backend {
    /// Called once, before anything else.
    fn begin(&mut self, tell: Tell);
    /// Takes a question and returns at once.
    fn ask(&mut self, ask: Ask);
    /// The time, in milliseconds since 1970.
    fn now(&self) -> i64;
}

/// The computer this program runs on.
#[derive(Default)]
pub struct Computer {
    addresses: Option<[String; 2]>,
    designer: Option<PathBuf>,
    settings: Option<PathBuf>,
    line: Option<Line>,
}

impl Computer {
    /// Looks for the services on the buses at these addresses.
    pub fn at(system: &str, session: &str) -> Self {
        Self { addresses: Some([system.to_owned(), session.to_owned()]), ..Self::default() }
    }

    /// Changes the look with this program instead of the usual one.
    pub fn with_designer(self, program: impl Into<PathBuf>) -> Self {
        Self { designer: Some(program.into()), ..self }
    }

    /// Looks for the settings of the person in this folder instead of the usual one.
    pub fn with_settings(self, folder: impl Into<PathBuf>) -> Self {
        Self { settings: Some(folder.into()), ..self }
    }
}

#[derive(Clone)]
struct Line {
    designer: PathBuf,
    tell: Tell,
    system_bus: Bus,
    session_bus: Bus,
    system: System,
    session: Session,
}

impl Backend for Computer {
    fn begin(&mut self, tell: Tell) {
        let ear = |tell: &Tell| {
            let tell = tell.clone();
            move |heard| tell(Told::Heard(heard))
        };
        if let Some(settings) = self.settings.clone().or_else(follow::settings) {
            let tell = tell.clone();
            follow::follow(&settings, move || tell(Told::NewLook));
        }
        let [system, session] = self.addresses.clone().map_or([None, None], |a| a.map(Some));
        let system_bus = Bus::new(Which::System, system, ear(&tell));
        let session_bus = Bus::new(Which::Session, session, ear(&tell));
        self.line = Some(Line {
            designer: self.designer.clone().unwrap_or_else(|| design::PROGRAM.into()),
            system: System::new(system_bus.clone()),
            session: Session::new(session_bus.clone()),
            tell,
            system_bus,
            session_bus,
        });
    }

    fn ask(&mut self, ask: Ask) {
        let Some(line) = self.line.clone() else { return };
        // What is asked for is small: a thread for a moment costs less than a set of them for good.
        let started = thread::Builder::new().name("ask".into()).spawn(move || (line.tell)(line.answer(ask)));
        if let Err(e) = started {
            eprintln!("hale-center: no thread for a question: {e}");
        }
    }

    fn now(&self) -> i64 {
        now()
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn save(report: &Report) -> Result<PathBuf, Words> {
    let home = std::env::home_dir().ok_or_else(|| t("Ev klasörü bulunamadı.", "Your home folder was not found."))?;
    report::save(report, &home).map_err(|e| {
        eprintln!("hale-center: the report was not written: {e}");
        report::why(&e)
    })
}

impl Line {
    fn answer(&self, ask: Ask) -> Told {
        match ask {
            Ask::Facts => Told::Facts(Facts::read(Path::new("/"))),
            Ask::Firewall => Told::Firewall(self.system.firewall()),
            Ask::Mode => Told::Mode(self.system.mode()),
            Ask::Rules => Told::Rules(self.system.rules()),
            Ask::Grants => Told::Grants(self.system.grants()),
            Ask::Images => Told::Images(self.images()),
            Ask::Events(most) => Told::Events(self.system.events(most)),
            Ask::Flow(most) => self.flow(most),
            Ask::Pending => Told::Pending(self.system.pending()),
            Ask::Assistant => Told::Assistant(self.session.assistant()),
            Ask::Design => Told::Design(design::look(&self.designer)),
            Ask::Do(job, deed) => Told::Did(job, self.act(&deed)),
            Ask::Report(lang) => Told::Report(Arc::new(self.report(lang))),
            Ask::Save(report) => Told::Saved(save(&report)),
        }
    }

    fn images(&self) -> Result<Images, Trouble> {
        let answer = self.system.execute(IMAGE_TOOL, "bootc_status")?;
        match answer.status {
            Status::Ok => read(&answer.output),
            Status::Running => Err(Trouble::Silent),
            _ if answer.text.is_empty() => Err(Trouble::Failed(answer.output)),
            _ => Err(Trouble::Said(answer.text)),
        }
    }

    fn report(&self, lang: Lang) -> Report {
        let said = Said { images: self.images().ok(), events: self.system.events(100).unwrap_or_default() };
        let place = Place { root: Path::new("/"), tools: Tools::default(), lang };
        report::collect(&place, &said, now())
    }

    /// The session knows more, but what the system did can be seen without it.
    fn flow(&self, most: u32) -> Told {
        match self.session.flow(most) {
            Ok(all) => Told::Flow(Source::Session, Ok(all)),
            Err(_) => Told::Flow(Source::System, self.system.events(most)),
        }
    }

    fn act(&self, deed: &Deed) -> Result<Answer, Trouble> {
        let done = |r: Result<(), Trouble>| r.map(|()| Answer::done());
        match deed {
            // An older system can only look and download in one go; it asks before it downloads.
            Deed::Look => match self.system.execute(IMAGE_TOOL, "bootc_check") {
                Err(Trouble::Unknown) => self.system.execute(IMAGE_TOOL, "bootc_upgrade"),
                other => other,
            },
            Deed::Upgrade => self.system.execute(IMAGE_TOOL, "bootc_upgrade"),
            Deed::GoBack => self.system.execute(IMAGE_TOOL, "bootc_rollback"),
            Deed::Protect => self.system.execute_with("sys_systemd_manage", "start", &[("unit", "firewalld.service")]),
            Deed::Undo(Source::System, id) => self.system.undo(id),
            Deed::Undo(Source::Session, id) => self.session.undo(id),
            Deed::Retry(Source::System, id) => self.system.retry(id),
            Deed::Retry(Source::Session, id) => done(self.session.retry(id)),
            Deed::Cancel(Source::System, id) => done(self.system.cancel(id)),
            Deed::Cancel(Source::Session, id) => done(self.session.cancel(id)),
            Deed::Mode(mode) => self.system.set_mode(*mode),
            Deed::Revoke(name) => {
                self.system.execute_with("sys_kde_control", "design_widget_revoke", &[("name", name)])
            }
            Deed::Stop => done(self.system.lockdown()),
            Deed::ShowApproval => done(self.system.show_approval()),
            Deed::OpenAssistant => done(self.session.open_assistant()),
            Deed::Choose(id) => done(self.session.choose(id)),
            Deed::Prepare(id) => done(self.session.prepare(id)),
            Deed::Restart => done(desktop::restart(&self.session_bus, &self.system_bus)),
            Deed::Restyle(change) => design::restyle(&self.designer, change),
            Deed::ShowFile(path) => done(desktop::show_file(&self.session_bus, &path.to_string_lossy())),
        }
    }
}
