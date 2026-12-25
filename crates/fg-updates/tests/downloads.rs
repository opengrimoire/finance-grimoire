//! Downloads of whole companies from a server that can misbehave, onto a device that can too.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use common::server::Answer;
use common::{COMPANY, Expiry, Scene};
use fg_data::batch::{FileKind, file_name};
use fg_data::company::Company;
use fg_data::library::Library;
use fg_publish::signing::site::undo;
use fg_updates::downloads::{CompanyStatus, DownloadSettings, Downloads, Step};
use fg_updates::updates::{Problem, Updates};
use fg_updates::web::WebSettings;
use tokio::task::JoinHandle;

const PATIENCE: Duration = Duration::from_secs(20);

/// An app that is open. It closes at once when the test drops it, like after a crash.
struct App {
    downloads: Downloads,
    library: Library,
    folder: PathBuf,
    job: JoinHandle<()>,
    /// It is gone when nothing in the app runs any more. Then the lock of the device is free.
    updates: Weak<Updates>,
}

impl Drop for App {
    fn drop(&mut self) {
        self.job.abort();
    }
}

fn quick() -> DownloadSettings {
    DownloadSettings {
        pause: Duration::from_millis(10),
        report: Duration::ZERO,
        spare: 0,
        ..DownloadSettings::default()
    }
}

impl App {
    async fn open(scene: &Scene, settings: DownloadSettings) -> Self {
        let data = scene.folder.join("app");
        let source = scene.source(scene.first_root());
        let updates = Updates::open(data.clone(), Some(source), WebSettings::default())
            .await
            .expect("valid rules");
        let folder = data.join("companies");
        let library = Library::new(folder.clone());
        let updates = Arc::new(updates);
        let watched = Arc::downgrade(&updates);
        let downloads = Downloads::new(updates, library.clone(), settings);
        let worker = downloads.clone();
        Self {
            job: tokio::spawn(async move { worker.run().await }),
            folder: folder.join(COMPANY),
            downloads,
            library,
            updates: watched,
        }
    }

    /// Closes the app and waits until its last job with files has ended.
    async fn close(self) {
        let updates = self.updates.clone();
        drop(self);
        let closed = async {
            while updates.strong_count() > 0 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(PATIENCE, closed)
            .await
            .expect("the app closes in time");
    }

    /// Opens an app that has the newest list.
    async fn with_list(scene: &Scene) -> Self {
        let app = Self::open(scene, quick()).await;
        assert_eq!(app.downloads.refresh().await.problem, None);
        app.until(|_| true).await;
        app
    }

    /// Waits until the company has a certain state.
    async fn until(&self, fits: impl Fn(&CompanyStatus) -> bool) -> CompanyStatus {
        let mut state = self.downloads.watch();
        let found = state.wait_for(|companies| companies.iter().any(&fits));
        let companies = tokio::time::timeout(PATIENCE, found)
            .await
            .expect("the state comes in time")
            .expect("the app is open");
        companies
            .iter()
            .find(|one| fits(one))
            .expect("the company")
            .clone()
    }

    async fn until_ready(&self) -> CompanyStatus {
        self.until(|one| one.ready && one.size == 0 && one.step == Step::Idle)
            .await
    }

    async fn until_failed(&self, problem: Problem) -> CompanyStatus {
        self.until(|one| one.step == Step::Failed { problem }).await
    }

    fn files(&self) -> BTreeSet<String> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return BTreeSet::new();
        };
        entries
            .map(|entry| entry.expect("an entry").file_name())
            .map(|name| name.into_string().expect("a plain name"))
            .collect()
    }

    /// Reads everything that a download brought.
    fn check(&self) {
        self.library
            .read(COMPANY, |company| {
                assert!(!company.facts().expect("facts").is_empty());
                assert!(!company.lines().expect("lines").is_empty());
                for filing in company.filings() {
                    for document in &filing.documents {
                        company
                            .read_page(&filing.accession, &document.name)
                            .expect("a page");
                    }
                }
            })
            .expect("the company");
    }
}

fn installed(batch: u32) -> BTreeSet<String> {
    let mut files = BTreeSet::from(FileKind::ALL.map(|kind| file_name(COMPANY, batch, kind)));
    files.insert("installed.json".to_owned());
    files
}

