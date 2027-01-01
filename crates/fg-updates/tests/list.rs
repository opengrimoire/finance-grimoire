//! The app gets signed lists from a server that can do anything.

mod common;

use std::fs;

use common::server::Answer;
use common::{COMPANY, Expiry, Scene, in_a_month, web};
use fg_publish::signing::keys::SecretKey;
use fg_updates::layout::CATALOG;
use fg_updates::list::{ListError, ListStore};
use fg_updates::source::SourceError;
use fg_updates::web::{Web, WebError, WebSettings};
use jiff::Timestamp;

/// The version that the device uses without any network.
async fn kept(store: &ListStore) -> Option<u64> {
    let list = store.open().await.expect("a readable list");
    list.map(|list| list.version)
}

#[tokio::test]
async fn a_list_stays_on_the_device() {
    let scene = Scene::new("list-stays").await;
    let store = scene.store();
    assert_eq!(kept(&store).await, None, "nothing on a new device");
    let list = store.refresh(&web()).await.expect("the first list");
    assert_eq!(list.version, 1);
    assert!(list.catalog.companies.contains_key(COMPANY));
    let published = fg_data::rules::read_companies(&scene.rules().join("companies.toml"))
        .expect("the companies of the scene");
    assert_eq!(list.rules.companies, published);
    assert!(list.expires > Timestamp::now());

    scene.server.die_after(0);
    let again = scene.store().open().await.expect("a list").expect("a list");
    assert_eq!((again.version, again.revoked), (1, false));
    assert_eq!(again.catalog, list.catalog);
    assert_eq!(again.rules.hash, list.rules.hash);

    scene.server.repair();
    store.refresh(&web()).await.expect("the same list");
    let metadata = "/page/metadata";
    assert_eq!(
        scene.server.requests(),
        [
            format!("{metadata}/2.root.json"),
            format!("{metadata}/timestamp.json")
        ],
        "a list that did not change needs only two small requests"
    );
}

#[tokio::test]
async fn an_older_list_is_refused() {
    let scene = Scene::new("list-older").await;
    let store = scene.store();
    let old = scene.copy_page("old");
    scene.pack(COMPANY);
    scene.sign(&in_a_month()).await;
    assert_eq!(store.refresh(&web()).await.expect("a list").version, 2);
    scene.restore_page(&old);
    let error = store.refresh(&web()).await.expect_err("an older list");
    assert!(matches!(error, ListError::Older), "{error}");
    assert_eq!(kept(&store).await, Some(2));
}

#[tokio::test]
async fn an_expired_list_is_refused_and_the_kept_one_works() {
    let scene = Scene::new("list-expired").await;
    let store = scene.store();
    let expiry = Expiry::soon();
    scene.sign(&expiry.text()).await;
    let list = store.refresh(&web()).await.expect("still valid");
    expiry.pass().await;
    assert!(list.expires < Timestamp::now());
    let error = store.refresh(&web()).await.expect_err("an expired list");
    assert!(matches!(error, ListError::Expired), "{error}");
    assert_eq!(kept(&store).await, Some(2));

    let device = ListStore::new(
        scene.folder.join("new-device"),
        scene.source(scene.first_root()),
    );
    assert!(matches!(
        device.refresh(&web()).await,
        Err(ListError::Expired)
    ));
    assert_eq!(kept(&device).await, None);
    scene.sign(&in_a_month()).await;
    assert_eq!(store.refresh(&web()).await.expect("renewed").version, 3);
}

#[tokio::test]
async fn a_list_of_another_key_is_refused() {
    let scene = Scene::new("list-key").await;
    let store = scene.store();
    store.refresh(&web()).await.expect("the first list");
    let other = Scene::new("list-key-other").await;
    other.sign(&in_a_month()).await;
    scene.restore_page(&other.copy_page("copy"));
    let error = store.refresh(&web()).await.expect_err("another key");
    assert!(matches!(error, ListError::Signature(_)), "{error}");
    assert_eq!(kept(&store).await, Some(1));
}

