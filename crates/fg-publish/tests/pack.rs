//! Publishes the small company of the pipeline fixtures in two steps.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use common::{company, empty_folder};
use fg_data::batch::{Batch, FileKind};
use fg_data::hash::sha256;
use fg_data::rows::{read_facts, read_lines, read_prices};
use fg_publish::columns::copy_rows;
use fg_publish::pack::{PackError, Published};
use fg_updates::catalog::Catalog;
use serde_json::Value;

const COMPANY: &str = "source";
const OLDER: &str = "0000320193-17-000070";
const NEWER: &str = "0000320193-19-000119";

/// Makes a copy of the company as it was before its last filing.
fn before_the_last_filing(folder: &Path) -> PathBuf {
    let (source, before) = (folder.join(COMPANY), folder.join("before"));
    let target = before.join(COMPANY);
    fs::create_dir_all(&target).expect("a folder");
    let facts = read_facts(&source.join("facts.parquet")).expect("facts");
    let keep: Vec<bool> = facts
        .iter()
        .map(|fact| fact.place.accession == OLDER)
        .collect();
    let rows = copy_rows(&source.join("facts.parquet"), &keep).expect("fewer rows");
    fs::write(target.join("facts.parquet"), rows).expect("the facts");
    fs::copy(source.join("lines.parquet"), target.join("lines.parquet")).expect("the lines");
    fs::copy(source.join("prices.parquet"), target.join("prices.parquet")).expect("the prices");
    let mut filings = filings(&source);
    filings.retain(|filing| filing["accession"] == OLDER);
    write_filings(&target, filings);
    before
}

fn filings(source: &Path) -> Vec<Value> {
    let text = fs::read(source.join("filings.json")).expect("the list");
    serde_json::from_slice(&text).expect("a list")
}

fn write_filings(source: &Path, filings: Vec<Value>) {
    fs::write(
        source.join("filings.json"),
        Value::from(filings).to_string(),
    )
    .expect("the list");
}

/// Reads all files below a folder.
fn content(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            files.extend(content(&path));
        } else {
            files.insert(path.clone(), fs::read(&path).expect("a file"));
        }
    }
    files
}

fn accessions(batch: &Batch) -> Vec<&str> {
    batch
        .filings
        .iter()
        .map(|filing| filing.accession.as_str())
        .collect()
}

#[test]
fn a_copy_keeps_every_value() {
    let folder = empty_folder("copy");
    let source = company(&folder, |page| page);
    let facts = read_facts(&source.join("facts.parquet")).expect("facts");
    for wanted in [OLDER, NEWER, "none"] {
        let keep: Vec<bool> = facts
            .iter()
            .map(|fact| fact.filing.accession == wanted)
            .collect();
        let path = folder.join("copy.parquet");
        let rows = copy_rows(&source.join("facts.parquet"), &keep).expect("a copy");
        fs::write(&path, rows).expect("a file");
        let expected: Vec<_> = facts
            .iter()
            .filter(|fact| fact.filing.accession == wanted)
            .cloned()
            .collect();
        assert_eq!(read_facts(&path).expect("facts"), expected);
    }
    let count = facts.len();
    for wrong in [count - 1, count + 1] {
        assert!(copy_rows(&source.join("facts.parquet"), &vec![true; wrong]).is_err());
    }
}

#[test]
fn a_new_filing_makes_a_new_batch_and_leaves_the_old_files() {
    let folder = empty_folder("batches");
    company(&folder, |page| page);
    let before = before_the_last_filing(&folder);
    let published = Published::new(folder.join("published"));

    let first = published
        .add(&before, COMPANY, &[], 1)
        .expect("a batch")
        .expect("new filings");
    assert_eq!(accessions(&first), [OLDER]);
    let old_files = content(&folder.join("published"));
    assert_eq!(old_files.len(), FileKind::ALL.len());

    let known = [first];
    let same = published
        .add(&before, COMPANY, &known, 2)
        .expect("no error");
    assert_eq!(same, None);

    let second = published
        .add(&folder, COMPANY, &known, 2)
        .expect("a batch")
        .expect("a new filing");
    assert_eq!(accessions(&second), [NEWER]);
    let all_files = content(&folder.join("published"));
    assert_eq!(
        all_files.len(),
        old_files.len() + FileKind::of_filings(&second.filings).len(),
        "the same prices are not published again"
    );
    for (path, old) in &old_files {
        assert_eq!(all_files.get(path), Some(old), "{}", path.display());
    }
    for file in &second.files {
        let path = published.file(2, &file.name);
        let bytes = &all_files[&path];
        assert_eq!(file.size, bytes.len() as u64);
        assert_eq!(file.sha256, sha256(bytes));
        match file.kind {
            FileKind::Facts => assert!(
                read_facts(&path)
                    .expect("facts")
                    .iter()
                    .all(|fact| fact.filing.accession == NEWER)
            ),
            FileKind::Prices => panic!("the prices did not change"),
            FileKind::Lines => assert!(read_lines(&path).expect("lines").is_empty()),
            FileKind::Pages => {
                let mut archive = tar::Archive::new(bytes.as_slice());
                let names: Vec<String> = archive
                    .entries()
                    .expect("entries")
                    .map(|entry| {
                        let entry = entry.expect("an entry");
                        String::from_utf8(entry.path_bytes().into_owned()).expect("a name")
                    })
                    .collect();
                assert_eq!(names, second.page_names());
            }
        }
    }
}

