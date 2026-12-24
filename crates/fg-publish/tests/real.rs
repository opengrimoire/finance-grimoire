//! Checks the published files of all companies as the app uses them. The files are not in the repository,
//! so `pnpm run check:data` starts these tests.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs};

use fg_core::calendar::Calendar;
use fg_core::fact::Statement;
use fg_core::figure::Shown;
use fg_core::standard::{Periods, Standardized, Standardizer};
use fg_data::company::Company;
use fg_data::index::Index;
use fg_data::library::Library;
use fg_data::parts::Parts;
use fg_data::rules::Rules;
use fg_data::user::Language;
use fg_publish::pack::Published;

/// Names the folder with the published files.
const PUBLISHED: &str = "FG_PUBLISHED";
/// Longest time to open a company that is on the device.
const OPENING: Duration = Duration::from_millis(300);

/// A device with all companies. Its files are links to the published ones.
struct Device {
    folder: PathBuf,
    library: Library,
    rules: Arc<Rules>,
}

impl Device {
    fn new(name: &str) -> Self {
        let source = env::var_os(PUBLISHED).expect("FG_PUBLISHED names a folder");
        let source = Path::new(&source);
        // A link needs the same disk.
        let folder = source.with_file_name(format!("check-{name}-{}", std::process::id()));
        let library = Library::new(folder.join("companies"));
        let published = Published::new(source);
        for (id, batches) in published.catalog().expect("a catalog").companies {
            let company = library.folder(&id).expect("a name");
            fs::create_dir_all(&company).expect("a folder");
            for batch in &batches {
                for file in &batch.files {
                    let from = published.file(batch.number, &file.name);
                    fs::hard_link(from, company.join(&file.name)).expect("a link");
                }
            }
            Company::install(company, batches).expect("a company");
        }
        Self {
            folder,
            library,
            rules: Arc::new(Rules::built_in().expect("valid rules")),
        }
    }

