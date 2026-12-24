//! Hale Merkezi: the state of the computer, the versions of the system, what the assistant may do,
//! what was done, and a report for a problem.
//!
//! * [`app`] is the window: what is known, what is going on, and what every key press means.
//! * [`pages`] turn that into words.
//! * [`work`] asks everything outside this program, always on another thread, over the [`bus`].
//! * [`model`] has the shapes the services speak in, [`facts`] and [`looks`] what the computer tells by
//!   itself.
//! * [`report`] makes a text about the computer that tells nothing about the person.

#![warn(missing_docs)]

pub mod app;
pub mod bus;
pub mod facts;
pub mod looks;
pub mod model;
pub mod pages;
pub mod report;
pub mod time;
pub mod work;
