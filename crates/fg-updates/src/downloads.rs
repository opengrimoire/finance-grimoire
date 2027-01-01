//! The companies on the device, and the downloads that bring them there.
//!
//! [`Downloads`] is the only owner of this process. One job at a time changes files, so a download, an
//! update and a clean-up never meet. Everything that must survive a closed app is on the disk: the partial
//! files, and a mark for each company that the user asked for.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fg_data::batch::Batch;
use fg_data::hash::sha256;
use fg_data::library::Library;
use fg_data::rules::{Comparison, Rules};
use jiff::Timestamp;
use serde::Serialize;
use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use crate::list::{List, lock};
use crate::shelf::{Pending, Shelf, Stock, is_readable};
use crate::space::has_room;
use crate::transfer::{Break, Verdict, finish, receive};
use crate::updates::{ListState, Problem, Updates};

/// How a download behaves.
#[derive(Clone, Copy, Debug)]
pub struct DownloadSettings {
    /// How often it asks for a file before it gives up.
    pub tries: u32,
    /// Time between two tries.
    pub pause: Duration,
    /// Shortest time between two reports of the progress.
    pub report: Duration,
    /// Bytes that must stay free on the disk.
    pub spare: u64,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self {
            tries: 3,
            pause: Duration::from_secs(1),
            report: Duration::from_millis(100),
            spare: 200 * 1024 * 1024,
        }
    }
}

/// What happens with a company now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "name", rename_all = "snake_case")]
pub enum Step {
    /// Nothing.
    Idle,
    /// Another company comes first.
    Waiting,
    /// Its files arrive.
    Downloading,
    /// The last try failed. What arrived stays, so the next one goes on from there.
    Failed {
        /// Why.
        problem: Problem,
    },
}

/// What a person knows a company by. It comes from the rules, so it is there before a download.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CompanyProfile {
    /// Name that people know.
    pub name: String,
    /// Country of its exchange, with the two letters of ISO 3166.
    pub country: String,
    /// Symbols of its shares at the exchange.
    pub tickers: Vec<String>,
    /// Stock exchange.
    pub exchange: String,
    /// Month near whose end the fiscal year ends, from 1 to 12.
    pub fiscal_year_end_month: i8,
    /// What it does.
    pub industry: IndustryName,
    /// What its numbers were compared with before they were signed.
    pub comparison: Comparison,
}

/// An industry in each language of the interface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IndustryName {
    /// In English.
    pub en: String,
    /// In Spanish.
    pub es: String,
}

impl CompanyProfile {
    /// Takes the profile from the rules, or nothing if they do not have the company.
    #[must_use]
    pub fn find(rules: &Rules, id: &str) -> Option<Self> {
        let known = rules.companies.companies.iter().find(|one| one.id == id)?;
        Some(Self {
            name: known.name.clone(),
            country: known.country.clone(),
            tickers: known
                .shares
                .iter()
                .filter_map(|share| share.ticker.clone())
                .collect(),
            exchange: known.exchange.clone(),
            fiscal_year_end_month: known.fiscal_year_end_month,
            comparison: known.comparison(),
            industry: IndustryName {
                en: known.industry.en.clone(),
                es: known.industry.es.clone(),
            },
        })
    }
}

/// A company of the list or of the device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CompanyStatus {
    /// Its short name.
    pub id: String,
    /// What people know it by. An app with older rules can miss it.
    pub profile: Option<CompanyProfile>,
    /// It can be opened.
    pub ready: bool,
    /// Bytes of the files that a download brings. It is zero when the device has everything.
    pub size: u64,
    /// Bytes of them that are already here.
    pub done: u64,
    /// Bytes of the installed files.
    pub used: u64,
    /// Changes when the same question can get another answer: with the installed files and with the rules.
    pub revision: String,
    /// What happens now.
    pub step: Step,
}

/// Why a download ended.
enum Stop {
    Cancelled,
    Problem(Problem),
}

impl From<Problem> for Stop {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
    }
}

