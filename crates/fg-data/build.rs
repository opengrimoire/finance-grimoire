//! Compiles the crate again when a migration changes. The macro that reads them cannot ask for it.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