#[tokio::test]
async fn a_changed_file_is_refused() {
    let scene = Scene::new("list-changed").await;
    let store = scene.store();
    store.refresh(&web()).await.expect("the first list");
    scene.pack(COMPANY);
    scene.sign(&in_a_month()).await;
    let catalog = fs::read(scene.published.catalog_path()).expect("the catalog");
    let mut changed = catalog.clone();
    let digit = changed
        .iter()
        .position(u8::is_ascii_digit)
        .expect("a digit");
    changed[digit] ^= 1;
    let longer = [&catalog[..], b" "].concat();
    let shorter = catalog[..catalog.len() - 1].to_vec();
    for (file, content) in [
        (CATALOG, changed),
        (CATALOG, longer),
        (CATALOG, shorter),
        ("2.targets.json", b"{}".to_vec()),
        ("2.snapshot.json", b"{}".to_vec()),
        ("timestamp.json", b"<html>".to_vec()),
    ] {
        scene.server.repair();
        scene.server.answer(file, Answer::Content(content));
        let error = store.refresh(&web()).await.expect_err("a changed file");
        assert!(matches!(error, ListError::Signature(_)), "{file}: {error}");
        assert_eq!(kept(&store).await, Some(1), "{file}");
    }
    scene.server.repair();
    scene.server.answer("timestamp.json", Answer::Endless);
    let error = store.refresh(&web()).await.expect_err("no end");
    let is_too_long = matches!(error, ListError::Web(WebError::TooLong(_)));
    assert!(is_too_long, "{error}");
    scene.server.repair();
    assert_eq!(store.refresh(&web()).await.expect("a list").version, 2);
}

#[tokio::test]
async fn a_lost_connection_keeps_the_old_list() {
    let scene = Scene::new("list-cut").await;
    let store = scene.store();
    store.refresh(&web()).await.expect("the first list");
    scene.pack(COMPANY);
    scene.sign(&in_a_month()).await;
    // The two roles of the list, the timestamp, the catalog, and the root that does not exist.
    let needed = 5;
    for answered in 0..needed {
        scene.server.die_after(answered);
        let error = store.refresh(&web()).await.expect_err("no connection");
        let is_connection = matches!(error, ListError::Web(WebError::Connection { .. }));
        assert!(is_connection, "{answered}: {error}");
        assert_eq!(kept(&store).await, Some(1), "{answered}");
    }
    scene.server.die_after(needed);
    assert_eq!(store.refresh(&web()).await.expect("a list").version, 2);
    assert_eq!(kept(&store).await, Some(2));
}

#[tokio::test]
async fn a_redirect_to_an_open_connection_is_refused() {
    let scene = Scene::new("list-redirect").await;
    let store = scene.store();
    let target = "http://example.invalid/timestamp.json?key=secret";
    scene
        .server
        .answer("timestamp.json", Answer::Redirect(target.to_owned()));
    let error = store.refresh(&web()).await.expect_err("plain HTTP");
    let ListError::Web(WebError::Address(address)) = &error else {
        panic!("{error}");
    };
    assert_eq!(address, "http://example.invalid/timestamp.json");

    let circle = format!("{}page/metadata/timestamp.json", scene.server.address);
    scene
        .server
        .answer("timestamp.json", Answer::Redirect(circle));
    let error = store.refresh(&web()).await.expect_err("a circle");
    let is_circle = matches!(error, ListError::Web(WebError::Redirects(_)));
    assert!(is_circle, "{error}");

    scene.server.repair();
    let release = Web::new(WebSettings::default(), &[]).expect("a client");
    let error = store.refresh(&release).await.expect_err("plain HTTP");
    let is_address = matches!(error, ListError::Web(WebError::Address(_)));
    assert!(is_address, "{error}");
    assert!(scene.server.requests().is_empty(), "nothing was sent");
}

#[tokio::test]
async fn a_replaced_key_never_works_again() {
    let mut scene = Scene::new("list-replaced").await;
    let store = scene.store();
    store.refresh(&web()).await.expect("the first list");
    let old = scene.copy_page("old");

    // The server shows the new root, but still the list of the old key.
    let lost = std::mem::replace(&mut scene.publishing, SecretKey::make().expect("a key"));
    scene.root(&scene.publishing).await;
    let error = store.refresh(&web()).await.expect_err("the old key");
    assert!(matches!(error, ListError::Signature(_)), "{error}");
    let list = store.open().await.expect("a list").expect("a list");
    assert_eq!((list.version, list.revoked), (1, true));

    // Now it hides the new root again.
    scene.restore_page(&old);
    let error = store.refresh(&web()).await.expect_err("the old key");
    assert!(matches!(error, ListError::Signature(_)), "{error}");

    // The new key signs two lists, and the server goes back to the first of them.
    scene.root(&scene.publishing).await;
    scene.sign(&in_a_month()).await;
    let first = scene.copy_page("first");
    scene.sign(&in_a_month()).await;
    let list = store.refresh(&web()).await.expect("the new key");
    assert_eq!((list.version, list.revoked), (3, false));
    scene.restore_page(&first);
    let error = store.refresh(&web()).await.expect_err("an older list");
    assert!(matches!(error, ListError::Older), "{error}");
    assert_eq!(kept(&store).await, Some(3));

    // A new release of the app brings the new root itself.
    let released = scene.store_with(scene.newest_root());
    assert_eq!(kept(&released).await, Some(3));
    drop(lost);
}