#[derive(Debug, Default)]
struct Queue {
    waiting: VecDeque<String>,
    active: Option<String>,
    /// The user does not want the active company any more.
    cancelled: bool,
    failed: BTreeMap<String, Problem>,
    /// The list is another one, so files can be out of use.
    changed: bool,
}

impl Queue {
    fn step(&self, company: &str) -> Step {
        if self.active.as_deref() == Some(company) {
            Step::Downloading
        } else if self.waiting.iter().any(|one| one == company) {
            Step::Waiting
        } else {
            self.failed
                .get(company)
                .map_or(Step::Idle, |problem| Step::Failed { problem: *problem })
        }
    }

    fn add(&mut self, company: &str) {
        if matches!(self.step(company), Step::Idle | Step::Failed { .. }) {
            self.failed.remove(company);
            self.waiting.push_back(company.to_owned());
        }
    }
}

#[derive(Debug)]
struct Inner {
    updates: Arc<Updates>,
    library: Library,
    settings: DownloadSettings,
    queue: Mutex<Queue>,
    /// There is something to do.
    wake: Notify,
    /// Somebody cancelled the active download.
    stop: Notify,
    state: watch::Sender<Vec<CompanyStatus>>,
    /// Only one thread at a time describes the device, so an old description never follows a new one.
    looking: Mutex<()>,
}

/// The only owner of the companies on the device. Every copy is the same one.
#[derive(Clone, Debug)]
pub struct Downloads(Arc<Inner>);

impl Downloads {
    /// Joins the list with the companies on the device. Nothing changes before [`Downloads::run`].
    #[must_use]
    pub fn new(updates: Arc<Updates>, library: Library, settings: DownloadSettings) -> Self {
        let this = Self(Arc::new(Inner {
            updates,
            library,
            settings,
            queue: Mutex::new(Queue {
                changed: true,
                ..Queue::default()
            }),
            wake: Notify::new(),
            stop: Notify::new(),
            state: watch::Sender::default(),
            looking: Mutex::new(()),
        }));
        // Whoever follows the state gets the companies of the device at once.
        this.look();
        this
    }

