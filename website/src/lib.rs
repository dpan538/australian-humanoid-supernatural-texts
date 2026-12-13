//! AusFigures. Offline publication and a read-only, server-rendered interface.
pub mod data;
mod intake;
pub mod release;

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
pub const BASE_RECORDS: usize = 4265;
pub const BASE_POINTS: usize = 1593;
pub const STATES: [&str; 8] = ["WA", "NT", "SA", "QLD", "NSW", "VIC", "TAS", "ACT"];
pub mod catalog;

pub mod density;
pub mod dialogs;
pub mod html;
pub mod map;
pub mod server;
pub mod site;

pub mod publication;

pub mod dictionary;
pub mod figure_charts;
pub mod network;
pub mod sources;

pub mod dashboard;
mod dashboard_charts;
mod dashboard_sources;

pub mod similarity;
