//! A small company as the pipeline leaves it, from the fixtures of the pipeline.

use std::fs;
use std::path::{Path, PathBuf};

use fg_data::hash::sha256;
use fg_data::rows::read_facts;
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
pub fn company(folder: &Path, change: impl Fn(String) -> String) -> PathBuf {
    let rows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pipeline/tests/fixtures/rows");
    let source = folder.join("source");
    fs::create_dir_all(&source).expect("a folder");
    for name in ["facts.parquet", "lines.parquet", "prices.parquet"] {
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
                    "name": document, "type": "10-K", "url": "https://www.sec.gov/", "sha256": sha256(b"the original"), "size": 1
                }],
            })
        })
        .collect();
    fs::write(source.join("filings.json"), json!(filings).to_string()).expect("the list");
    source
}

/// Returns an empty place for the files of one test.
pub fn empty_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the last run can go");
    }
    folder
}
