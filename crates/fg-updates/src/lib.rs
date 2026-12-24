//! Gets the signed list of data, downloads files and verifies them.

pub mod catalog;
pub mod device;
pub mod layout;
pub mod list;
pub mod source;
mod test_mark;
mod transport;
pub mod updates;
pub mod web;

pub use test_mark::TEST_MARK;
