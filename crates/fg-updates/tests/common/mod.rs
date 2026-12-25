//! A maintainer with throwaway keys, a server and a device.

// Each test file uses only a part of this.
#![allow(dead_code)]

#[path = "../../../fg-publish/tests/common/mod.rs"]
pub mod company;
pub mod server;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use company::empty_folder;
use fg_publish::pack::Published;
use fg_publish::signing::expiry;
use fg_publish::signing::keys::SecretKey;
use fg_publish::signing::root::{newest_root, sign_root};
use fg_publish::signing::site::Site;
use fg_updates::layout::RULES;
use fg_updates::list::ListStore;
use fg_updates::source::{Addresses, Source};
use fg_updates::web::{Web, WebSettings};
use jiff::Timestamp;
use server::Server;

/// The company of the fixture. The rules of the repository describe it.
pub const COMPANY: &str = "aapl";
const DAYS: u32 = 30;

/// Everything that one test needs.
pub struct Scene {
    pub folder: PathBuf,
    pub published: Published,
    pub site: Site,
    pub main: SecretKey,
    pub publishing: SecretKey,
    pub server: Server,
}

/// The moment when a list expires during a test. A busy machine still signs and reads the list before it.
pub struct Expiry(Timestamp);

impl Expiry {
    pub fn soon() -> Self {
        Self(Timestamp::now() + Duration::from_secs(15))
    }

    pub fn text(&self) -> String {
        self.0.to_string()
    }

    /// Waits until the list has expired.
    pub async fn pass(&self) {
        while Timestamp::now() <= self.0 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

pub fn in_a_month() -> String {
    expiry(Timestamp::now(), DAYS).expect("a date")
}

impl Scene {
    /// Publishes one company and signs the first list.
    pub async fn new(name: &str) -> Self {
        let folder = empty_folder(name);
        let rules = folder.join("rules");
        fs::create_dir_all(&rules).expect("a folder");
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        for file in RULES {
            fs::copy(real.join(file), rules.join(file)).expect("a copy");
        }
        let page = folder.join("page");
        let published = folder.join("published");
        let scene = Self {
            server: Server::new(page.clone(), published.clone()),
            published: Published::new(published),
            site: Site::new(page),
            main: SecretKey::make().expect("a key"),
            publishing: SecretKey::make().expect("a key"),
            folder,
        };
        scene.root(&scene.publishing).await;
        scene.pack(COMPANY);
        scene.sign(&in_a_month()).await;
        scene
    }

    /// Signs the next root, which names one publishing key.
    pub async fn root(&self, publishing: &SecretKey) {
        let publishing = publishing.public().expect("a public half");
        sign_root(
            &self.site.metadata(),
            &self.main,
            &publishing,
            &in_a_month(),
            true,
        )
        .await
        .expect("a root");
    }

    pub fn rules(&self) -> PathBuf {
        self.folder.join("rules")
    }

    /// Publishes the company again as a new batch, with other files.
    pub fn pack(&self, id: &str) {
        let mut catalog = self.published.catalog().expect("a catalog");
        let number = catalog.next_number();
        let source = company::company(&self.folder, |page| {
            page.replace("</body>", &format!("<p>batch {number}</p></body>"))
        });
        let target = self.folder.join(id);
        if target.exists() {
            fs::remove_dir_all(&target).expect("the old copy");
        }
        fs::rename(source, target).expect("a new name");
        let batch = self.published.add(&self.folder, id, &[], number);
        catalog.renew(id, batch.expect("a batch").expect("new filings"));
        self.published
            .write_list(&catalog, &self.rules())
            .expect("a list");
    }

    /// Signs the current catalog and rules. Returns the version.
    pub async fn sign(&self, expires: &str) -> u64 {
        let rules = self.rules();
        let review = self.site.review(&self.published, &rules).expect("a review");
        self.site
            .sign(&self.published, &review, &self.publishing, expires, true)
            .await
            .expect("a signed list");
        review.version
    }

    /// Copies the page, so that the server can go back to it later.
    pub fn copy_page(&self, name: &str) -> PathBuf {
        let target = self.folder.join(name);
        copy(&self.folder.join("page"), &target);
        target
    }

    /// Puts a copy of the page back.
    pub fn restore_page(&self, copied: &Path) {
        let page = self.folder.join("page");
        fs::remove_dir_all(&page).expect("the page");
        copy(copied, &page);
    }

    /// Returns the first root, as a build has it.
    pub fn first_root(&self) -> Vec<u8> {
        fs::read(self.site.metadata().join("1.root.json")).expect("a root")
    }

    pub fn newest_root(&self) -> Vec<u8> {
        let (_, path) = newest_root(&self.site.metadata())
            .expect("the folder")
            .expect("a root");
        fs::read(path).expect("a root")
    }

    /// Opens the source like a build that has this root.
    pub fn source(&self, root: Vec<u8>) -> Source {
        self.source_without_server(root)
            .with_test_server(&self.server.address)
            .expect("a source")
    }

    pub fn source_without_server(&self, root: Vec<u8>) -> Source {
        let nowhere =
            "page = \"https://a.invalid/\"\nreleases = \"https://a.invalid/\"\ndownloads = []\n";
        Source::new(root, Addresses::parse(nowhere).expect("addresses")).expect("a source")
    }

    pub fn store(&self) -> ListStore {
        self.store_with(self.first_root())
    }

    pub fn store_with(&self, root: Vec<u8>) -> ListStore {
        ListStore::new(self.folder.join("device/list"), self.source(root))
    }
}

pub fn web() -> Web {
    let settings = WebSettings {
        loopback: true,
        connect: Duration::from_secs(5),
        silence: Duration::from_secs(5),
        ..WebSettings::default()
    };
    Web::new(settings, &["127.0.0.1"]).expect("a client")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for entry in fs::read_dir(from).expect("a folder") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("a copy");
        }
    }
}
