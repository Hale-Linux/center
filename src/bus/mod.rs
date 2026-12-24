//! The two buses. One thread for each of them listens and keeps the connection; whoever asks for
//! something waits in a thread of its own, so nothing here ever holds up the window.

pub mod desktop;
mod listen;
pub mod session;
pub mod system;

use crate::model::{Change, Trouble};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    io::ErrorKind,
    sync::{Arc, Mutex, PoisonError, mpsc},
    thread,
    time::Duration,
};
use zbus::{Connection, DBusError, wire::Type};

/// How long a call may take. haled answers within three seconds, but it may have to start first.
const PATIENCE: Duration = Duration::from_secs(25);

/// Which of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// The one of the computer.
    System,
    /// The one of the person's session.
    Session,
}

/// A program others can call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    /// haled, which changes the system.
    System,
    /// hale-session, which speaks for the assistant.
    Session,
    /// The firewall.
    Firewall,
}

impl Service {
    /// The name on the bus.
    pub const fn name(self) -> &'static str {
        match self {
            Service::System => "org.halelinux.System1",
            Service::Session => "org.halelinux.Session1",
            Service::Firewall => "org.fedoraproject.FirewallD1",
        }
    }
}

/// Something that was said without a question.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The list of what haled did has changed.
    Events,
    /// Something waits for the person, or no longer does.
    Pending,
    /// The assistant has another mode.
    Mode,
    /// The person allowed something to a widget, or no longer does.
    Grants,
    /// The flow of the session has changed.
    Flow,
    /// The assistant has changed.
    Assistant(Vec<Change>),
    /// A service is there now, or no longer.
    Owner(Service, bool),
    /// The bus broke off. Whatever was said since is missed.
    Lost,
}

/// An object of a service, with the interface it is used through.
pub(crate) struct Peer {
    pub name: &'static str,
    pub path: &'static str,
    pub interface: &'static str,
}

type Ear = Box<dyn Fn(Heard) + Send + Sync>;

struct Inner {
    which: Which,
    address: Option<String>,
    held: Mutex<Option<Connection>>,
    ear: Ear,
}

/// A connection to one of the buses, made when it is needed for the first time.
#[derive(Clone)]
pub struct Bus(Arc<Inner>);

impl Bus {
    /// Nothing happens before the first call. `ear` hears what the services say by themselves; it is
    /// called on another thread. Without an address it is the bus everybody uses.
    pub fn new(which: Which, address: Option<String>, ear: impl Fn(Heard) + Send + Sync + 'static) -> Self {
        Self(Arc::new(Inner { which, address, held: Mutex::new(None), ear: Box::new(ear) }))
    }

    /// The connection; the first one to ask makes it.
    fn connection(&self) -> Result<Connection, Trouble> {
        let mut held = self.0.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(c) = &*held {
            return Ok(c.clone());
        }
        let (tell, told) = mpsc::sync_channel(1);
        let bus = self.clone();
        let started = thread::Builder::new().name("bus".into()).spawn(move || {
            let (which, address) = (bus.0.which, bus.0.address.as_deref());
            let was_there = zbus::block_on(listen::listen(which, address, tell, |heard| (bus.0.ear)(heard)));
            // Without a connection of its own there is nothing to forget: another one may be held by now.
            if was_there {
                *bus.0.held.lock().unwrap_or_else(PoisonError::into_inner) = None;
                (bus.0.ear)(Heard::Lost);
            }
        });
        started.map_err(|e| Trouble::Failed(e.to_string()))?;
        let c = told.recv_timeout(PATIENCE).map_err(|_| Trouble::Silent)??;
        *held = Some(c.clone());
        Ok(c)
    }

    /// Calls a method and waits for its answer.
    pub(crate) fn call<B, R>(&self, peer: &Peer, method: &str, body: &B) -> Result<R, Trouble>
    where
        B: Serialize + Type,
        R: DeserializeOwned + Type,
    {
        let c = self.connection()?;
        let answer = zbus::block_on(c.call_method(Some(peer.name), peer.path, Some(peer.interface), method, body));
        let answer = answer.map_err(|e| {
            let trouble = why(&e);
            eprintln!("hale-center: {}.{method}: {e}", peer.interface);
            trouble
        })?;
        answer.body().deserialize_ignore_signature().map_err(|e| Trouble::Failed(e.to_string()))
    }

    /// Whether a service is running at this moment. Does not start it.
    pub(crate) fn is_there(&self, service: Service) -> Result<bool, Trouble> {
        const DRIVER: Peer =
            Peer { name: "org.freedesktop.DBus", path: "/org/freedesktop/DBus", interface: "org.freedesktop.DBus" };
        self.call(&DRIVER, "NameHasOwner", &service.name())
    }
}

/// What an error means for the person.
fn why(e: &zbus::Error) -> Trouble {
    let (name, text) = match e {
        zbus::Error::MethodError(name, text, _) => (name.to_string(), text.clone().unwrap_or_default()),
        zbus::Error::FDO(e) => (e.name().to_string(), e.description().unwrap_or_default().to_owned()),
        zbus::Error::InputOutput(e) if e.kind() == ErrorKind::TimedOut => return Trouble::Silent,
        zbus::Error::InputOutput(_)
        | zbus::Error::Connection(..)
        | zbus::Error::Address(_)
        | zbus::Error::Handshake(_) => return Trouble::Missing,
        other => return Trouble::Failed(other.to_string()),
    };
    let last = name.rsplit('.').next().unwrap_or_default();
    match last {
        "ServiceUnknown" | "NameHasNoOwner" | "Disconnected" | "NoServer" => Trouble::Missing,
        "NoReply" | "Timeout" | "TimedOut" => Trouble::Silent,
        "UnknownMethod" | "UnknownObject" | "UnknownInterface" | "UnknownProperty" | "Invalid" => Trouble::Unknown,
        "AccessDenied" | "NotAllowed" => Trouble::Away,
        "Unknown" => Trouble::Gone,
        _ if name.starts_with("org.freedesktop.systemd1.") || name.contains(".Spawn.") => Trouble::Missing,
        _ => Trouble::Failed(text),
    }
}