    fn calculate(&self, id: &str) -> Standardized {
        let company = self
            .rules
            .companies
            .companies
            .iter()
            .find(|one| one.id == id);
        let calendar = Calendar {
            year_end_month: company.expect("a known company").fiscal_year_end_month,
        };
        let read = |company: &Company| (company.facts(), company.lines());
        let (facts, lines) = self.library.read(id, read).expect("a company");
        Standardizer::new(
            &self.rules.measures,
            &self.rules.splits,
            id,
            calendar,
            &facts.expect("facts"),
            &lines.expect("lines"),
        )
        .known_at(None)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // A folder that stays does not change the result of a test.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[tokio::test]
#[ignore = "needs the published files"]
async fn the_index_opens_every_company_quickly_and_with_the_same_numbers() {
    let device = Device::new("index");
    let path = device.folder.join("index.sqlite");
    let index = Index::open(&path, device.library.clone())
        .await
        .expect("an index");
    let companies = device.library.companies().expect("companies");
    assert_eq!(companies.len(), device.rules.companies.companies.len());

    for id in &companies {
        let start = Instant::now();
        let statement = index
            .statement(
                &device.rules,
                id,
                Statement::Income,
                Periods::Quarters,
                None,
            )
            .await;
        let first = start.elapsed();
        statement.expect("a statement");
        println!("{id}: first time {} ms", first.as_millis());
    }
    index.close().await;
    println!("size: {} bytes", fs::metadata(&path).expect("a file").len());

    // What a person waits for after the app starts: the database opens, and then the first statement.
    let measures = &device.rules.measures.measures;
    for id in &companies {
        let start = Instant::now();
        let index = Index::open(&path, device.library.clone())
            .await
            .expect("an index");
        index
            .statement(
                &device.rules,
                id,
                Statement::Income,
                Periods::Quarters,
                None,
            )
            .await
            .expect("a statement");
        let opening = start.elapsed();
        let expected = device.calculate(id);
        let last = expected.columns.last().expect("a period");
        let start = Instant::now();
        index
            .figure(&device.rules, id, last.year, last.span, "revenue", None)
            .await
            .expect("a figure");
        println!(
            "{id}: opens in {:.1} ms, one figure in {:.1} ms",
            opening.as_secs_f64() * 1e3,
            start.elapsed().as_secs_f64() * 1e3
        );
        assert!(opening < OPENING, "{id} opens in {opening:?}");

        let kinds = [Periods::Quarters, Periods::Years, Periods::LastTwelveMonths];
        for (statement, kind) in Statement::ALL
            .into_iter()
            .flat_map(|statement| kinds.map(|kind| (statement, kind)))
        {
            let shown = index
                .statement(&device.rules, id, statement, kind, None)
                .await
                .expect("a statement");
            let of_statement: Vec<usize> = (0..measures.len())
                .filter(|place| measures[*place].statement == statement)
                .collect();
            assert_eq!(shown.rows.len(), of_statement.len());
            for (row, place) in shown.rows.iter().zip(of_statement) {
                let cells = expected
                    .columns
                    .iter()
                    .filter(|column| kind.has(column.span))
                    .map(|column| Shown::from(&column.figures[place]));
                assert!(row.cells.iter().cloned().eq(cells), "{id} {}", row.measure);
            }
        }
        for column in &expected.columns {
            for (measure, figure) in measures.iter().zip(&column.figures).step_by(9) {
                let full = index
                    .figure(
                        &device.rules,
                        id,
                        column.year,
                        column.span,
                        &measure.id,
                        None,
                    )
                    .await
                    .expect("a figure");
                assert_eq!(full.as_ref(), Some(figure), "{id} {}", measure.id);
            }
        }
        index.close().await;
    }
}

/// Every place of a number must be in the part that the app opens for it.
#[test]
#[ignore = "needs the published files"]
fn every_page_is_cut_without_a_loss() {
    let device = Device::new("parts");
    let mut sizes = Vec::new();
    let mut slowest = (Duration::ZERO, String::new());
    let mut places = 0;
    for id in device.library.companies().expect("companies") {
        let read = |company: &Company| {
            let facts = company.facts().expect("facts");
            let mut anchors: HashMap<(String, String), BTreeSet<String>> = HashMap::new();
            for place in facts.into_iter().map(|fact| fact.place) {
                if let Some(anchor) = place.anchor {
                    let page = (place.accession, place.document);
                    anchors.entry(page).or_default().insert(anchor);
                }
            }
            for filing in company.filings() {
                for document in &filing.documents {
                    let name = format!("{id}/{}/{}", filing.accession, document.name);
                    let start = Instant::now();
                    let page = company
                        .read_page(&filing.accession, &document.name)
                        .expect("a page");
                    let parts = Parts::new(page.clone());
                    let time = start.elapsed();
                    if time > slowest.0 {
                        slowest = (time, name.clone());
                    }
                    let whole: String = (0..parts.count())
                        .map(|number| parts.content(number).expect("a part"))
                        .collect();
                    let (_, body) = page.split_once("<body>").expect("a body");
                    let (body, _) = body.rsplit_once("</body>").expect("an end");
                    assert!(whole == body, "{name} lost something");
                    let shown: Vec<String> = (0..parts.count())
                        .map(|number| parts.render(number, Language::En, "").expect("a part"))
                        .collect();
                    sizes.extend(shown.iter().map(|part| (part.len(), name.clone())));
                    let page = (filing.accession.clone(), document.name.clone());
                    for anchor in anchors.get(&page).into_iter().flatten() {
                        let part = parts.part_of(anchor).expect("a known place");
                        let mark = format!(" id=\"{anchor}\"");
                        assert!(shown[part].contains(&mark), "{name} {anchor}");
                        places += 1;
                    }
                }
            }
        };
        device.library.read(&id, read).expect("a company");
    }
    sizes.sort();
    let at = |share: usize| sizes[(sizes.len() - 1) * share / 100].0 / 1024;
    println!(
        "{} parts, {places} places. KB: middle {}, 90% {}, 99% {}. Slowest to cut: {slowest:?}",
        sizes.len(),
        at(50),
        at(90),
        at(99)
    );
    for (size, name) in sizes.iter().rev().take(12) {
        println!("{} KB in {name}", size / 1024);
    }
    assert!(places > 100_000, "{places}");
}

/// Main documents whose table of contents has no links: older ones of Disney and Exxon Mobil, and those that
/// only lead to another document.
const WITHOUT_SECTIONS: usize = 60;

#[test]
#[ignore = "needs the published files"]
fn a_filing_with_a_linked_table_of_contents_has_sections() {
    let device = Device::new("sections");
    let mut without = Vec::new();
    for id in device.library.companies().expect("companies") {
        let read = |company: &Company| {
            for filing in company.filings() {
                let name = &filing.documents.first().expect("a document").name;
                let page = company.read_page(&filing.accession, name).expect("a page");
                let parts = Parts::new(page);
                let sections = parts.sections();
                for section in &sections {
                    let place = &section.place;
                    assert!(parts.part_of(place).is_some(), "{name} has no {place}");
                }
                if sections.is_empty() {
                    without.push(format!("{id} {} {} {name}", filing.form, filing.filed));
                }
            }
        };
        device.library.read(&id, read).expect("a company");
    }
    assert!(without.len() <= WITHOUT_SECTIONS, "{without:#?}");
}
