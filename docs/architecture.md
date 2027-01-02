# Architecture

Labels such as **Decided** and **Proposed** are explained in [AGENTS.md](../AGENTS.md).

## Platforms

**Decided:**

- One multi-platform app built with Tauri v2, Rust and Svelte 5, similar to [Ganbaru](https://github.com/opengrimoire/ganbaru). Check how Ganbaru solves a problem before you design a new solution.
- The desktop is the main platform. The order is Linux and Windows, then Android. Apple platforms have no date.
- AI uses the official command-line tools of the providers, with the user's own subscription, on the user's computer. It is opt-in.

## Parts

| Part | Language | Job |
| --- | --- | --- |
| `pipeline/` | Python | Runs Arelle on original filings. It writes raw facts, the order of statement lines, and the places of older numbers. Nothing else. |
| `crates/fg-core` | Rust | Types, periods, standardized measures, formulas, ratios and forecast. No input or output. |
| `crates/fg-data` | Rust | Files of a company, Parquet, filing text, local index and queries |
| `crates/fg-updates` | Rust | Signed list, downloads and verification |
| `crates/fg-export` | Rust | Writes the tables of a workbook as CSV and Excel files |
| `crates/fg-publish` | Rust | Maintainer tool: clean pages, packing, cross-check and signing. It never ships. |
| `apps/client` | Svelte and Rust | Interface and a thin Tauri command layer |

Each rule about numbers exists once, in Rust. The maintainer tool and the app share it, so they cannot disagree. The crates do not depend on Tauri.

## Languages

**Decided econometrics:** all models are built into the app. The user never installs R, Python or anything else to run them.

**Decided languages for now, by where the code runs:**

- **App core: Rust.** It covers parsing, storage, ratios, valuation, portfolios, common statistics and the main forecasts. It is the only option here that runs well on every target device.
- **Advanced econometrics: R inside the app.** [webR](https://github.com/r-wasm/webr) is R compiled to WebAssembly, so the app can ship it with fixed package versions. It must first pass the checks below.
- **Data pipeline: Python is allowed.** It runs on maintainer machines, not on user devices. XBRL processing uses Arelle (Apache 2.0) instead of a new parser. OCR is only for documents without structured data. Python packages are managed with `uv`, never with `pip` directly.

**Proposed for languages:**

- **Phones:** a phone asks the desktop for advanced econometrics results.
- **R and Python as references.** Tests compare Rust results with established R and Python packages.
- **R and Python as plugins.** Desktop users can run their own analyses with them. No built-in feature needs them.
- **C only through existing libraries** with maintained Rust bindings.

Rust has strong linear algebra and optimization crates, but its econometrics crates are young. Do not depend on one without checking its results, maintainers and use.

webR was tested in Node in December 2026. ARIMA, GARCH, VAR and panel models ran in less than 1 second each, after a start of about 3 seconds. With the packages for these models, it adds about 100 MB to the app. Before the app depends on it:

- Test it inside Tauri on Linux and Windows, without an internet connection.
- Compare its results with normal R.
- Resolve the licenses of `numDeriv` and `rbibutils`. They are GPL-2 only, which can conflict with AGPL 3.0, and `fixest`, `fGarch` and `plm` need them.

## Facts and their places

A fact is one number or text that a company reported. Each row has its filer, filing, tag, dimensions, unit, period, exact value and place in the document.

- **Raw first.** The original files stay unchanged on the maintainer machine. Everything else is derived from them and can be rebuilt.
- **Exact numbers.** A value is `DECIMAL(38, 8)`. The pipeline rejects a value with more decimals and never rounds it. Floating point is only for statistics.
- **Known at the time.** A later report of the same number is a new row. Every query takes a "known at" date.
- **Missing is missing.** A value that was not found has a reason and never becomes zero.

The place of a number has one of four kinds:

| Kind | Meaning | What the app does |
| --- | --- | --- |
| `inline` | The document marks the number (inline XBRL) | Highlights it |
| `matched` | An older filing with one safe match | Highlights it |
| `later` | A later filing marks the same value and period | Opens that filing and says so |
| `statement` | Only the statement or section is known | Opens it and says that the exact cell was not found |

Never highlight a guess.

The data and the page can disagree about a sign. A few companies give a cost without a sign in their data and print it in parentheses. "As reported" keeps the sign of the data, and `pnpm run check:data` counts these numbers.

## Sources and accounting standards

**Proposed:** everything in this section. The maintainer has not judged it yet.

A filing comes from one source: `sec` for the United States, or `cnbv` for Mexico. Every fact names the source of its filing, the identifier that the source gives to the filing, and its accounting standard.

- **One list of sources.** `Source` in `crates/fg-core/src/fact.rs` has them. Each source has its own rule for a valid identifier. Only a filing of the SEC has the number of its filer.
- **Traits of a source.** `apps/client/src/lib/filing/sources.ts` says for each source whether it has pages, whether its filings open at the source, and how its forms are named. The interface asks this table and never asks for the name of a source.
- **A source without pages.** A report of the CNBV is an XBRL file, not a page. The place of each number is the name of that file and the identifier of the fact in it. The source panel shows the tag, the file and the fact. It has no link, because the address of a report at the CNBV is **open**. A correction or a split that the rules prove with such a report has no link either.
- **Rules of a company.** `data/companies.toml` gives each company its country, and its identifiers at the SEC or its key at the CNBV. Scriptorium names the folder of a company with that key. **Proposed:** `annual_reading` names the source that read the annual reports of a company of another source. `fg-publish compare` uses that reading, and the app shows the level of comparison of each company.
- **Tags by standard.** `data/measures.toml` lists the standards (`us-gaap`, `ifrs`) with the taxonomies of each. A measure has one list of tags for each standard. A measure without a list for a standard is missing in the filings of that standard. [measures.md](measures.md) has the choices for IFRS.
- **Names of the lines.** A Mexican statement "as reported" has the Spanish names of the form of the CNBV, in both languages of the app. The standardized statements have the names of the app.
- **The standard of a company** is the standard of its newest filing. The company page shows it, and the comparison says when the chosen companies follow different ones. **Known limit:** a company that changed its standard shows only the new one.
- **Currencies.** A number keeps the currency of its filing, and the app never converts money. A sum, a difference, an average, a change or a ratio across two currencies is missing with the reason "different currencies". This happens when a company changes the currency of its reports, as Cemex and Gruma did. The forecast starts its series again at such a change.
- **Prices.** A price has a currency. A price of the SEC is in US dollars for one share. **Proposed:** a Mexican price is in the currency of the statements of its day, and `fg-publish import` calculates it from the holdings that funds report to the SEC. A share class with `shares_per_unit` in `data/companies.toml` trades only as units of several shares. Its price is for one unit, and the market value multiplies it by the number of units, which is the shares of the filing divided by that number. A typed price has the currency of the newest statements. A share class with `prices = false` is listed, but the app reads no price for it and takes no typed price. [data-sources.md](data-sources.md#mexican-prices) has the rules and the limits.

Scriptorium makes the files of a Mexican company, and `fg-publish import` brings them in. [data-pipeline.md](data-pipeline.md#data-of-scriptorium) has the steps.

The forms of the files changed with the second source. The rows of facts can have the columns `source` and `cik`, and rows without them are of the SEC, so older files still open. A file of prices can have the columns `currency`, `funds` and `compared`, and a file without `currency` is in US dollars. `compared` is the currency in which the funds of a price agree, if it is not the currency of the price. A file without it has funds that agree in the currency of the price. The batch schema is 4, the rules are version 5, and the local index is version 15. The app builds the index again when its version changes. The database of the user keeps the currency of a typed price, and a price that was typed before is in US dollars.

## Storage

**Decided:**

- **Shared numbers** are Parquet files with zstd compression. The Rust `parquet` crate reads them directly.
- **Filing text** is in separate compressed files. Images are a separate, optional set.
- **Published files never change.** They are split by company, so that a user can get one without the rest, and by filing date, never by period. A new batch adds new files.
- **A batch of a company** has the files `facts` and `lines` (Parquet), and `pages` (a `tar` with one compressed HTML file per document). A batch also has `prices` (Parquet) when there are new prices. That file has all prices of the company, so only the newest one counts. The numbers are small and the pages are large, so the app can get the numbers without the pages.
- **The catalog** lists each file with its size, hash and schema version, and each filing with its source and, for the SEC, its link. A new filing adds a batch to the catalog. When the pipeline improves, the maintainer can renew a company: the catalog then lists one new batch with all its filings, and the old files stay where they are.
- **The same input gives the same bytes.** The files have no date of creation, so anyone can repeat the build and compare the hashes.
- **The local index** is a SQLite database with standardized measures. It stores each number as an integer plus a scale, and next to it the inputs of the number. It can always be rebuilt from the files, and it never syncs.
- **User data** is in its own SQLite database with migrations, because it will sync later. Never mix the two databases.
- **Market-wide screens** will use one shared file with only standardized measures, so that nobody needs the files of every company.
- **No DuckDB in the first version.** Queries stay behind one interface, so that it can be added on the desktop later.

**On the device,** each company has one folder with the published files, unchanged and under the same names. The file `installed.json` lists them and is written last, so a company is there completely or not at all. The app reads a page directly from the `tar` and never unpacks it.

The app calculates a company once, when it arrives, and keeps the result in the index. The index remembers which files, which rules and which version of the app gave its rows. When one of them changes, the app calculates that company again. Before it does, it checks the hash of the files with the numbers. It checks all files when a page cannot be read. A file that changed on the device is removed, and the company offers its download again. A damaged index is deleted and made again, and if the disk refuses it, the index stays in memory until the app closes. Each company has a revision, which is a hash of its files and of the rules. When it changes, an open screen asks for its numbers again. `INDEX_VERSION` in `fg-data` must grow with every change of the tables or of the calculation, and a test asks for it.

A table shows light cells: the value, the unit and whether filings gave another number. When the user checks a number, the app asks the index for that one figure. It has its source, or its formula with all inputs, down to the numbers of the filings. It also has the other values that filings gave for the same number, and notes that the user needs to judge it. In TypeScript, the component for numbers accepts only a figure, or a light cell with the key that leads to its figure.

The index also has each statement of each filing as the company wrote it: its title, its lines in their order, its periods, and the number of every cell with its place in the filing. The lines come from the list that the company publishes with its filing (`crates/fg-core/src/reported.rs`). A line that the company divides, for example sales by product and service, has one row for each part. A line that the document does not use is left out. Each number also lists the other values that later or earlier filings give for the same line and period in the same statement.

The index also has what the market value needs: the prices of the SEC, the share counts of the covers and the splits (`crates/fg-core/src/market.rs`). A price and a share count are multiplied only when both are on the same side of every split. A report uses the first price on the day of its filing or after it, and none when that price came more than 31 days later. A price that the user types is in the database of the user, and the app applies it when it answers. It is of a later day than the newest price of the SEC, and it stops counting when the SEC has a newer one.

The index has the numbers as they are known today. For another day, `fg-data` calculates the company from its files with only the filings that were public on that day.

The forecast needs the numbers of every past day, so it takes longer than a table. The app calculates it when the user opens it for the first time, and keeps the answer in the index with the rows of the company. A forecast that the user checks, and the first number that a filing gave for a quarter, are calculated from the files for that one day.

The answers of the commands for a few small companies are in `apps/client/fixtures/answers`. The tests and the screenshots of the interface use them. A Rust test checks that they are current, and `UPDATE_FIXTURES=1 cargo test -p finance-grimoire` records them again after a wanted change.

**Open:** when to merge old batches.

## Data distribution

**Decided:**

- The first version uses HTTPS. The project's shared data later also travels over BitTorrent. Each user downloads only the data they need, because the project cannot pay for large storage.
- Nothing is served from the maintainer's home over HTTPS.
- With BitTorrent, uploading to other users is opt-in. Before the first download, tell the user that peers can see their IP address and the files they request, and explain how to hide the address.
- The maintainer runs the first permanent BitTorrent seed.

**Proposed:**

- Host the data files on GitHub Releases of a separate public repository, and the signed list on a small static page. Both addresses are in `data/source.toml`. The name of the repository in this file is a proposal too, and the repository does not exist yet. [Publishing](publishing.md) has the steps.
- Keep the transport behind one interface. HTTPS stays available for blocked networks and for users who do not want peers to see their address.
- Use an existing library such as `librqbit`. Do not write a new BitTorrent implementation.
- Add an independent HTTPS mirror, such as the Internet Archive, so that the data survives if the first host stops.
- To hide an address, explain a VPN and support a proxy. Do not suggest Tor, because BitTorrent clients can reveal the real address through it.

## Signing

**Decided:**

- The host is not trusted. The app accepts data only through The Update Framework (TUF), with the Rust crate `tough`. The signed list has the hashes of the catalog files, and the catalog has the hashes of the data files.
- **The main key** only names the publishing key. It stays offline. The maintainer creates it by hand, never through an agent. Its public half ships in the app.
- **The publishing key** signs the list and has a password. The maintainer approves each update after a summary of the changes and the cross-check.
- Tests use throwaway keys. A release build refuses data that is signed with a test key.
- The app refuses a list that is older than the last one it saw. An expired list shows a notice and never blocks data that is already on the device.
- A signature proves who published a file, not that the numbers are right. The links and hashes of the original filings cover that.
- Plugins and code never travel through data distribution.

**How the app checks the list:**

- `FG_TRUSTED_ROOT` names the root file at build time. A release build stops without a root, and with a root that was made for tests. A development build without a root works and cannot download data.
- The app stores the newest root and the last good list in one file, `list/list.json`, and replaces it in one step. A failed or refused update never changes the stored list. If the update brought a new root that does not accept the stored list, the app stops downloads with that list at once.
- A new list has two minutes to arrive. After that, the app says that there is no connection.
- The app checks the stored list again at each start. Without a network it uses that list, also when the list has expired.
- The rules for companies, measures and splits come with the list. The app also has a copy from its own build, for the time before the first list.
- Only one open copy of the app changes the data. A second copy shows the data and says why it cannot get more.
- A build with a test root keeps its data in its own folder. Only such a build reads `FG_TEST_SERVER`, the address of a server on the same device. A development build can use another folder for all its data with `FG_APP_DATA`.

**How the app downloads a company:**

- A company folder has the files of its batches under their published names, and `installed.json`. The app writes that file last and in one step, so a company is visible only when all its files are complete and verified. Until then the old version stays.
- `Downloads` in `crates/fg-updates` is the only owner of this work. It does one job at a time, so a download, an update and a clean-up never meet.
- A file arrives as `<name>.part`. The app goes on from there after a lost connection or a closed app. It checks the size and the hash before it gives the file its name.
- An empty file named `wanted` marks a company that the user asked for. After a restart the app puts it in the queue again.
- The app checks the free space before each file and keeps 200 MB free.
- The catalog lists the batches in use, and the hashes of the good batches that a newer one replaced. The app keeps a replaced batch until the newer one is complete. It removes any other batch at once, because the maintainer withdrew it or a stolen key signed it. A company without a batch after that comes again by itself.
- When another copy of the app closes, the copy that stays open reads the stored list again before it changes anything.

**Proposed:** a signed list is valid for 90 days and the root for three years (`data/publishing.toml`). A shorter time warns people sooner when somebody holds back new lists, but the maintainer must sign more often.

## Filing viewer

The page of a filing is untrusted, even when it is signed. The maintainer tool converts the marked numbers to plain elements and then cleans the page with an allow list. The app serves the page through its own protocol, in a frame with an empty `sandbox` attribute and a policy without scripts or network.

The address of the page ends with the identifier of the number, and a style marks that element. The page is a small part of the filing, so the viewer opens it directly at the number. WebKitGTK sometimes leaves a page blank if it opens far from its start, so the viewer repeats the move after the first paint.

A filing can have 9 MB, and an engine needs seconds to lay it out. The window does not answer during that time. So the app reads the whole page, cuts it into parts of 60 to 120 KB (`crates/fg-data/src/parts.rs`), and shows the part that has the number:

- A cut is after a line of the document, or before a block. A table or a list is never cut, so a part with a long table is larger.
- Nothing is lost. The parts together are the whole page, and `pnpm run check:data` proves it for every filing.
- Links to the parts before and after are at both ends of a part. A link inside the filing, for example in its table of contents, also leads to the right part.
- The published files have whole pages. The cuts are not stored, so a later version can cut in another way.
- The two documents that were read last stay in memory.

The sections of a filing come from its own table of contents (`crates/fg-data/src/sections.rs`), in the words of the company. The app does not guess sections from titles. About one filing in 15 has no table of contents with links, so it opens without a list of sections.

## Export

**Decided:** a table goes to CSV or Excel, and all statements of a company go to one Excel file.

- The core gives the numbers, the interface arranges the sheets and their words, and `crates/fg-export` writes the bytes. The interface passes each number on as the exact text of the core.
- A file has the values without rounding. Excel shows them with a number format. A CSV file has UTF-8 text, a point for decimals and ISO dates.
- An Excel file has a sheet "Sources". It has one row for each number of the tables, with its form, filing date, tag, period, exact value and link to the SEC. A calculated number has its formula, and its inputs have their own rows. A CSV file only names the archive in its last column, SEC EDGAR or CNBV, so use Excel to follow each number.
- An Excel sheet with a statement, the ratios, a forecast or a comparison names the accounting standard below its title, because US GAAP and IFRS numbers are not directly comparable. It is the standard of the newest filing of the company, and the sentence is absent when the app does not know it. A comparison of several standards says which company follows which. A sheet with a statement as reported and a CSV file do not name the standard.
- The file with all statements has three sheets for years and three for quarters. It does not repeat them for the last 12 months.
- Text never becomes a formula. In Excel it is stored as text. In CSV an apostrophe stands before a text that starts with `=`, `+`, `-` or `@`, and before such a part after a `;`, because in many countries that sign divides the cells.
- The app writes only to the place that the user chooses in the dialog of the system.

## Licenses and hosts in the app

The settings show the version, the address of the data source, every host that the app contacts and the licenses of every package that ships.

- `apps/client/vite.licenses.ts` collects the licenses when the interface is built. It reads the crates that are linked into the app for the target system, and the npm packages in `dependencies`. So a package that ships belongs in `dependencies`, and a build tool belongs in `devDependencies`.
- The texts are in a separate file that loads only when the user opens the list.
- A few crates have no license file. The app shows the name of their license and their address.
- The hosts come from `data/source.toml` (`Source::hosts`). The app follows a redirect only to one of them or to a host below one of them, so the sentence cannot differ from what the app does. If GitHub sends downloads to a host with another name, the app needs a new release.

## Packages

**Decided:** an AppImage and a `.deb` for Linux, and an installer for Windows. There is no public release yet.

CI builds the three packages for every pull request and keeps them as files of the workflow for 30 days. They are development builds with the name "Finance Grimoire test". They trust only a small data set that CI signs with keys that exist for one moment, so they cannot read real data, and nobody can use them as a release.

CI then installs the `.deb` and the Windows package, and uses the app as a new user does. The AppImage does only the first steps. `apps/client/tests/app` has this test:

- It controls the real app through the driver of the web view: `WebKitWebDriver` on Linux and `msedgedriver` on Windows. The driver knows the names that a screen reader reads, so a control without a name fails the test.
- It starts with an empty profile, searches, downloads, checks a reported and a calculated number in the filing, exports, sees a forecast, compares companies, and changes the theme and the language. Then the server stops, and the app opens again without a connection.
- It does everything three times: with the pointer, with the keyboard alone, and with text at 200%. It saves pictures of the main screens.

To run it on Linux, install the package `webkit2gtk-driver` and name a new folder for the data:

```sh
cargo run -p fg-publish --example fixture_site -- /tmp/site apps/client/fixtures/companies/{aapl,ba} apps/client/fixtures/histories/nflx
FG_TRUSTED_ROOT=/tmp/site/root.json pnpm --dir apps/client tauri build --debug --no-bundle
pnpm run test:app --app target/debug/finance-grimoire --site /tmp/site --pictures /tmp/pictures
```

`--run pointer`, `--run keyboard` or `--run large-text` does one of the three. A development build saves an exported file in the folder `FG_EXPORT_FOLDER` without a question, because no driver can use the save window of the system.

The bundler of Tauri downloads its own tools for the packages (`linuxdeploy`, the start program of the AppImage, and NSIS) without a lock file. For this reason, packages are built in CI and not on a maintainer machine. **Open:** how to pin these tools before the first public release.

## Data between devices

**Decided:**

- **Synced:** small user data, such as portfolios, investor profile, thesis and settings.
- **On demand:** company data. It can reach terabytes, so it never syncs. A phone asks the user's own desktop or server for what it needs.
- Phones never use BitTorrent.
- Phone access starts on the home network. Later it works from anywhere, as in Ganbaru.

**Proposed:**

- Return finished results or reduced chart points to the phone, not whole files. Keep a small cache of the companies that the user follows. `ChatLiveRead` in Ganbaru is an example of a live read.
- Make sync much simpler than in Ganbaru: one person's devices, with no shared spaces. Do not adopt its sync engine. Evaluate its pairing, transport and chat provider crates for reuse.

**Open:**

- Which Ganbaru crates to reuse, and whether to share or copy them.
- How a phone later reaches the user's desktop from anywhere. The project cannot pay for a server, so check the self-hosted relay and VPN options of Ganbaru first.

## Charts, countries and plugins

**Proposed charts:** Svelte with D3 for scales, layout and interaction. SVG is enough for tens of points per series. Draw dense series on canvas or WebGL, because one SVG element per point is slow. Reduce points to the screen resolution before drawing.

**Proposed country support:** put sources, taxonomies, tax rules, depreciation rules, calendars and currencies in one module per country. The core has no country-specific logic.

**Proposed plugins:** a plugin runs in a separate process with only the permissions that the user grants. Plugins are code, so they never arrive or run automatically through data distribution or sync.