/// Leaves out the last price of the company, as if it were a week earlier.
fn forget_the_last_price(source: &Path) {
    let path = source.join("prices.parquet");
    let mut keep = vec![true; read_prices(&path).expect("prices").len()];
    *keep.last_mut().expect("a price") = false;
    let rows = copy_rows(&path, &keep).expect("fewer rows");
    fs::write(path, rows).expect("the prices");
}

#[test]
fn new_prices_do_not_need_a_new_filing() {
    let folder = empty_folder("prices");
    company(&folder, |page| page);
    let before = before_the_last_filing(&folder);
    forget_the_last_price(&before.join(COMPANY));
    let published = Published::new(folder.join("published"));
    let mut catalog = Catalog::default();
    let add = |from: &Path, catalog: &mut Catalog| {
        let known = catalog.companies.get(COMPANY).cloned().unwrap_or_default();
        let number = catalog.next_number();
        let batch = published
            .add(from, COMPANY, &known, number)
            .expect("no error")?;
        catalog.add(COMPANY, batch.clone());
        Some(batch)
    };
    add(&before, &mut catalog).expect("a first batch");
    fs::copy(
        folder.join(COMPANY).join("prices.parquet"),
        before.join(COMPANY).join("prices.parquet"),
    )
    .expect("the newer prices");
    let batch = add(&before, &mut catalog).expect("new prices");
    assert!(batch.is_only_prices());
    assert_eq!(batch.files.len(), 1);
    let prices = published.file(2, &batch.files[0].name);
    assert_eq!(
        read_prices(&prices).expect("prices"),
        read_prices(&folder.join(COMPANY).join("prices.parquet")).expect("prices")
    );
    assert_eq!(add(&before, &mut catalog), None);
}

#[test]
fn the_same_input_gives_the_same_bytes() {
    let folder = empty_folder("same");
    company(&folder, |page| page);
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let [one, other] = ["one", "other"].map(|name| {
        let target = folder.join(name);
        let published = Published::new(&target);
        assert_eq!(published.catalog().expect("no error"), Catalog::default());
        let batch = published
            .add(&folder, COMPANY, &[], 1)
            .expect("a batch")
            .expect("new filings");
        let mut catalog = Catalog::default();
        catalog.add(COMPANY, batch);
        published.write_list(&catalog, &rules).expect("a list");
        assert_eq!(published.catalog().expect("valid"), catalog);
        content(&target).into_values().collect::<Vec<_>>()
    });
    assert!(one == other, "the files are not equal");
}

#[test]
fn a_published_filing_must_stay_as_it_is() {
    let folder = empty_folder("changed");
    let source = company(&folder, |page| page);
    let published = Published::new(folder.join("published"));
    let batch = published
        .add(&folder, COMPANY, &[], 1)
        .expect("a batch")
        .expect("new filings");
    let known = [batch];
    let outdated = |source: &Path| published.outdated(source, COMPANY, &known).expect("a list");
    assert_eq!(outdated(&folder), BTreeSet::new());
    let both = [OLDER, NEWER].map(str::to_owned);
    assert_eq!(
        outdated(&before_the_last_filing(&folder)),
        BTreeSet::from(both)
    );

    let mut list = filings(&source);
    list[0]["documents"][0]["sha256"] = Value::from("1");
    write_filings(&source, list);
    let error = published.add(&folder, COMPANY, &known, 2);
    assert!(matches!(error, Err(PackError::Changed(filing)) if filing == OLDER));
}

#[test]
fn a_published_file_is_never_replaced() {
    let folder = empty_folder("lost");
    company(&folder, |page| page);
    let before = before_the_last_filing(&folder);
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let published = Published::new(folder.join("published"));
    let mut catalog = Catalog::default();
    let first = published.add(&before, COMPANY, &[], 1).expect("a batch");
    // A run that stopped before the catalog starts again with the same result.
    assert_eq!(published.catalog().expect("no error"), catalog);
    let again = published.add(&before, COMPANY, &[], 1).expect("a batch");
    assert_eq!(first, again);
    // If its input changed in between, the maintainer decides.
    let error = published.add(&folder, COMPANY, &[], 1);
    assert!(matches!(error, Err(PackError::Exists(_))));

    catalog.add(COMPANY, first.expect("new filings"));
    let known = catalog.companies[COMPANY].clone();
    let second = published.add(&folder, COMPANY, &known, 2).expect("a batch");
    catalog.add(COMPANY, second.expect("a new filing"));
    published.write_list(&catalog, &rules).expect("a list");
    assert_eq!(published.catalog().expect("valid"), catalog);
    fs::remove_file(published.list().join("catalog.json")).expect("a file");
    let error = published.catalog();
    assert!(matches!(error, Err(PackError::Lost { known: 0, found: 2 })));
}
