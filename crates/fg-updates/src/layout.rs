//! Names of the folders and files that the maintainer publishes and the app reads.

/// Folder with the signatures.
pub const METADATA: &str = "metadata";
/// Folder with the signed files of the list.
pub const TARGETS: &str = "targets";
/// The list of all data files.
pub const CATALOG: &str = "catalog.json";
/// Rules that the app needs beside the numbers. They are signed together with the catalog.
pub const RULES: [&str; 3] = ["companies.toml", "measures.toml", "splits.toml"];

/// Returns the name of a root file. Every version of the root stays available forever.
#[must_use]
pub fn root_name(version: u64) -> String {
    format!("{version}.root.json")
}

/// Lists the names of all signed files.
pub fn signed_files() -> impl Iterator<Item = &'static str> {
    RULES.into_iter().chain([CATALOG])
}