#[tokio::test]
async fn a_new_main_key_replaces_everything() {
    let scene = Scene::new("list-main").await;
    let store = scene.store();
    scene.sign(&in_a_month()).await;
    store.refresh(&web()).await.expect("a list");
    let other = Scene::new("list-main-other").await;
    let released = ListStore::new(
        scene.folder.join("device/list"),
        other.source(other.first_root()),
    );
    let list = released.open().await.expect("a list").expect("a list");
    assert_eq!((list.version, list.revoked), (2, true));
    let list = released.refresh(&web()).await.expect("the new list");
    assert_eq!((list.version, list.revoked), (1, false));
}

#[tokio::test]
async fn a_damaged_file_on_the_device_is_replaced() {
    let scene = Scene::new("list-damaged").await;
    let store = scene.store();
    store.refresh(&web()).await.expect("the first list");
    let path = scene.folder.join("device/list/list.json");
    let good = fs::read(&path).expect("the kept list");
    let partial = path.with_file_name("list.json.7.part");
    fs::write(partial, &good[..100]).expect("a write that stopped");
    let text = String::from_utf8(good.clone()).expect("a text");
    let renamed = text.replace("Apple", "Abble");
    assert_ne!(renamed, text);
    for damaged in [&good[..good.len() / 2], b"", renamed.as_bytes()] {
        fs::write(&path, damaged).expect("a damaged file");
        assert!(store.open().await.is_err());
        store.refresh(&web()).await.expect("a new copy");
        assert_eq!(kept(&store).await, Some(1));
    }
    let files = fs::read_dir(scene.folder.join("device/list")).expect("a folder");
    assert_eq!(files.count(), 1, "nothing else remains");
}

#[tokio::test]
async fn a_list_for_a_newer_app_leaves_the_old_one() {
    let scene = Scene::new("list-newer").await;
    let store = scene.store();
    store.refresh(&web()).await.expect("the first list");
    for (file, usable) in [("splits.toml", false), ("companies.toml", true)] {
        let path = scene.rules().join(file);
        let good = fs::read_to_string(&path).expect("a file");
        let other = if usable {
            good.replace("id = \"aapl\"", "id = \"other\"")
        } else {
            good.replace(
                "version = 1",
                &format!("version = {}", fg_data::rules::RULES_VERSION + 1),
            )
        };
        assert_ne!(good, other);
        fs::write(&path, other).expect("a file");
        let catalog = scene.published.catalog().expect("a catalog");
        scene
            .published
            .write_list(&catalog, &scene.rules())
            .expect("a list");
        scene.sign(&in_a_month()).await;
        let error = store.refresh(&web()).await.expect_err("not for this app");
        assert_eq!(matches!(error, ListError::NewerApp), !usable, "{error}");
        assert_eq!(matches!(error, ListError::Content(_)), usable, "{error}");
        assert_eq!(kept(&store).await, Some(1));
        fs::write(&path, good).expect("a file");
    }
}

#[tokio::test]
async fn only_a_test_root_can_use_a_local_server() {
    let scene = Scene::new("list-test-root").await;
    let text = String::from_utf8(scene.first_root()).expect("a text");
    let source = scene.source(text.clone().into_bytes());
    assert!(source.is_test());
    let real = text.replace(fg_updates::TEST_MARK, "x-something-else");
    let source = scene.source_without_server(real.into_bytes());
    assert!(!source.is_test());
    let result = source.with_test_server("http://127.0.0.1:1/");
    assert!(matches!(result, Err(SourceError::NotForTests)));
}
