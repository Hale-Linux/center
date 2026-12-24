//! The six pages. Each has a function that looks at what is known and says how things are, and one
//! that draws it.

pub mod grants;
pub mod help;
pub mod helpers;
pub mod history;
pub mod look;
pub mod memo;
pub mod status;
pub mod updates;

use crate::app::{Center, Msg, Page};
use hale_ui::{Words, prelude::*};

/// The content of the open page.
pub fn draw(app: &Center, env: &Env) -> Node<Msg> {
    match app.page {
        Page::Status => status::draw(app, env),
        Page::Updates => updates::draw(app, env),
        Page::Look => look::draw(app, env),
        Page::Memo => memo::draw(app, env),
        Page::History => history::draw(app, env),
        Page::Help => help::draw(app, env),
    }
}

/// What stands at the right end of the horizon.
pub fn actions(app: &Center, env: &Env) -> Vec<Node<Msg>> {
    let _ = env;
    match app.page {
        Page::Status => status::actions(app),
        Page::Updates => updates::actions(app),
        Page::Look => look::actions(app),
        Page::Memo => memo::actions(app),
        Page::History => history::actions(app),
        Page::Help => help::actions(app),
    }
}

/// What the ring tells on this page when the system itself has nothing to say.
pub fn activity(app: &Center) -> Option<(RingState, Words, Words)> {
    match app.page {
        Page::Memo => memo::activity(app),
        Page::History => history::activity(app),
        Page::Help => help::activity(app),
        _ => None,
    }
}