#[tokio::test]
async fn a_company_arrives_with_its_progress() {
    let scene = Scene::new("downloads-one").await;
    let app = App::with_list(&scene).await;
    let before = app.until(|one| one.step == Step::Idle).await;
    assert!(!before.ready && before.size > 0 && before.done == 0);

    let mut state = app.downloads.watch();
    let steps = tokio::spawn(async move {
        let mut steps = Vec::new();
        while state.changed().await.is_ok() {
            let one = state.borrow_and_update()[0].clone();
            let is_ready = one.ready;
            steps.push(one);
            if is_ready {
                break;
            }
        }
        steps
    });
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
    assert_eq!(app.files(), installed(1));
    let steps = steps.await.expect("the steps");
    assert!(steps.iter().any(|one| one.step == Step::Downloading));
    assert!(steps.iter().all(|one| one.done <= one.size));
    let done: Vec<u64> = steps
        .iter()
        .filter(|one| !one.ready && one.step == Step::Downloading)
        .map(|one| one.done)
        .collect();
    assert!(done.is_sorted(), "{done:?}");
}

#[tokio::test]
async fn a_lost_connection_goes_on_from_there() {
    let scene = Scene::new("downloads-resume").await;
    let app = App::with_list(&scene).await;
    scene.server.answer("facts", Answer::Cut(1000));
    app.downloads.start(COMPANY).await;
    let failed = app.until_failed(Problem::Connection).await;
    assert!(!failed.ready && failed.done == 3000, "{failed:?}");
    assert!(app.library.companies().expect("a folder").is_empty());

    scene.server.repair();
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
    let requests = scene.server.requests();
    let first = &requests[0];
    assert!(
        first.starts_with("/releases/") && first.ends_with(" from 3000"),
        "the original address and the rest of the file: {requests:?}"
    );
}

#[tokio::test]
async fn a_closed_app_goes_on_at_its_next_start() {
    let scene = Scene::new("downloads-closed").await;
    let app = App::with_list(&scene).await;
    scene.server.answer("lines", Answer::Cut(500));
    app.downloads.start(COMPANY).await;
    app.until_failed(Problem::Connection).await;
    app.close().await;

    scene.server.repair();
    let app = App::open(&scene, quick()).await;
    app.until_ready().await;
    app.check();
    assert_eq!(app.files(), installed(1));
    let requests = scene.server.requests();
    assert!(
        requests.iter().all(|request| !request.contains("facts")),
        "a complete file does not come again: {requests:?}"
    );
}

#[tokio::test]
async fn a_damaged_part_starts_again() {
    let scene = Scene::new("downloads-part").await;
    let app = App::with_list(&scene).await;
    scene.server.answer("facts", Answer::Cut(1000));
    app.downloads.start(COMPANY).await;
    app.until_failed(Problem::Connection).await;
    let part = app.folder.join(format!("{COMPANY}-1-facts.parquet.part"));
    fs::write(part, [0; 700]).expect("a damaged part");
    scene.server.repair();
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
}

#[tokio::test]
async fn a_server_without_ranges_sends_the_whole_file() {
    let scene = Scene::new("downloads-whole").await;
    let app = App::with_list(&scene).await;
    scene.server.answer("facts", Answer::Cut(1000));
    app.downloads.start(COMPANY).await;
    app.until_failed(Problem::Connection).await;
    scene.server.repair();
    scene.server.answer("facts", Answer::Whole);
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
}

#[tokio::test]
async fn a_wrong_file_is_refused() {
    let scene = Scene::new("downloads-wrong").await;
    let app = App::with_list(&scene).await;
    let facts = scene
        .folder
        .join(format!("published/batch-1/{COMPANY}-1-facts.parquet"));
    let mut changed = fs::read(&facts).expect("the facts");
    changed[100] ^= 1;
    let longer = [changed.clone(), vec![0]].concat();
    for (answer, problem) in [
        (Answer::Content(changed), Problem::Signature),
        (Answer::Content(longer), Problem::Signature),
        (Answer::Endless, Problem::Signature),
        (Answer::Status(404), Problem::Server),
        (Answer::Status(503), Problem::Server),
        (
            Answer::Redirect("http://example.org/a".to_owned()),
            Problem::Server,
        ),
    ] {
        scene.server.repair();
        scene.server.answer("facts", answer.clone());
        app.downloads.start(COMPANY).await;
        let failed = app.until_failed(problem).await;
        assert!(!failed.ready && failed.done == 0, "{answer:?}: {failed:?}");
        assert_eq!(app.files(), BTreeSet::from(["wanted".to_owned()]));
        // The next problem is only new when the old one is gone.
        app.downloads.cancel(COMPANY).await;
        app.until(|one| one.step == Step::Idle).await;
        assert!(app.files().is_empty());
    }
    scene.server.repair();
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
}

