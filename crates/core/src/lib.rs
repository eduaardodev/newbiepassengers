//! Adding standing passengers to OMSI 2 buses.
//!
//! Only [`save`] and [`history`] write to disk.

pub mod bus;
pub mod cabin;
pub mod cfg;
pub mod discover;
pub mod error;
pub mod history;
pub mod placement;
pub mod save;
pub mod text;
pub mod vehicle;

pub use error::{Error, Result};
