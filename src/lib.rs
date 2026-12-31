//! `cgsr`, media reports: analytical report documents (`report.document`) joined in code.

#![forbid(unsafe_code)]

pub mod brief;
pub mod checks;
pub mod generator;
pub mod plan;
pub mod render;
pub mod style;
pub mod usual;

pub use cgs::{Refusal, Result};