#[tokio::test]
async fn a_file_that_is_too_short_never_counts() {
    let scene = Scene::new("downloads-short").await;
    let app = App::with_list(&scene).await;
    // The server is sure that this is the whole file.
    let short = Answer::Content(vec![7; 1000]);
    scene.server.answer("facts", short);
    app.downloads.start(COMPANY).await;
    let failed = app.until_failed(Problem::Server).await;
    assert!(!failed.ready && failed.done == 1000, "{failed:?}");

    // The wrong part does not stay in the way of the right file.
    scene.server.repair();
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
}

#[tokio::test]
async fn a_cancelled_download_leaves_nothing() {
    let scene = Scene::new("downloads-cancel").await;
    let app = App::with_list(&scene).await;
    let settings = DownloadSettings {
        pause: PATIENCE,
        ..quick()
    };
    app.close().await;
    let app = App::open(&scene, settings).await;
    scene.server.answer("lines", Answer::Cut(10));
    app.downloads.start(COMPANY).await;
    app.until(|one| one.step == Step::Downloading && one.done > 10)
        .await;
    app.downloads.cancel(COMPANY).await;
    let after = app.until(|one| one.step == Step::Idle).await;
    assert!(!after.ready && after.done == 0);
    assert!(app.files().is_empty());
}

#[tokio::test]
async fn a_full_disk_is_known_before_the_download() {
    let scene = Scene::new("downloads-space").await;
    App::with_list(&scene).await.close().await;
    let settings = DownloadSettings {
        spare: i64::MAX.unsigned_abs(),
        ..quick()
    };
    let app = App::open(&scene, settings).await;
    scene.server.repair();
    app.downloads.start(COMPANY).await;
    app.until_failed(Problem::Space).await;
    assert!(scene.server.requests().is_empty());
}

#[tokio::test]
async fn an_update_keeps_the_old_company_until_the_new_one_is_complete() {
    let scene = Scene::new("downloads-update").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;

    scene.pack(COMPANY);
    scene.sign(&common::in_a_month()).await;
    assert_eq!(app.downloads.refresh().await.problem, None);
    app.until(|one| one.ready && one.size > 0).await;
    scene.server.answer("pages", Answer::Status(503));
    app.downloads.start(COMPANY).await;
    let failed = app.until_failed(Problem::Server).await;
    assert!(failed.ready && failed.done > 0);
    app.check();

    scene.server.repair();
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
    assert_eq!(app.files(), installed(2));
}

/// Puts exactly these files into a folder.
fn put(folder: &Path, files: &BTreeMap<String, Vec<u8>>) {
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder).expect("a folder");
    for (name, content) in files {
        fs::write(folder.join(name), content).expect("a file");
    }
}

fn read_all(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let entries = fs::read_dir(folder).expect("a folder");
    entries
        .map(|entry| entry.expect("an entry").path())
        .map(|path| {
            let name = path.file_name().and_then(|name| name.to_str());
            let content = fs::read(&path).expect("a file");
            (name.expect("a plain name").to_owned(), content)
        })
        .collect()
}

