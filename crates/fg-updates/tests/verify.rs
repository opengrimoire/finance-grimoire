//! Comparison of the public files with the ones of the maintainer.

mod common;

use common::Scene;
use common::server::Answer;
use fg_publish::verify::{Public, VerifyError};

fn public(scene: &Scene) -> Public {
    // A test reads the addresses of the repository, and the server takes their place.
    let rules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    Public::new(&rules, &scene.site, Some(&scene.server.address)).expect("a public side")
}

fn wrong(result: Result<usize, VerifyError>) -> Vec<String> {
    match result {
        Err(VerifyError::Different { wrong, .. }) => wrong,
        other => panic!("no difference: {other:?}"),
    }
}

#[tokio::test]
async fn a_complete_upload_is_right() {
    let scene = Scene::new("verify-right").await;
    let public = public(&scene);
    let catalog = scene.published.catalog().expect("a catalog");
    let files: usize = catalog
        .companies
        .values()
        .flatten()
        .map(|b| b.files.len())
        .sum();
    assert_eq!(
        public.check_files(&scene.published).await.expect("files"),
        files
    );
    // One root, one version of each of the three signed files, and the four files of the list.
    assert_eq!(public.check_page(&scene.site).await.expect("a page"), 8);
}

#[tokio::test]
async fn every_wrong_data_file_is_named() {
    let scene = Scene::new("verify-files").await;
    let public = public(&scene);
    scene.server.answer("lines", Answer::Status(404));
    scene
        .server
        .answer("pages", Answer::Content(b"another file".to_vec()));
    let wrong = wrong(public.check_files(&scene.published).await);
    assert_eq!(wrong.len(), 2, "{wrong:?}");
    assert!(
        wrong
            .iter()
            .any(|line| line.contains("lines") && line.contains("404"))
    );
    assert!(
        wrong
            .iter()
            .any(|line| line.contains("pages") && line.contains("another content"))
    );
}

#[tokio::test]
async fn an_old_page_is_found() {
    let scene = Scene::new("verify-page").await;
    let public = public(&scene);
    scene
        .server
        .answer("timestamp.json", Answer::Content(b"{}".to_vec()));
    let wrong = wrong(public.check_page(&scene.site).await);
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(wrong[0].contains("timestamp.json"));
}
