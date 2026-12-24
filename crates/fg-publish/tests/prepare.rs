//! Publishes the small company of the pipeline fixtures and opens it as the app does.

mod common;

use std::fs;
use std::path::Path;

use fg_data::batch::Batch;
use fg_data::company::Company;
use fg_publish::pack::{PackError, Published};
use fg_publish::page::PageError;
use fg_publish::prepare::PrepareError;

use common::{company, empty_folder};

const COMPANY: &str = "source";

fn publish(folder: &Path) -> Result<Batch, PrepareError> {
    match Published::new(folder.join("published")).add(folder, COMPANY, &[], 1) {
        Ok(batch) => Ok(batch.expect("new filings")),
        Err(PackError::Prepare(error)) => Err(error),
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn every_place_can_be_opened() {
    let folder = empty_folder("complete");
    company(&folder, |page| page);
    let batch = publish(&folder).expect("a complete company");
    let files = folder.join("published").join(batch.folder());
    let company = Company::install(files, vec![batch]).expect("an installed company");
    let facts = company.facts().expect("facts");
    assert!(!facts.is_empty() && !company.lines().expect("lines").is_empty());
    for fact in facts {
        let page = company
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
    let list = serde_json::to_string(company.batches()).expect("the list");
    assert!(
        !list.contains("folder"),
        "a local path must not be published: {list}"
    );
}

#[test]
fn a_number_without_its_element_stops_the_work() {
    let folder = empty_folder("incomplete");
    company(&folder, |page| page.replace("<ix:nonFraction", "<b"));
    let error = publish(&folder).expect_err("a missing element");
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
    assert!(!folder.join("published").exists(), "nothing is published");
}

#[test]
fn another_number_at_a_place_stops_the_work() {
    let folder = empty_folder("other");
    company(&folder, |page| page.replace("<td>-", "<td>7"));
    let error = publish(&folder).expect_err("another number");
    assert!(
        matches!(&error, PrepareError::OtherNumber { shown, .. } if shown == "7"),
        "{error}"
    );
}

#[test]
fn a_fact_of_an_unknown_document_stops_the_work() {
    let folder = empty_folder("unknown");
    let source = company(&folder, |page| page);
    let list = source.join("filings.json");
    let text = fs::read_to_string(&list).expect("the list");
    let document = "a10-k20179302017.htm";
    assert!(text.contains(document));
    let originals = folder.join("0000320193-17-000070");
    fs::copy(originals.join(document), originals.join("other.htm")).expect("a copy");
    fs::write(&list, text.replace(document, "other.htm")).expect("the list");
    let error = publish(&folder);
    assert!(matches!(error, Err(PrepareError::UnknownDocument(_))));
}
