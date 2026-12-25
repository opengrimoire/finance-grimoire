//! Signs lists with throwaway keys, and tries everything that must not be signed.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{company, empty_folder};
use fg_publish::pack::Published;
use fg_publish::signing::keys::{SecretKey, read_public};
use fg_publish::signing::root::{newest_root, sign_root};
use fg_publish::signing::site::{Review, Site, undo};
use fg_publish::signing::{SigningError, expiry};
use fg_updates::layout::{CATALOG, RULES};
use jiff::Timestamp;

const PASSWORD: &str = "only for this test";
const DAYS: u32 = 30;

/// One maintainer with keys, rules and a published company.
struct Desk {
    folder: PathBuf,
    published: Published,
    site: Site,
    main: SecretKey,
    publishing: SecretKey,
}

impl Desk {
    async fn new(name: &str) -> Self {
        let folder = empty_folder(name);
        fs::create_dir_all(folder.join("rules")).expect("a folder");
        for rules in RULES {
            fs::write(folder.join("rules").join(rules), rules).expect("a file");
        }
        let desk = Self {
            published: Published::new(folder.join("published")),
            site: Site::new(folder.join("page")),
            main: SecretKey::make().expect("a key"),
            publishing: SecretKey::make().expect("a key"),
            folder,
        };
        desk.root(&desk.main, &desk.publishing, true)
            .await
            .expect("a root");
        desk.pack(&["source"]);
        desk
    }

    fn rules(&self) -> PathBuf {
        self.folder.join("rules")
    }

    async fn root(
        &self,
        main: &SecretKey,
        publishing: &SecretKey,
        test: bool,
    ) -> Result<PathBuf, SigningError> {
        let publishing = publishing.public()?;
        sign_root(&self.site.metadata(), main, &publishing, &days(), test).await
    }

    /// Publishes companies that all have the same small fixture.
    fn pack(&self, companies: &[&str]) {
        let mut catalog = self.published.catalog().expect("a catalog");
        let number = catalog.next_number();
        for name in companies {
            let source = company(&self.folder, |page| page);
            let target = self.folder.join(name);
            if source != target {
                fs::create_dir_all(&target).expect("a folder");
                for file in fs::read_dir(&source).expect("a folder") {
                    let file = file.expect("a file");
                    fs::copy(file.path(), target.join(file.file_name())).expect("a copy");
                }
            }
            let batch = self.published.add(&self.folder, name, &[], number);
            let batch = batch.expect("a batch").expect("new filings");
            catalog.renew(name, batch);
        }
        self.published
            .write_list(&catalog, &self.rules())
            .expect("a list");
    }

    fn review(&self) -> Result<Review, SigningError> {
        self.site.review(&self.published, &self.rules())
    }

    async fn sign(&self, withdraw: bool) -> Result<Review, SigningError> {
        let review = self.review()?;
        self.site
            .sign(
                &self.published,
                &review,
                &self.publishing,
                &days(),
                withdraw,
            )
            .await?;
        Ok(review)
    }

    fn timestamp(&self) -> Vec<u8> {
        fs::read(self.site.metadata().join("timestamp.json")).expect("a signed list")
    }
}

fn days() -> String {
    expiry(Timestamp::now(), DAYS).expect("a date")
}

