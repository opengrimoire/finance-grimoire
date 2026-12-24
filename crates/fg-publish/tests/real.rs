//! Checks the published files of all companies as the app uses them. The files are not in the repository,
//! so `pnpm run check:data` starts these tests.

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
use fg_data::rules::Rules;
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
