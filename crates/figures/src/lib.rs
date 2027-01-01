//! A report's figures: a file of them is read, checked, rounded and shown.
//!
//! Every number of a report is held once, as an exact decimal with its unit and source, under a
//! name and a place. The text, the tables and the charts all ask for it by name, so two of them
//! cannot say different things.
//!
//! - [`Rules`]: what each figure is called, its unit and digits, what it is counted by, and which
//!   totals have to agree with their parts.
//! - [`Lists`]: what exists along each dimension, such as the shops and the owners, and with
//!   that the places a figure can stand at.
//! - [`read`]: the file, checked against the rules and the places that exist. All faults at once.
//! - [`read_open`]: the same for a draft, where a figure that is missing or a total that does not
//!   agree is open instead of refusing the file. [`read_earlier`] reads the file of a period
//!   before: what it never speaks of was not there, and what today knows nothing of is left out
//!   and listed.
//! - [`Figures::all`] and [`Figures::show`]: each figure with its [`Place`] and its finished text,
//!   which is what a page is filled from.
//! - [`take`]: a figures file made from the export of an office, which has a column for each figure.
//! - [`moved`]: the figures of a run held against those of the run before: which of them moved
//!   so far that a reason is owed.
//!
//! A line with an empty value and a source says that there is no number, and why: see
//! [`Figures::without_number`].
//!
//! An empty cell holds for every value of its dimension. Which value a page shows is decided by
//! whoever fills the page; here a file is only refused when two lines would hold at one place.

#![forbid(unsafe_code)]

mod lists;
mod moved;
mod place;
mod read;
mod rules;
mod show;
mod take;

use std::fmt;

pub use lists::{Entry, ListFault, Lists};
pub use moved::{At, Change, Moved, moved};
pub use place::Place;
pub use read::{
    Figure, Figures, LeftOut, NO_NUMBER, NoNumber, Open, Refused, Unknown, Unsettled, read,
    read_earlier, read_open,
};
pub use rules::{Rule, Rules};
pub use rust_decimal::Decimal;
pub use show::{Style, shown};
pub use take::{Columns, by_hand, take};

/// Something wrong with the rules, the places or the file. The text says what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The lines of the file it is about, the header being line 1. Empty when it is about no
    /// line: a figure that is missing, or the rules.
    pub lines: Vec<u64>,
    /// What is wrong and what to do.
    pub message: String,
}

impl Fault {
    fn new(message: impl Into<String>) -> Self {
        Self {
            lines: Vec::new(),
            message: message.into(),
        }
    }

    fn at(line: u64, message: impl Into<String>) -> Self {
        Self {
            lines: vec![line],
            message: message.into(),
        }
    }

    fn between(first: u64, second: u64, message: impl Into<String>) -> Self {
        Self {
            lines: vec![first, second],
            message: message.into(),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.lines.as_slice() {
            [] => f.write_str(&self.message),
            [line] => write!(f, "line {line}: {}", self.message),
            [first, rest @ ..] => {
                write!(f, "lines {first}")?;
                for line in rest {
                    write!(f, " and {line}")?;
                }
                write!(f, ": {}", self.message)
            }
        }
    }
}

impl std::error::Error for Fault {}