    /// Follows the state of all companies. They are in the order of their short names.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<Vec<CompanyStatus>> {
        self.0.state.subscribe()
    }

    /// Returns the rules that belong to the companies: the ones of the last good list, or of this build.
    #[must_use]
    pub fn rules(&self) -> Arc<Rules> {
        self.0.updates.rules()
    }

    /// Does the work, one company after the other. It never ends, and the app calls it once.
    pub async fn run(&self) {
        loop {
            let is_newer = self.0.updates.catch_up().await;
            let changed = std::mem::take(&mut lock(&self.0.queue).changed) || is_newer;
            if changed {
                self.away(Self::tidy).await;
                self.away(Self::look).await;
            }
            let next = {
                let mut queue = lock(&self.0.queue);
                queue.active = queue.waiting.pop_front();
                queue.cancelled = false;
                queue.active.clone()
            };
            match next {
                Some(company) => self.work(company).await,
                None => self.0.wake.notified().await,
            }
        }
    }

    /// Asks the source for a new list. Downloads that failed before start again when it is good.
    pub async fn refresh(&self) -> ListState {
        let state = self.0.updates.refresh().await;
        {
            let mut queue = lock(&self.0.queue);
            if state.problem.is_none() {
                queue.failed.clear();
            }
            queue.changed = true;
        }
        self.0.wake.notify_one();
        state
    }

    /// Puts a company at the end of the queue. It also starts a failed download again.
    pub async fn start(&self, company: &str) {
        let id = company.to_owned();
        self.away(move |this| {
            let wanted = this.batches(&id).and_then(|_| {
                this.0.updates.may_change()?;
                this.change(&id, |shelf| shelf.want())
            });
            let mut queue = lock(&this.0.queue);
            match wanted {
                Ok(()) => queue.add(&id),
                Err(problem) => {
                    queue.failed.insert(id, problem);
                }
            }
            drop(queue);
            this.look();
        })
        .await;
        self.0.wake.notify_one();
    }

    /// Ends a download and removes what arrived. A company that was complete before stays.
    pub async fn cancel(&self, company: &str) {
        let is_active = {
            let mut queue = lock(&self.0.queue);
            queue.failed.remove(company);
            queue.waiting.retain(|one| one != company);
            let is_active = queue.active.as_deref() == Some(company);
            queue.cancelled |= is_active;
            is_active
        };
        if is_active {
            // The job itself removes its files.
            self.0.stop.notify_one();
            let mut state = self.watch();
            // The state cannot close, because this object has its other end.
            let _ = state
                .wait_for(|_| lock(&self.0.queue).active.as_deref() != Some(company))
                .await;
            return;
        }
        let id = company.to_owned();
        self.away(move |this| {
            this.discard(&id);
            this.look();
        })
        .await;
    }

    /// Removes a company from the device. It can be downloaded again.
    ///
    /// # Errors
    ///
    /// Fails if this app may not change the data, or if a file cannot be removed.
    pub async fn remove(&self, company: &str) -> Result<(), Problem> {
        self.cancel(company).await;
        let id = company.to_owned();
        self.away(move |this| {
            let removed = this
                .0
                .updates
                .may_change()
                .and_then(|()| this.change(&id, |shelf| shelf.remove()));
            this.look();
            removed
        })
        .await
        .unwrap_or(Err(Problem::Disk))
    }

    /// Removes the damaged files of a company, so that it can be downloaded again. The other ones stay,
    /// and the status of the company says what happened.
    ///
    /// # Errors
    ///
    /// Fails if this app may not change the data, or if a file cannot be read or removed.
    pub async fn repair(&self, company: &str) -> Result<(), Problem> {
        let id = company.to_owned();
        self.away(move |this| {
            let repaired = this
                .0
                .updates
                .may_change()
                .and_then(|()| this.change(&id, |shelf| shelf.repair()));
            if repaired == Ok(true) {
                let mut queue = lock(&this.0.queue);
                queue.failed.insert(id, Problem::Damaged);
            }
            this.look();
            repaired.map(drop)
        })
        .await
        .unwrap_or(Err(Problem::Disk))
    }

    async fn work(&self, company: String) {
        self.away(Self::look).await;
        let result = self.download(&company).await;
        // A cancelled download has nothing to say, also when it failed at the same moment.
        let is_cancelled = result.is_err() && lock(&self.0.queue).cancelled;
        let id = company.clone();
        if is_cancelled {
            self.away(move |this| this.discard(&id)).await;
        }
        {
            let mut queue = lock(&self.0.queue);
            queue.active = None;
            if let Err(Stop::Problem(problem)) = result
                && !is_cancelled
            {
                queue.failed.insert(company, problem);
            }
        }
        self.away(Self::look).await;
    }

    async fn download(&self, company: &str) -> Result<(), Stop> {
        self.0.updates.may_change()?;
        loop {
            // A new list can arrive between two files, and then it counts.
            let (_, batches) = self.batches(company)?;
            let id = company.to_owned();
            let stock = self
                .away(move |this| this.stock(&id, Some(&batches)))
                .await
                .ok_or(Problem::Disk)?;
            let Some(next) = stock.next() else {
                return self.install(company).await;
            };
            self.expect_room(company, stock.size() - stock.done())?;
            self.fetch(company, next, stock.done() - next.done).await?;
        }
    }

    async fn install(&self, company: &str) -> Result<(), Stop> {
        let id = company.to_owned();
        let installed = self.away(move |this| {
            let (_, batches) = this.batches(&id)?;
            this.within(&id, |shelf| shelf.install(&batches))?
        });
        Ok(installed.await.unwrap_or(Err(Problem::Disk))?)
    }

    /// Gets one file, with some tries.
    async fn fetch(&self, company: &str, pending: &Pending, before: u64) -> Result<(), Stop> {
        let (source, web) = self.0.updates.source()?;
        let address = source
            .data_file(pending.batch, &pending.file.name)
            .map_err(|_| Problem::Content)?;
        let folder = self.0.library.folder(company).ok_or(Problem::Content)?;
        let (_, batches) = self.batches(company)?;
        let batch = batches
            .into_iter()
            .find(|batch| batch.number == pending.batch)
            .ok_or(Problem::Content)?;
        let last_report = Mutex::new(None);
        let progress = |done: u64| self.report(company, before + done, &last_report);
        let mut tries = 1;
        loop {
            let received = tokio::select! {
                biased;
                () = self.cancelled() => return Err(Stop::Cancelled),
                received = receive(web, &address, &folder, &pending.file, progress) => received,
            };
            let problem = match received {
                Ok(is_resumed) => {
                    let (folder, batch, file) =
                        (folder.clone(), batch.clone(), pending.file.clone());
                    let verdict = self.away(move |_| finish(&folder, &batch, &file)).await;
                    match verdict.ok_or(Problem::Disk)? {
                        Ok(Verdict::Right) => return Ok(()),
                        // An old part can be damaged. Only a file from one answer proves that the server
                        // has another content.
                        Ok(Verdict::Wrong) if is_resumed => Problem::Signature,
                        Ok(Verdict::Wrong) => return Err(Problem::Signature.into()),
                        Err(Break::Lost(problem) | Break::Final(problem)) => {
                            return Err(problem.into());
                        }
                    }
                }
                Err(Break::Final(problem)) => return Err(problem.into()),
                Err(Break::Lost(problem)) => problem,
            };
            if tries >= self.0.settings.tries {
                return Err(problem.into());
            }
            tries += 1;
            tokio::select! {
                biased;
                () = self.cancelled() => return Err(Stop::Cancelled),
                () = tokio::time::sleep(self.0.settings.pause) => {}
            }
        }
    }

    /// Waits until somebody cancels the active download.
    async fn cancelled(&self) {
        while !lock(&self.0.queue).cancelled {
            self.0.stop.notified().await;
        }
    }

    fn report(&self, company: &str, done: u64, last: &Mutex<Option<Instant>>) {
        let mut last = lock(last);
        if last.is_some_and(|last| last.elapsed() < self.0.settings.report) {
            return;
        }
        *last = Some(Instant::now());
        self.0.state.send_if_modified(|companies| {
            let found = companies.iter_mut().find(|one| one.id == company);
            found.is_some_and(|one| std::mem::replace(&mut one.done, done) != done)
        });
    }

    fn expect_room(&self, company: &str, bytes: u64) -> Result<(), Problem> {
        let folder = self.0.library.folder(company).ok_or(Problem::Content)?;
        match has_room(&folder, bytes.saturating_add(self.0.settings.spare)) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Problem::Space),
            Err(error) => {
                eprintln!("the free space is not known: {error}");
                Err((&error).into())
            }
        }
    }

    /// Returns the files that a download may bring now.
    fn batches(&self, company: &str) -> Result<(Arc<List>, Vec<Batch>), Problem> {
        let list = self.0.updates.list().ok_or_else(|| {
            let problem = self.0.updates.state().problem;
            problem.unwrap_or(Problem::Connection)
        })?;
        if list.revoked {
            return Err(Problem::Revoked);
        }
        if list.expires <= Timestamp::now() {
            return Err(Problem::Expired);
        }
        let batches = list.catalog.companies.get(company);
        let batches = batches.ok_or(Problem::Content)?.clone();
        if is_readable(&batches) {
            Ok((list, batches))
        } else {
            Err(Problem::NewerApp)
        }
    }

    fn stock(&self, company: &str, batches: Option<&[Batch]>) -> Stock {
        self.0
            .library
            .folder(company)
            .map(|folder| Shelf::new(company, &folder).look(batches))
            .unwrap_or_default()
    }

    /// Changes a company while nobody reads it.
    fn within<T>(&self, company: &str, job: impl FnOnce(&Shelf) -> T) -> Result<T, Problem> {
        self.0
            .library
            .change(company, |folder| job(&Shelf::new(company, folder)))
            .map_err(|error| {
                eprintln!("{error}");
                Problem::Content
            })
    }

    fn change<T>(
        &self,
        company: &str,
        job: impl FnOnce(&Shelf) -> io::Result<T>,
    ) -> Result<T, Problem> {
        self.within(company, job)?.map_err(|error| {
            eprintln!("the files of {company} cannot be changed: {error}");
            (&error).into()
        })
    }

    fn discard(&self, company: &str) {
        let discarded = self
            .0
            .updates
            .may_change()
            .and_then(|()| self.change(company, |shelf| shelf.discard()));
        if let Err(problem) = discarded {
            lock(&self.0.queue)
                .failed
                .insert(company.to_owned(), problem);
        }
    }

    /// Names the companies of the list and the ones on the device.
    fn names(&self, list: Option<&List>) -> BTreeSet<String> {
        let mut names = self.0.library.folders().unwrap_or_else(|error| {
            eprintln!("the companies on this device cannot be read: {error}");
            BTreeSet::new()
        });
        names.extend(
            list.iter()
                .flat_map(|list| list.catalog.companies.keys().cloned()),
        );
        names
    }

    /// Follows a change of the list. It removes files that nothing uses, takes back what the maintainer
    /// withdrew, and goes on with every company that the user asked for.
    fn tidy(&self) {
        if self.0.updates.may_change().is_err() {
            return;
        }
        let list = self.0.updates.list();
        let catalog = list
            .as_ref()
            .filter(|list| !list.revoked)
            .map(|list| &list.catalog);
        for company in self.names(list.as_deref()) {
            let batches = catalog
                .and_then(|catalog| catalog.companies.get(&company))
                .filter(|batches| is_readable(batches));
            let is_wanted = self.within(&company, |shelf| {
                if let Some(catalog) = catalog {
                    let is_withdrawn = |batch: &Batch| catalog.is_withdrawn(&company, batch);
                    shelf.withdraw(is_withdrawn, batches.is_some())?;
                }
                let stock = shelf.look(batches.map(Vec::as_slice));
                if let Some(batches) = batches
                    && stock.ready
                    && !stock.current
                    && stock.next().is_none()
                {
                    return shelf.install(batches).map(|()| false);
                }
                // Without a good list nobody knows which partial files are still of use.
                if batches.is_some() || !stock.wanted {
                    let coming = batches.filter(|_| stock.wanted).map(Vec::as_slice);
                    shelf.clean(coming).map_err(|error| Problem::from(&error))?;
                }
                Ok(stock.wanted && batches.is_some())
            });
            match is_wanted {
                Ok(Ok(true)) => {
                    let mut queue = lock(&self.0.queue);
                    if !queue.failed.contains_key(&company) {
                        queue.add(&company);
                    }
                }
                Ok(Ok(false)) => {}
                Ok(Err(problem)) | Err(problem) => {
                    eprintln!("{company} cannot be put in order: {problem:?}");
                }
            }
        }
    }

    /// Describes the device again, and tells everybody who follows it.
    fn look(&self) {
        let _looking = lock(&self.0.looking);
        let list = self.0.updates.list();
        let rules = self.rules();
        let mut companies = Vec::new();
        for id in self.names(list.as_deref()) {
            let batches = list
                .as_ref()
                .and_then(|list| list.catalog.companies.get(&id));
            let stock = self.stock(&id, batches.map(Vec::as_slice));
            let step = lock(&self.0.queue).step(&id);
            // An empty folder is not a company.
            if stock.ready || batches.is_some() || step != Step::Idle {
                companies.push(CompanyStatus {
                    profile: CompanyProfile::find(&rules, &id),
                    used: stock.used,
                    revision: sha256(format!("{}{}", rules.hash, stock.revision).as_bytes()),
                    ready: stock.ready,
                    size: stock.size(),
                    done: stock.done(),
                    step,
                    id,
                });
            }
        }
        self.0.state.send_replace(companies);
    }

    /// Does a job with files on a thread that may wait. Returns nothing if the job broke down.
    async fn away<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Self) -> T + Send + 'static,
    ) -> Option<T> {
        let this = self.clone();
        match tokio::task::spawn_blocking(move || job(&this)).await {
            Ok(result) => Some(result),
            Err(error) => {
                eprintln!("a job with the files ended early: {error}");
                None
            }
        }
    }
}
