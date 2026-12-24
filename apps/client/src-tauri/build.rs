//! Generates the Tauri context, and puts the root of the signed data into the app.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "../../../crates/fg-updates/src/test_mark.rs"]
mod test_mark;

/// Names the file with the public root that this build trusts. A relative path starts at the repository.
const ROOT_VARIABLE: &str = "FG_TRUSTED_ROOT";
/// The app includes this file. It is empty in a development build without a root.
const OUTPUT: &str = "root.json";

fn main() -> Result<(), Box<dyn Error>> {
    let root = trusted_root()?;
    fs::write(PathBuf::from(env::var("OUT_DIR")?).join(OUTPUT), root)?;
    tauri_build::build();
    Ok(())
}

/// Reads the root. Only a development build works without one or with one that was made for tests.
fn trusted_root() -> Result<Vec<u8>, Box<dyn Error>> {
    println!("cargo::rerun-if-env-changed={ROOT_VARIABLE}");
    let is_development = env::var("PROFILE")? == "debug";
    let Some(name) = env::var_os(ROOT_VARIABLE).filter(|name| !name.is_empty()) else {
        return if is_development {
            Ok(Vec::new())
        } else {
            Err(format!("a release build needs a trusted root in {ROOT_VARIABLE}").into())
        };
    };
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let path = repository.join(name);
    println!("cargo::rerun-if-changed={}", path.display());
    let text = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let root: serde_json::Value =
        serde_json::from_slice(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let signed = root
        .get("signed")
        .ok_or_else(|| format!("{} is not a signed root", path.display()))?;
    if !is_development && signed.get(test_mark::TEST_MARK).is_some() {
        return Err("a release build refuses a root that was made for tests".into());
    }
    Ok(text)
}
