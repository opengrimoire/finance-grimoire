//! Gets the signed list of data, downloads files and verifies them.

pub mod catalog;
pub mod device;
pub mod downloads;
pub mod layout;
pub mod list;
mod shelf;
pub mod source;
mod space;
mod test_mark;
mod transfer;
mod transport;
pub mod updates;
pub mod web;

pub use test_mark::TEST_MARK;