#[test]
fn a_key_opens_only_with_its_password() {
    let folder = empty_folder("signing-key");
    let path = folder.join("test.pem");
    let key = SecretKey::make().expect("a key");
    let public = key.save(&path, PASSWORD).expect("a file");
    let opened = SecretKey::open(&path, PASSWORD).expect("the same key");
    assert_eq!(
        opened.public().expect("a half"),
        key.public().expect("a half")
    );
    assert_eq!(
        read_public(&public).expect("a file"),
        key.public().expect("a half")
    );
    assert!(matches!(
        SecretKey::open(&path, "another password"),
        Err(SigningError::Password)
    ));
    assert!(matches!(
        SecretKey::open(&public, PASSWORD),
        Err(SigningError::NotAKey(_))
    ));
    let again = SecretKey::make().expect("a key").save(&path, PASSWORD);
    assert!(matches!(again, Err(SigningError::KeyExists(_))));
    assert_eq!(format!("{key:?}"), "SecretKey");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).expect("a file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[tokio::test]
async fn a_list_is_signed_and_renewed() {
    let desk = Desk::new("signing-renew").await;
    let review = desk.sign(false).await.expect("a signature");
    assert!(review.test && review.version == 1);
    assert_eq!(review.new["source"].0, 2);
    assert_eq!(review.changed.len(), RULES.len() + 1);
    assert!(review.to_string().starts_with("TEST KEYS"));

    let review = desk.sign(false).await.expect("a signature");
    assert_eq!(review.version, 2);
    assert!(review.new.is_empty() && review.changed.is_empty());
    assert!(review.unchecked.is_empty(), "these numbers were checked");

    fs::write(desk.rules().join("splits.toml"), "new").expect("a file");
    let catalog = desk.published.catalog().expect("a catalog");
    desk.published
        .write_list(&catalog, &desk.rules())
        .expect("a list");
    let review = desk.review().expect("a review");
    assert_eq!((review.new.len(), review.unchecked.len()), (0, 1));
    assert!(!desk.folder.join("page.new").exists());
}

#[tokio::test]
async fn a_list_that_changed_after_the_review_is_not_signed() {
    let desk = Desk::new("signing-swapped").await;
    desk.sign(false).await.expect("a signature");
    let before = desk.timestamp();

    let review = desk.review().expect("a review");
    desk.pack(&["other"]);
    let signed = desk
        .site
        .sign(&desk.published, &review, &desk.publishing, &days(), false)
        .await;
    assert!(matches!(signed, Err(SigningError::NotReviewed(_))));
    assert_eq!(desk.timestamp(), before);
}

#[tokio::test]
async fn a_changed_file_is_never_signed() {
    let desk = Desk::new("signing-changed").await;
    desk.sign(false).await.expect("a signature");
    let before = desk.timestamp();

    fs::write(desk.rules().join("splits.toml"), "new").expect("a file");
    assert!(matches!(desk.review(), Err(SigningError::OldRules(_))));
    fs::write(desk.rules().join("splits.toml"), "splits.toml").expect("a file");

    let file = desk.published.file(1, "source-1-pages.tar");
    let content = fs::read(&file).expect("a file");
    fs::write(&file, b"other").expect("a file");
    assert!(matches!(desk.review(), Err(SigningError::OtherFile(_))));

    // Even with a catalog that fits, a signed batch stays as it is.
    let mut catalog = desk.published.catalog().expect("a catalog");
    let entry = &mut catalog.companies.get_mut("source").expect("a company")[0].files[2];
    entry.size = 5;
    entry.sha256 = fg_data::hash::sha256(b"other");
    desk.published
        .write_list(&catalog, &desk.rules())
        .expect("a list");
    assert!(matches!(desk.review(), Err(SigningError::ChangedBatch(_))));
    fs::write(&file, content).expect("a file");
    assert_eq!(desk.timestamp(), before);
}

#[tokio::test]
async fn filings_disappear_only_on_purpose_and_numbers_never_go_back() {
    let desk = Desk::new("signing-undo").await;
    desk.sign(false).await.expect("version 1");
    desk.pack(&["other"]);
    desk.sign(false).await.expect("version 2");

    let catalog = undo(&desk.published, &desk.site, 1).expect("the old catalog");
    assert_eq!((catalog.last_batch, catalog.companies.len()), (2, 1));
    let review = desk.sign(false).await.expect("version 3");
    // Both companies have the same filings, so no filing disappears here.
    assert!(review.withdrawn.is_empty() && review.unchecked.is_empty());
    assert_eq!(Vec::from_iter(review.removed), ["other, batch-2"]);

    let mut empty = catalog.clone();
    empty.companies.clear();
    desk.published
        .write_list(&empty, &desk.rules())
        .expect("a list");
    assert!(matches!(
        desk.sign(false).await,
        Err(SigningError::Withdrawn(2))
    ));
    assert_eq!(desk.sign(true).await.expect("version 4").version, 4);

    // The batch of the first version may come back, and a new one gets a new number.
    undo(&desk.published, &desk.site, 2).expect("the old catalog");
    let review = desk.sign(false).await.expect("version 5");
    assert_eq!((review.new.len(), review.unchecked.len()), (2, 0));
    desk.pack(&["third"]);
    assert_eq!(desk.published.catalog().expect("a catalog").last_batch, 3);

    desk.sign(false).await.expect("version 6");

    // An old copy of the catalog comes back after the folder of the last batch is gone.
    let old = desk.site.catalog(5).expect("a catalog");
    fs::remove_dir_all(desk.folder.join("published/batch-3")).expect("a folder");
    fs::write(
        desk.published.list().join(CATALOG),
        serde_json::to_vec(&old).expect("a text"),
    )
    .expect("a file");
    let error = desk.review().expect_err("an old catalog");
    let is_old = matches!(error, SigningError::OldCatalog { now: 2, signed: 3 });
    assert!(is_old, "{error}");
}

#[tokio::test]
async fn only_the_named_keys_can_sign() {
    let desk = Desk::new("signing-keys").await;
    let (main, new) = (
        SecretKey::make().expect("a key"),
        SecretKey::make().expect("a key"),
    );
    assert!(matches!(
        desk.root(&main, &new, true).await,
        Err(SigningError::OtherMainKey)
    ));
    assert!(matches!(
        desk.root(&desk.main, &desk.main, true).await,
        Err(SigningError::SameKey)
    ));
    assert!(matches!(
        desk.root(&desk.main, &new, false).await,
        Err(SigningError::TestAndReal)
    ));
    desk.sign(false).await.expect("a signature");
    desk.root(&desk.main, &new, true).await.expect("a new root");
    assert_eq!(
        newest_root(&desk.site.metadata())
            .expect("a folder")
            .expect("a root")
            .0,
        2
    );
    assert!(matches!(
        desk.sign(false).await,
        Err(SigningError::OtherPublishingKey)
    ));
    let desk = Desk {
        publishing: new,
        ..desk
    };
    assert_eq!(desk.sign(false).await.expect("a signature").version, 2);
    assert!(Path::new(&desk.site.metadata().join("1.root.json")).exists());
}
