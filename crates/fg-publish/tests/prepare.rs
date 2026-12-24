//! Prepares the small company of the pipeline fixtures.

use std::fs;
use std::path::{Path, PathBuf};

use fg_data::company::CompanyFolder;
use fg_data::rows::read_facts;
use fg_publish::page::PageError;
use fg_publish::prepare::{PrepareError, prepare_company};
use serde_json::{Value, json};

/// Writes a page in which each known place of the document exists. A cell stands at its exact byte.
/// Dashes fit every number, because a page can also write one in words.
fn original(anchors: &[String]) -> String {
    let mut offsets: Vec<usize> = anchors
        .iter()
        .filter_map(|anchor| anchor.strip_prefix('o')?.parse().ok())
        .collect();
    offsets.sort_unstable();
    let mut page = String::from("<html><body><table><tr>");
    for offset in offsets {
        page.push_str(&" ".repeat(offset - page.len()));
        page.push_str("<td>-</td>");
    }
    page.push_str("</tr></table>");
    for anchor in anchors.iter().filter(|anchor| !anchor.starts_with('o')) {
        page.push_str(&format!(
            "<ix:nonFraction id=\"{anchor}\">-</ix:nonFraction>"
        ));
    }
    page + "</body></html>"
}

/// Lays out a company as the pipeline does, and returns its folder.
fn company(folder: &Path, change: impl Fn(String) -> String) -> PathBuf {
    let rows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pipeline/tests/fixtures/rows");
    let source = folder.join("source");
    fs::create_dir_all(&source).expect("a folder");
    for name in ["facts.parquet", "lines.parquet"] {
        fs::copy(rows.join(name), source.join(name)).expect("the fixture exists");
    }
    let facts = read_facts(&source.join("facts.parquet")).expect("facts");
    let mut documents: Vec<(String, String)> = facts
        .iter()
        .map(|fact| (fact.place.accession.clone(), fact.place.document.clone()))
        .collect();
    documents.sort();
    documents.dedup();
    let filings: Vec<Value> = documents
        .into_iter()
        .map(|(accession, document)| {
            let mut anchors: Vec<String> = facts
                .iter()
                .filter(|fact| fact.place.document == document)
                .filter_map(|fact| fact.place.anchor.clone())
                .collect();
            anchors.sort();
            anchors.dedup();
            let originals = folder.join(&accession);
            fs::create_dir_all(&originals).expect("a folder");
            fs::write(originals.join(&document), change(original(&anchors))).expect("a page");
            json!({
                "cik": 320193, "accession": accession, "form": "10-K", "filed": "2017-11-03",
                "period": "2017-09-30", "primary": document, "inline": true, "folder": originals,
                "documents": [{
                    "name": document, "type": "10-K", "url": "https://www.sec.gov/", "sha256": "0", "size": 1
                }],
            })
        })
        .collect();
    fs::write(source.join("filings.json"), json!(filings).to_string()).expect("the list");
    source
}

fn empty_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the last run can go");
    }
    folder
}

#[test]
fn every_place_can_be_opened() {
    let folder = empty_folder("complete");
    let source = company(&folder, |page| page);
    let target = CompanyFolder::new(folder.join("target"));
    prepare_company(&source, &target).expect("a complete company");
    for fact in read_facts(&target.facts()).expect("facts") {
        let page = target
            .read_page(&fact.place.accession, &fact.place.document)
            .expect("a page");
        let page = String::from_utf8(page).expect("text");
        if let Some(anchor) = fact.place.anchor {
            assert_eq!(
                page.matches(&format!("id=\"{anchor}\"")).count(),
                1,
                "{anchor}"
            );
        }
    }
    let list = fs::read_to_string(target.filings()).expect("the list");
    assert!(
        !list.contains("folder"),
        "a local path must not be published: {list}"
    );
}

#[test]
fn a_number_without_its_element_stops_the_work() {
    let folder = empty_folder("incomplete");
    let source = company(&folder, |page| page.replace("<ix:nonFraction", "<b"));
    let target = CompanyFolder::new(folder.join("target"));
    let error = prepare_company(&source, &target).expect_err("a missing element");
    assert!(
        matches!(
            &error,
            PrepareError::Page {
                source: PageError::Missing(_),
                ..
            }
        ),
        "{error}"
    );
    assert!(!target.facts().exists(), "the facts come last");
}

#[test]
fn another_number_at_a_place_stops_the_work() {
    let folder = empty_folder("other");
    let source = company(&folder, |page| page.replace("<td>-", "<td>7"));
    let error = prepare_company(&source, &CompanyFolder::new(folder.join("target")))
        .expect_err("another number");
    assert!(
        matches!(&error, PrepareError::OtherNumber { shown, .. } if shown == "7"),
        "{error}"
    );
}

#[test]
fn a_fact_of_an_unknown_document_stops_the_work() {
    let folder = empty_folder("unknown");
    let source = company(&folder, |page| page);
    fs::write(source.join("filings.json"), "[]").expect("the list");
    let error = prepare_company(&source, &CompanyFolder::new(folder.join("target")));
    assert!(matches!(error, Err(PrepareError::UnknownDocument(_))));
}
