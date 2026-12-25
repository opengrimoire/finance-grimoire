//! Keeps the local index next to the companies on the device.

use std::sync::Arc;

use fg_data::index::Index;
use fg_updates::downloads::{CompanyStatus, Downloads};

/// Calculates each company after it arrived and forgets it after it is gone, so that a person does not wait
/// for it later. It never ends, and the app calls it once.
///
/// A company with a damaged file loses that file. Then its row offers the download again.
pub async fn follow(index: Arc<Index>, downloads: Downloads) {
    let mut state = downloads.watch();
    let mut known = None;
    loop {
        // A download changes the state many times, and the companies only once.
        let now = ready(&state.borrow_and_update());
        if known.as_ref() != Some(&now) {
            known = Some(now);
            match index.follow(&downloads.rules()).await {
                Ok(damaged) => {
                    for company in damaged {
                        repair(&downloads, &company).await;
                    }
                }
                Err(error) => eprintln!("{error}"),
            }
        }
        if state.changed().await.is_err() {
            return;
        }
    }
}

/// Removes the damaged files of a company, if there are any.
pub async fn repair(downloads: &Downloads, company: &str) {
    if let Err(problem) = downloads.repair(company).await {
        eprintln!("the damaged files of {company} are still there: {problem:?}");
    }
}

/// Names the companies that can be opened, with the size of the update that each one still misses.
fn ready(companies: &[CompanyStatus]) -> Vec<(String, u64)> {
    companies
        .iter()
        .filter(|company| company.ready)
        .map(|company| (company.id.clone(), company.size))
        .collect()
}
