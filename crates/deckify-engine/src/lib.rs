//! A PPTX engine that keeps what it does not change.
//!
//! [`Base::open`] parses a PPTX once. A deck is read from the base and a
//! [`State`] of shared facts, and nothing edits the base. [`prepare`] checks
//! a batch of [`Command`]s and returns the writes they need; a replica, such
//! as `deckify-engine-yrs`, commits them. [`export`] writes a PPTX in which
//! every part no edit reached is copied from the source.

mod cascade;
mod command;
mod compat;
mod deck;
mod error;
mod export;
mod fill;
mod geometry;
mod import;
mod package;
mod read;
mod render;
mod space;
pub mod state;
mod style;
mod table;
mod validate;
mod xml;

pub use command::{Command, Point, Prepared, TextColor, find, point, prepare};
pub use deck::*;
pub use error::{Corrupt, EditError, ExportError, OpenError, PrepareError, Refusal};
pub use export::export;
pub use import::Base;
pub use read::read;
pub use render::render;
pub use state::{State, Write};
pub use validate::{Issue, ValidationReport, validate_package};
