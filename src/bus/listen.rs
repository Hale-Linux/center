//! The thread that keeps a connection and hears what the services say.

use super::{Heard, PATIENCE, Service, Which, session, system, why};
use crate::model::Trouble;
use futures_core::Stream;
use std::{collections::HashMap, future::poll_fn, pin::Pin, sync::mpsc::SyncSender};
use zbus::{Connection, Message, MessageStream, connection::Builder, message::Type, wire::OwnedVariant};

const DRIVER: &str = "org.freedesktop.DBus";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// What the bus shall pass on. Nothing else wakes this program.
fn rules(which: Which) -> Vec<String> {
    let owner = |s: Service| {
        format!("type='signal',sender='{DRIVER}',interface='{DRIVER}',member='NameOwnerChanged',arg0='{}'", s.name())
    };
    let from = |s: Service, interface: &str, member: &str, path: &str| {
        let name = s.name();
        format!("type='signal',sender='{name}',path='{path}',interface='{interface}',member='{member}'")
    };
    match which {
        Which::System => {
            let own = |member| from(Service::System, Service::System.name(), member, system::PEER.path);
            vec![
                owner(Service::System),
                owner(Service::Firewall),
                own("EventsChanged"),
                own("PendingChanged"),
                own("ModeChanged"),
                own("WidgetGrantsChanged"),
            ]
        }
        Which::Session => vec![
            owner(Service::Session),
            from(Service::Session, Service::Session.name(), "FlowChanged", session::PEER.path),
            from(Service::Session, PROPERTIES, "PropertiesChanged", session::PEER.path),
        ],
    }
}

/// Connects, hands the connection over, and listens until it breaks. Tells whether there was one.
pub(super) async fn listen(
    which: Which,
    address: Option<&str>,
    tell: SyncSender<Result<Connection, Trouble>>,
    hear: impl Fn(Heard),
) -> bool {
    let (connection, mut stream) = match open(which, address).await {
        Ok(both) => both,
        Err(e) => {
            eprintln!("hale-center: no connection to the {which:?} bus: {e}");
            let _ = tell.send(Err(why(&e)));
            return false;
        }
    };
    if tell.send(Ok(connection)).is_err() {
        return false;
    }
    while let Some(message) = poll_fn(|cx| Pin::new(&mut stream).poll_next(cx)).await {
        match message {
            Ok(m) => {
                if let Some(heard) = understand(&m) {
                    hear(heard);
                }
            }
            Err(e) => {
                eprintln!("hale-center: the {which:?} bus: {e}");
                break;
            }
        }
    }
    true
}

async fn open(which: Which, address: Option<&str>) -> zbus::Result<(Connection, MessageStream)> {
    let builder = match (address, which) {
        (Some(address), _) => Builder::address(address),
        (None, Which::System) => Builder::system(),
        (None, Which::Session) => Builder::session(),
    };
    let connection = builder.method_timeout(PATIENCE).build().await?;
    let stream = MessageStream::from(&connection);
    for rule in rules(which) {
        connection.call_method(Some(DRIVER), "/org/freedesktop/DBus", Some(DRIVER), "AddMatch", &rule.as_str()).await?;
    }
    Ok((connection, stream))
}

/// Reads a signal. On the bus of the computer anybody can send one, so it is only a hint to look
/// again and its content is not used.
fn understand(m: &Message) -> Option<Heard> {
    let header = m.header();
    if header.message_type() != Type::Signal {
        return None;
    }
    match (header.interface()?.as_str(), header.member()?.as_str()) {
        (DRIVER, "NameOwnerChanged") => {
            let body = m.body();
            let (name, _, new): (String, String, String) = body.deserialize().ok()?;
            let all = [Service::System, Service::Session, Service::Firewall];
            let service = all.into_iter().find(|s| s.name() == name)?;
            Some(Heard::Owner(service, !new.is_empty()))
        }
        (PROPERTIES, "PropertiesChanged") => {
            let body = m.body();
            let (interface, new, _): (String, HashMap<String, OwnedVariant>, Vec<String>) = body.deserialize().ok()?;
            (interface == Service::Session.name()).then(|| Heard::Assistant(session::changes(new)))
        }
        (_, "EventsChanged") => Some(Heard::Events),
        (_, "PendingChanged") => Some(Heard::Pending),
        (_, "ModeChanged") => Some(Heard::Mode),
        (_, "WidgetGrantsChanged") => Some(Heard::Grants),
        (_, "FlowChanged") => Some(Heard::Flow),
        _ => None,
    }
}
