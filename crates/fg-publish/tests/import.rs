//! The files of Scriptorium come into the folder of all companies only when every row fits.
//!
//! The example in `fixtures/scriptorium` is a copy of the one that Scriptorium writes in its own tests, so these
//! tests fail when the two projects no longer agree on the form of the files.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{company, empty_folder};
use fg_core::fact::Source;
use fg_data::rows::{read_facts, read_lines};
use fg_publish::import::{ImportError, Imported, import};

const COMPANY: &str = "alfa";
const KEY: &str = "ALFA";
const FILES: [&str; 3] = ["facts.parquet", "lines.parquet", "filings.json"];

/// The rules of a company that Scriptorium has and of one that it does not have.
const RULES: &str = r#"version = 2
first_fiscal_year = 2016

[[company]]
id = "alfa"
name = "Alfa"
country = "MX"
cnbv = "ALFA"
exchange = "BMV"
fiscal_year_end_month = 12
industry = { en = "Food", es = "Alimentos" }
shares = [{ class = "common", ticker = "ALFA" }]

[[company]]
id = "other"
name = "Other"
country = "US"
ciks = [{ cik = 1 }]
exchange = "NYSE"
fiscal_year_end_month = 12
industry = { sic = 1, en = "Food", es = "Alimentos" }
shares = [{ class = "common", ticker = "OTH" }]
"#;

/// The folders of one test: the rules, the extracted data of Scriptorium and all companies.
struct Scene {
    rules: PathBuf,
    extracted: PathBuf,
    companies: PathBuf,
}

impl Scene {
    fn new(name: &str) -> Self {
        let folder = empty_folder(name);
        let scene = Self {
            rules: folder.join("rules"),
            extracted: folder.join("extracted"),
            companies: folder.join("companies"),
        };
        fs::create_dir_all(&scene.rules).expect("a folder");
        fs::write(scene.rules.join("companies.toml"), RULES).expect("the rules");
        let example = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/scriptorium/cnbv")
            .join(KEY);
        fs::create_dir_all(scene.from()).expect("a folder");
        for name in FILES {
            fs::copy(example.join(name), scene.from().join(name)).expect("the example exists");
        }
        scene
    }

    /// The folder that Scriptorium gives to the company.
    fn from(&self) -> PathBuf {
        self.extracted.join("cnbv").join(KEY)
    }

    /// The folder of the company in this app.
    fn to(&self) -> PathBuf {
        self.companies.join(COMPANY)
    }

    fn import(&self, wanted: &[&str]) -> Result<Vec<Imported>, ImportError> {
        import(&self.rules, &self.extracted, &self.companies, wanted)
    }
}

#[test]
fn the_files_come_in_as_they_are() {
    let scene = Scene::new("import-as-they-are");
    let done = scene.import(&[]).expect("the example fits");
    let facts = read_facts(&scene.to().join(FILES[0])).expect("facts");
    let lines = read_lines(&scene.to().join(FILES[1])).expect("lines");
    assert_eq!(
        done,
        [Imported {
            company: COMPANY.to_owned(),
            source: Source::Cnbv,
            filings: 1,
            facts: facts.len(),
            lines: lines.len(),
        }],
        "a company without a key is not asked for"
    );
    assert!(!facts.is_empty() && !lines.is_empty());
    for name in FILES {
        assert_eq!(
            fs::read(scene.to().join(name)).expect("the copy"),
            fs::read(scene.from().join(name)).expect("the original"),
            "{name}"
        );
    }
    let fact = &facts[0];
    assert_eq!(fact.filing.source, Source::Cnbv);
    assert_eq!(fact.filing.cik, None);
    assert_eq!(fact.standard, "ifrs");
}

#[test]
fn only_a_company_of_scriptorium_can_be_asked_for() {
    let scene = Scene::new("import-other-company");
    assert!(matches!(
        scene.import(&["other"]),
        Err(ImportError::NoKey(company)) if company == "other"
    ));
    assert!(matches!(
        scene.import(&["nobody"]),
        Err(ImportError::Company(company)) if company == "nobody"
    ));
    assert!(!scene.companies.exists());
}

#[test]
fn a_row_of_a_filing_that_is_not_in_the_list_is_refused() {
    let scene = Scene::new("import-unlisted");
    let list = scene.from().join(FILES[2]);
    let text = fs::read_to_string(&list).expect("the list");
    let other = text.replace("\"accession\": \"1\"", "\"accession\": \"2\"");
    assert_ne!(text, other);
    fs::write(&list, other).expect("the list");
    assert!(matches!(
        scene.import(&[COMPANY]),
        Err(ImportError::Unlisted { accession, .. }) if accession == "1"
    ));
    assert!(!scene.to().exists(), "nothing comes in");
}

#[test]
fn files_of_another_source_are_refused() {
    let scene = Scene::new("import-other-source");
    let pipeline = company(&scene.extracted.join("pipeline"), |page| page);
    for name in FILES {
        fs::copy(pipeline.join(name), scene.from().join(name)).expect("the files of the pipeline");
    }
    assert!(matches!(
        scene.import(&[COMPANY]),
        Err(ImportError::Filing { .. })
    ));
    assert!(!scene.to().exists(), "nothing comes in");
}
