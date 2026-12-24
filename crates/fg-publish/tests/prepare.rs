//! Prepares the small company of the pipeline fixtures.

mod common;

use std::fs;

use fg_data::company::CompanyFolder;
use fg_data::rows::read_facts;
use fg_publish::page::PageError;
use fg_publish::prepare::{PrepareError, prepare_company};

use common::{company, empty_folder};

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
