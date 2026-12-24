//! What the app knows about its list, also when something fails.

mod common;

use std::fs;
use std::time::Duration;

use common::server::Answer;
use common::{Scene, later};
use fg_data::rules::Rules;
use fg_publish::signing::keys::SecretKey;
use fg_updates::updates::{Problem, Updates};
use fg_updates::web::WebSettings;

async fn device(scene: &Scene) -> Updates {
    let source = scene.source(scene.first_root());
    Updates::open(
        scene.folder.join("app"),
        Some(source),
        WebSettings::default(),
    )
    .await
    .expect("valid rules")
}

#[tokio::test]
async fn the_state_follows_the_list() {
    let scene = Scene::new("updates-state").await;
    let updates = device(&scene).await;
    let state = updates.state();
    assert_eq!((state.list, state.problem), (None, None));
    let built_in = Rules::built_in().expect("valid rules").hash;
    assert_eq!(updates.rules().hash, built_in);

    fs::write(scene.rules().join("splits.toml"), "version = 1\n").expect("other rules");
    scene.pack(common::COMPANY);
    scene.sign(&later(Duration::from_secs(3))).await;
    let state = updates.refresh().await;
    let list = state.list.expect("a list");
    assert_eq!(
        (list.version, list.expired, state.problem),
        (2, false, None)
    );
    assert_ne!(updates.rules().hash, built_in);

    scene.server.die_after(0);
    let state = updates.refresh().await;
    assert_eq!(state.problem, Some(Problem::Connection));
    assert_eq!(state.list.expect("the same list").version, 2);

    scene.server.repair();
    tokio::time::sleep(Duration::from_secs(4)).await;
    let state = updates.refresh().await;
    assert_eq!(state.problem, Some(Problem::Expired));
    assert!(state.list.expect("the same list").expired);
}

#[tokio::test]
async fn a_damaged_list_leaves_the_rules_of_the_build() {
    let scene = Scene::new("updates-damaged").await;
    device(&scene).await.refresh().await;
    fs::write(scene.folder.join("app/list/list.json"), "{").expect("a damaged file");
    let updates = device(&scene).await;
    assert_eq!(updates.state().problem, Some(Problem::Disk));
    let built_in = Rules::built_in().expect("valid rules").hash;
    assert_eq!(updates.rules().hash, built_in);
    assert_eq!(updates.refresh().await.problem, None);
}

#[tokio::test]
async fn only_one_app_changes_the_data() {
    let scene = Scene::new("updates-two").await;
    let first = device(&scene).await;
    assert_eq!(first.refresh().await.problem, None);
    let second = device(&scene).await;
    let state = second.refresh().await;
    assert_eq!(state.problem, Some(Problem::OtherApp));
    assert_eq!(state.list.expect("the kept list").version, 1);
    drop(first);
    assert_eq!(second.refresh().await.problem, None);
}

#[tokio::test]
async fn a_server_without_the_data_and_a_build_without_a_root_are_clear() {
    let scene = Scene::new("updates-server").await;
    let updates = device(&scene).await;
    scene
        .server
        .answer("/page/metadata/timestamp.json", Answer::Status(500));
    assert_eq!(updates.refresh().await.problem, Some(Problem::Server));

    let updates = Updates::open(scene.folder.join("none"), None, WebSettings::default())
        .await
        .expect("valid rules");
    assert_eq!(updates.refresh().await.problem, Some(Problem::NoSource));
    assert!(!scene.folder.join("none").exists(), "nothing to store");
}

#[tokio::test]
async fn a_replaced_key_stops_the_list_of_an_open_app() {
    let scene = Scene::new("updates-replaced").await;
    let updates = device(&scene).await;
    assert_eq!(updates.refresh().await.problem, None);
    let next = SecretKey::make().expect("a key");
    scene.root(&next).await;
    let state = updates.refresh().await;
    assert_eq!(state.problem, Some(Problem::Signature));
    assert!(state.list.expect("the same list").revoked);
}

#[tokio::test]
async fn a_list_that_takes_too_long_is_a_problem_of_the_connection() {
    let scene = Scene::new("updates-slow").await;
    let settings = WebSettings {
        list: Duration::ZERO,
        ..WebSettings::default()
    };
    let source = scene.source(scene.first_root());
    let updates = Updates::open(scene.folder.join("app"), Some(source), settings)
        .await
        .expect("valid rules");
    assert_eq!(updates.refresh().await.problem, Some(Problem::Connection));
}
