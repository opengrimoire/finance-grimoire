//! Publishes the small fixtures of the interface with keys that nobody keeps, for a test of a whole app.
//!
//! Usage: `fixture_site <target> <company folder>...`. The name of a folder is the ID of its company. The target
//! gets `page` with the signed list, `published` with the data files, and `root.json` for the build of the app.

use std::error::Error;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use fg_data::batch::{Batch, FileKind};
use fg_data::hash::sha256_of;
use fg_data::pages::check_pages;
use fg_publish::pack::Published;
use fg_publish::signing::expiry;
use fg_publish::signing::keys::SecretKey;
use fg_publish::signing::root::sign_root;
use fg_publish::signing::site::Site;
use fg_updates::catalog::Catalog;
use jiff::Timestamp;
use serde::Deserialize;

const RULES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
/// Longer than a test, and longer than a maintainer keeps the packages of one.
const DAYS: u32 = 90;
const PAGE: &[u8] =
    b"<!doctype html><title>Test</title><p>This document is not in the test data.</p>";

/// The part of `installed.json` that a catalog has too.
#[derive(Deserialize)]
struct Installed {
    batches: Vec<Batch>,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let target = arguments.next().ok_or("name a target folder")?;
    if target.exists() {
        return Err(format!("{} exists already", target.display()).into());
    }
    let published = Published::new(target.join("published"));
    let mut catalog = Catalog::default();
    for company in arguments {
        let id = company.file_name().and_then(|name| name.to_str());
        let id = id.ok_or("a company folder has the ID of its company as its name")?;
        let batches = copy(&company, &published)?;
        let newest = batches.iter().map(|batch| batch.number).max();
        catalog.last_batch = catalog.last_batch.max(newest.unwrap_or_default());
        catalog.companies.insert(id.to_owned(), batches);
    }
    let rules = Path::new(RULES);
    published.write_list(&catalog, rules)?;

    // The keys exist only in this process.
    let (main, publishing) = (SecretKey::make()?, SecretKey::make()?);
    let site = Site::new(target.join("page"));
    let expires = expiry(Timestamp::now(), DAYS)?;
    let root = sign_root(
        &site.metadata(),
        &main,
        &publishing.public()?,
        &expires,
        true,
    )
    .await?;
    fs::copy(root, target.join("root.json"))?;
    let review = site.review(&published, rules)?;
    site.sign(&published, &review, &publishing, &expires, false)
        .await?;
    println!("{}", target.display());
    Ok(())
}

/// Copies the files of one company to the folders of their batches.
fn copy(company: &Path, published: &Published) -> Result<Vec<Batch>, Box<dyn Error>> {
    let installed = fs::read(company.join("installed.json"))?;
    let Installed { mut batches } = serde_json::from_slice(&installed)?;
    for batch in &mut batches {
        let names = batch.page_names();
        for file in &mut batch.files {
            let copy = published.file(batch.number, &file.name);
            fs::create_dir_all(copy.parent().ok_or("a file has a folder")?)?;
            fs::copy(company.join(&file.name), &copy)?;
            if file.kind == FileKind::Pages && check_pages(File::open(&copy)?, &names).is_err() {
                write_pages(&copy, &names)?;
                file.size = fs::metadata(&copy)?.len();
                file.sha256 = sha256_of(File::open(&copy)?)?;
            }
        }
    }
    Ok(batches)
}

/// Writes a short text as each page. A long history in the fixtures has no pages, and the app refuses that.
fn write_pages(path: &Path, names: &[String]) -> Result<(), Box<dyn Error>> {
    let page = zstd::encode_all(PAGE, zstd::DEFAULT_COMPRESSION_LEVEL)?;
    let mut archive = tar::Builder::new(File::create(path)?);
    for name in names {
        let mut header = tar::Header::new_ustar();
        header.set_size(page.len().try_into()?);
        archive.append_data(&mut header, name, page.as_slice())?;
    }
    archive.finish()?;
    Ok(())
}