#[tokio::test]
async fn a_stop_in_every_phase_leaves_a_whole_company() {
    const LIST: &str = "installed.json";
    let scene = Scene::new("downloads-stops").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    let old = read_all(&app.folder);
    scene.pack(COMPANY);
    scene.sign(&common::in_a_month()).await;
    assert_eq!(app.downloads.refresh().await.problem, None);
    app.until(|one| one.ready && one.size > 0).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    let new = read_all(&app.folder);
    let folder = app.folder.clone();
    app.close().await;

    let name = |kind| file_name(COMPANY, 2, kind);
    let half = |name: &str| new[name][..new[name].len() / 2].to_vec();
    let with = |base: &BTreeMap<_, _>, more: Vec<(String, Vec<u8>)>| {
        let mut files = base.clone();
        files.extend(more);
        files
    };
    let wanted = ("wanted".to_owned(), Vec::new());
    let facts = name(FileKind::Facts);
    let asked = with(&old, vec![wanted.clone()]);
    let in_a_file = with(&asked, vec![(format!("{facts}.part"), half(&facts))]);
    let before_the_check = with(&asked, vec![(format!("{facts}.part"), new[&facts].clone())]);
    let between_files = with(&asked, vec![(facts.clone(), new[&facts].clone())]);
    let mut all = with(&asked, vec![]);
    all.extend(
        new.iter()
            .filter(|(name, _)| *name != LIST)
            .map(|(name, content)| (name.clone(), content.clone())),
    );
    let in_the_list = with(&all, vec![(format!("{LIST}.7.part"), half(LIST))]);
    let before_the_cleaning = with(&all, vec![(LIST.to_owned(), new[LIST].clone())]);
    let mut in_a_removal = old.clone();
    in_a_removal.remove(LIST);

    // Each stop: the files that it leaves, and the batch that opens after it.
    for (phase, files, opens) in [
        ("after the request", &asked, Some(1)),
        ("in a file", &in_a_file, Some(1)),
        ("before the check of a file", &before_the_check, Some(1)),
        ("between two files", &between_files, Some(1)),
        ("before the installation", &all, Some(1)),
        ("in the list of files", &in_the_list, Some(1)),
        ("before the cleaning", &before_the_cleaning, Some(2)),
        ("in a removal", &in_a_removal, None),
    ] {
        put(&folder, files);
        let library = Library::new(folder.parent().expect("a folder").to_owned());
        let batch = library.read(COMPANY, |company| company.batches()[0].number);
        assert_eq!(batch.ok(), opens, "{phase}");

        let app = App::open(&scene, quick()).await;
        let done = async {
            // The cleaning comes after the company is there.
            while app.files()
                != if opens.is_some() {
                    installed(2)
                } else {
                    BTreeSet::new()
                }
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(PATIENCE, done).await.expect(phase);
        if opens.is_some() {
            app.until_ready().await;
            app.check();
            assert!(read_all(&folder) == new, "{phase}");
        }
        app.close().await;
    }
}

#[tokio::test]
async fn a_removed_company_can_come_back() {
    let scene = Scene::new("downloads-remove").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    fs::write(app.folder.join("notes.txt"), "of the user").expect("a file");
    app.downloads.remove(COMPANY).await.expect("no problem");
    let after = app.until(|one| !one.ready).await;
    assert_eq!((after.done, after.step), (0, Step::Idle));
    assert_eq!(app.files(), BTreeSet::from(["notes.txt".to_owned()]));
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
}

#[tokio::test]
async fn a_damaged_file_comes_again() {
    let scene = Scene::new("downloads-damaged").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.close().await;
    let app = App::open(&scene, quick()).await;
    fs::remove_file(app.folder.join(format!("{COMPANY}-1-lines.parquet"))).expect("a file");
    scene.server.repair();
    app.downloads.refresh().await;
    let found = app.until(|one| !one.ready).await;
    assert!(found.done > 0 && found.done < found.size);
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
    let files = scene.server.requests();
    let files = files.iter().filter(|one| one.starts_with("/releases/"));
    assert_eq!(files.count(), 1, "only the missing file comes");
}

#[tokio::test]
async fn a_repair_removes_only_what_is_damaged() {
    let scene = Scene::new("downloads-repair").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.downloads.repair(COMPANY).await.expect("no problem");
    assert_eq!(app.files(), installed(1));

    // The size stays the same, so only the hash can tell.
    let facts = app.folder.join(file_name(COMPANY, 1, FileKind::Facts));
    let mut content = fs::read(&facts).expect("a file");
    content[100] ^= 1;
    fs::write(&facts, content).expect("another content");
    app.downloads.repair(COMPANY).await.expect("no problem");
    let after = app.until_failed(Problem::Damaged).await;
    assert!(!after.ready);
    assert!(after.done > 0 && after.done < after.size);
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    app.check();
}

#[tokio::test]
async fn an_expired_list_brings_nothing_new() {
    let scene = Scene::new("downloads-expired").await;
    scene.pack(COMPANY);
    let expiry = Expiry::soon();
    scene.sign(&expiry.text()).await;
    let app = App::with_list(&scene).await;
    expiry.pass().await;
    app.downloads.start(COMPANY).await;
    app.until_failed(Problem::Expired).await;

    scene.sign(&common::in_a_month()).await;
    app.downloads.refresh().await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
}

#[tokio::test]
async fn a_withdrawn_batch_goes_and_the_others_stay() {
    let scene = Scene::new("downloads-withdrawn").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    let mut batches = scene.published.catalog().expect("a catalog").companies[COMPANY].clone();
    let mut second = batches[0].clone();
    second.number = 2;
    for file in &mut second.files {
        let name = file_name(COMPANY, 2, file.kind);
        fs::copy(app.folder.join(&file.name), app.folder.join(&name)).expect("a copy");
        file.name = name;
    }
    for (number, filing) in second.filings.iter_mut().enumerate() {
        filing.accession = format!("0000320193-26-{number:06}");
    }
    batches.push(second);
    Company::install(&app.folder, batches).expect("two batches");
    scene.server.repair();
    app.downloads.refresh().await;
    let mut state = app.downloads.watch();
    while app.files() != installed(1) {
        let change = tokio::time::timeout(PATIENCE, state.changed()).await;
        change.expect("in time").expect("the app is open");
    }
    app.until_ready().await;
    app.check();
    let requests = scene.server.requests();
    assert!(!requests.iter().any(|one| one.starts_with("/releases/")));
}

#[tokio::test]
async fn a_company_goes_with_its_only_batch() {
    let scene = Scene::new("downloads-only-batch").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    let mut catalog = scene.published.catalog().expect("a catalog");
    catalog.companies.clear();
    scene
        .published
        .write_list(&catalog, &scene.rules())
        .expect("a list");
    scene.sign(&common::in_a_month()).await;
    app.downloads.refresh().await;
    let mut state = app.downloads.watch();
    let gone = state.wait_for(Vec::is_empty);
    let gone = tokio::time::timeout(PATIENCE, gone).await;
    gone.expect("in time").expect("the app is open");
    assert!(app.files().is_empty());
}

#[tokio::test]
async fn an_undone_renewal_brings_the_old_batch_back() {
    let scene = Scene::new("downloads-undo").await;
    scene.pack(COMPANY);
    scene.sign(&common::in_a_month()).await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    app.until_ready().await;
    assert_eq!(app.files(), installed(2));

    undo(&scene.published, &scene.site, 1).expect("the old catalog");
    scene.sign(&common::in_a_month()).await;
    scene.server.answer("/releases/", Answer::Status(500));
    app.downloads.refresh().await;
    let found = app.until_failed(Problem::Server).await;
    assert!(!found.ready, "nobody sees the bad batch");
    scene.server.repair();
    app.downloads.refresh().await;
    app.until_ready().await;
    assert_eq!(app.files(), installed(1));
    app.check();
}

#[tokio::test]
async fn a_second_app_goes_on_with_the_list_of_the_first() {
    let scene = Scene::new("downloads-second").await;
    let first = App::with_list(&scene).await;
    let second = App::open(&scene, quick()).await;
    scene.pack(COMPANY);
    scene.sign(&common::in_a_month()).await;
    first.downloads.refresh().await;
    first.downloads.start(COMPANY).await;
    first.until_ready().await;
    first.close().await;

    scene.server.die_after(0);
    let state = second.downloads.refresh().await;
    assert_eq!(state.problem, Some(Problem::Connection));
    assert_eq!(state.list.expect("a list").version, 2);
    second.until_ready().await;
    assert_eq!(second.files(), installed(2));
    second.check();
}

#[tokio::test]
async fn new_rules_alone_change_the_revision_of_a_company() {
    let scene = Scene::new("downloads-revision").await;
    let app = App::with_list(&scene).await;
    app.downloads.start(COMPANY).await;
    let before = app.until_ready().await;

    // The same list again changes nothing.
    app.downloads.refresh().await;
    assert_eq!(app.until_ready().await.revision, before.revision);

    let measures = scene.rules().join("measures.toml");
    let text = fs::read_to_string(&measures).expect("the measures");
    fs::write(&measures, format!("{text}\n# Another text\n")).expect("other measures");
    let catalog = scene.published.catalog().expect("a catalog");
    scene
        .published
        .write_list(&catalog, &scene.rules())
        .expect("a list");
    scene.sign(&common::in_a_month()).await;
    app.downloads.refresh().await;
    let after = app.until(|one| one.revision != before.revision).await;
    assert!(after.ready);
    assert_eq!((after.used, after.size), (before.used, 0));
}
