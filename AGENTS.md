# Finance Grimoire

Finance Grimoire helps people access, export, visualize, analyze and chat with clean financial data from public companies. It starts with the United States and Mexico and later expands to all countries. It is a free, open-source (AGPL 3.0), local-first app, centered on the desktop.

The project is at the design stage. No app code exists yet.

## How to read this file

Every architecture statement has one of these labels:

- **Decided:** the maintainer chose it. Do not change it without asking.
- **Proposed:** the current recommendation. The maintainer can still reject it, so confirm it before you build something that is hard to undo.
- **Open:** no choice exists. Ask before you assume one.

Update the label when a decision changes. Keep this file short: it holds durable context, not detailed designs.

## Purpose

Financial statements of public companies are open, but they are hard to use. Programmatic access is technical, and in Mexico the data sits behind an XBRL viewer. Most people pay a third party, trust numbers they cannot check, or invest on intuition.

The app serves two groups with the same tool:

- **The average person** uses it without friction and learns by doing. The interface explains each concept where it appears.
- **The professional investor** gets depth, speed, full data access and custom plugins.

Good data does not replace judgment. The app helps users build and test their own investment thesis.

## Scope

**Decided order:**

1. Investment analysis of public companies and portfolios.
2. Later: accounting for people and private companies. This data is more sensitive and has more variables.

**Decided first version:** about 20 US companies with statements, ratios, one forecast, charts and export. The ratios include valuation ratios, which need share prices.

**Intended capabilities.** None of these exist yet:

- **Statements:** income statement, balance sheet and cash flow across periods and companies, with charts, tables and export.
- **Forecasts:** several methods, compared by measured error, for the statements and their main drivers.
- **Ratios:** activity, liquidity, profitability, debt and valuation ratios, plus degree of operating, financial and total leverage (DOL, DFL, DTL).
- **Market analysis:** prices, returns, risk-free rate, variance, beta, R-squared, Sharpe, Treynor and Jensen's alpha.
- **Portfolios and strategies:** optimization, buy and sell signals from rules that the user chooses, and backtests against a benchmark and buy and hold.
- **Investor profile:** goals, horizon, risk tolerance and thesis. The app uses them for context, questions and warnings, and reminds the user of them regularly.
- **Project evaluation:** depreciation and amortization, net present value (NPV), internal rate of return (IRR), profitability index (PI), scenarios and sensitivity analysis.
- **Econometrics:** macroeconomic series and statistical models that relate them to companies and portfolios.
- **Chat and plugins:** agents that discuss the user's data and build custom analyses.
- **Retirement:** projections after fees and inflation, for example for Mexican Afore accounts. This is for later and is not a priority.

## Product principles

**Decided:**

- No account, ads, subscription or payment. The project does not sell anything.
- User data stays on the user's devices and syncs directly between them.
- Free sources and methods come first. A paid API or service is always optional, and the user turns it on.
- Tax and depreciation rules follow the real law of each country. Do not apply one generic method everywhere.
- The app proposes scenarios from evidence. It never invents optimistic or pessimistic numbers without support.
- The app gives data, transparent algorithms and explanations of how they work. It never gives investment advice, and no text may sound like advice.
- A signal is the output of a rule that the user chose. Name the rule, and never present its output as a recommendation.
- Chat regularly reminds users to judge agent answers for themselves.
- The interface starts in English and Spanish. More languages come later, as in Ganbaru.
- Every number can be checked at any moment. In one step, the user goes from the number to the exact place in the original filing.
- The interface has a place for every intended capability from the start. A capability that does not exist yet is visible but disabled, with a short work in progress note.

**Proposed:** the app teaches with quotes from investors and theory. Check each quote in its original source, because many popular quotes are misattributed.

**Proposed rules for correct results:**

- **Traceability:** store the filing, tag, period, unit and position in the document for every number. A calculated number shows its formula and links to each input.
- **Raw first:** keep the original filing unchanged. Normalized data is derived from it and can be rebuilt.
- **Known at the time:** store the filing date and every restatement. A backtest uses only what was public on each date.
- **No survivorship bias:** keep delisted companies and past index members. Report every company that an analysis excludes, and why.
- **Honest forecasts:** choose a method by its error on data it did not see, and compare it with a naive forecast. Show uncertainty, not one line.
- **Supported scenarios:** derive them from the company's history, its peers and macroeconomic series. Show the basis of each assumption.
- **Accounting standards:** US GAAP and IFRS figures are not directly comparable. Record the standard and warn when a comparison mixes them.
- **Missing data:** show it as missing. Never fill it silently.
- **Money:** store exact decimals with an explicit currency and unit. Floating point is only for statistics.

## Data sources

Data that is public to read is not always free to redistribute. Read the current terms of a source before you add it, and record the result here.

| Source | Content | Access | Redistribution |
| --- | --- | --- | --- |
| SEC EDGAR | US filings and XBRL facts | Free API and nightly bulk files, no key, at most 10 requests per second, declared user agent | Allowed. The [SEC site policy](https://www.sec.gov/about/privacy-information) says that information on sec.gov is public and can be copied and distributed without permission. Cite the SEC. |
| CNBV | Mexican filings in XBRL | The [public query portal](https://stivconsultasexternas.cnbv.gob.mx/) lists filings and serves XBRL files without a login. No documented API. Tested with one filing in December 2026, so the depth of its history is unknown. | See [Mexican filings](#mexican-filings) |
| BMV | Mexican filings and prices | Do not use. CNBV has the filings. | Its legal notice forbids copying, parsing and reproduction without written permission |
| BIVA | Mexican filings | Not checked | **Open** |
| Banco de México | Rates, inflation, exchange rates | Free API with a user token | Allowed if the source and its web address are cited |
| INEGI | Mexican national statistics | Free API | Allowed with credit to INEGI. Known from search summaries. |
| FRED | US and world macroeconomic series | Free API with a key | Its API terms appear to forbid caching and redistribution. Prefer the original publisher of each series. |
| Share prices | Daily prices and volume | **Decided for now:** each user's device downloads its own copy. **Open:** which providers. See [Share prices](#share-prices). | Private providers do not allow it. Prices inside SEC files can be shared. The long-term goal is to depend less on third parties. |

Rules:

- Shared data needs a recorded legal basis: a license, the terms of the source or the law, plus any remaining risk. Without one, each user's device downloads its own copy under the terms of that source.
- Collect each filing once and share the result, so that users do not load public servers.
- **Proposed:** keep price providers behind one interface, so that the app does not depend on a single provider.
- Respect rate limits and access terms. Do not bypass a block, login or captcha.
- Never turn off TLS verification. The CNBV server omits its intermediate certificate, so supply that certificate and keep the check on.
- Do not put personal contact details in requests. Where a source requires a contact, such as the SEC, use the project contact from configuration. **Decided:** the contact is `contact@opengrimoire.org`.

### Mexican filings

**Decided:** the project extracts these filings from the CNBV and shares them with users. This includes the numbers and the text that the company wrote. Images are a separate, optional download. In one tested filing of 14.7 MB, images were 73% of the size, and the rest compressed to about 0.4 MB.

**Proposed:**

- Keep all text that has content. Drop only empty fields and visual formatting. Do not guess which text is useless.
- Show the filing inside the app and highlight the number there. The CNBV page of a filing opens from a plain link, but it only offers a zip file with raw XBRL.
- Store the CNBV link and the hash of the original file, so that anyone can compare the shared copy with the original.

This is a reading of the [laws](https://www.diputados.gob.mx/LeyesBiblio/index.htm) in force in December 2026, not legal advice:

- **In favor:** the protection of a database does not extend to its data (Ley Federal del Derecho de Autor, article 107). The securities registry is public, and issuers must publish their reports (Ley del Mercado de Valores, articles 70 and 104).
- **Remaining risk:** whoever makes a non-original database has exclusive use of it for 5 years (Ley Federal del Derecho de Autor, article 108). Text and images can have their own copyright, so they have less legal support than the numbers. The project has not found reuse terms for the CNBV portal.

### Share prices

**Proposed:** use three layers, so that a user without any account still gets prices.

1. **Public prices from the SEC,** collected and shared by the project. They are enough for valuation ratios and long-term charts.
2. **Complete daily prices** from a private provider, with the user's own free key. This is optional.
3. **The user's own source,** as a file, a typed price or a plugin.

Two SEC data sets contain real closing prices of US companies. Tested in December 2026 with the current S&P 500 members:

- **[Fails-to-deliver data](https://www.sec.gov/data-research/sec-markets-data/fails-deliver-data):** each row has the closing price of the previous trading day. The files go back to 2004. In the last 10 years they had a price for 41% of the trading days on average, and for 99% of the months. All 1,529 IBM prices matched Alpha Vantage. New files arrive 2 to 4 weeks late.
- **[Form 13F data](https://www.sec.gov/data-research/sec-markets-data/form-13f-data-sets):** funds report the value and number of their shares, so value divided by shares gives the price at the end of the quarter. The median gave a price for 495 of 503 companies in one quarter. It matched the fails-to-deliver price in all 119 companies that had both.

These prices are not adjusted for splits, and they have no volume, highs or lows. They do not support daily returns or backtests. The SEC does not guarantee that they match other sources.

Private providers, with terms and plans read in December 2026:

- **Alpaca:** the best candidate for daily history. The free plan has data since 2016, 200 requests per minute and up to 10,000 daily prices per request. Not tested, because it needs an account. Personal, non-commercial use only.
- **Massive (formerly Polygon):** the free plan has 2 years of history and 5 requests per minute. One request returns the whole US market for one day. Its personal license allows storage and any software, but the user must delete the data when the license ends.
- **Alpha Vantage:** the free plan allows 25 requests per day. One request returns the full weekly or monthly history of one company, but only the latest 100 days of daily prices. Personal, non-commercial use only, which excludes people who work for advisors, banks, brokers or insurers.
- **EODHD:** the free plan gives 20 calls per day and 1 year of history. Non-professionals can store the data, but the terms are unclear about apps that display it.
- **Do not use:** Tiingo (its free plan forbids storage), Twelve Data (its free plan forbids display) and Yahoo.
- **Why not Yahoo:** packages such as `quantmod` and `yfinance` can download its prices, but its terms forbid automated collection without permission. Yahoo has no official API, and it changes or blocks the access without notice.

Do not calculate a valuation ratio from a price that is adjusted for dividends. Use the real closing price, with share counts or earnings per share on the same split basis.

## Architecture

**Decided:**

- One multi-platform app built with Tauri v2, Rust and Svelte 5, similar to [Ganbaru](https://github.com/opengrimoire/ganbaru). Check how Ganbaru solves a problem before you design a new solution.
- The desktop is the main platform. The order is Linux and Windows, then Android. Apple platforms have no date.
- Shared data travels over BitTorrent. Each user downloads only the data they need, because the project cannot pay for large storage.
- Uploading to other users is opt-in. Before the first download, tell the user that peers can see their IP address and the files they request, and explain how to hide the address.
- The maintainer runs the first permanent seed.
- AI uses the official command-line tools of the providers, with the user's own subscription, on the user's computer. It is opt-in.

**Decided data between devices:**

- **Synced:** small user data, such as portfolios, investor profile, thesis and settings.
- **On demand:** company data. It can reach terabytes, so it never syncs. A phone asks the user's own desktop or server for what it needs.
- Phones never use BitTorrent.
- Phone access starts on the home network. Later it works from anywhere, as in Ganbaru.

**Proposed data between devices:**

- Return finished results or reduced chart points to the phone, not whole files. Keep a small cache of the companies that the user follows. `ChatLiveRead` in Ganbaru is an example of a live read.
- Make sync much simpler than in Ganbaru: one person's devices, with no shared spaces. Do not adopt its sync engine. Evaluate its pairing, transport and chat provider crates for reuse.

**Decided econometrics:** all models are built into the app. The user never installs R, Python or anything else to run them.

**Decided languages for now, by where the code runs:**

- **App core: Rust.** It covers parsing, storage, ratios, valuation, portfolios, common statistics and the main forecasts. It is the only option here that runs well on every target device.
- **Advanced econometrics: R inside the app.** [webR](https://github.com/r-wasm/webr) is R compiled to WebAssembly, so the app can ship it with fixed package versions. It must first pass the checks below.
- **Data pipeline: Python is allowed.** It runs on maintainer machines, not on user devices. XBRL processing uses Arelle (Apache 2.0) instead of a new parser. OCR is only for documents without structured data.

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

**Proposed charts:** Svelte with D3 for scales, layout and interaction. Draw dense series on canvas or WebGL, because one SVG element per point is slow. Reduce points to the screen resolution before drawing.

**Proposed data distribution:**

- Publish immutable, versioned files, split so that a user can get one company without the rest.
- Sign a manifest that lists the current files and their hashes. The app rejects data that does not match.
- Use an existing library such as `librqbit`. Do not write a new BitTorrent implementation.
- Keep the transport behind an interface, with plain HTTPS as an alternative. HTTPS serves blocked networks and users who do not want peers to see their address.
- Add an independent HTTPS mirror, such as the Internet Archive, so that the data survives if the first seed stops.
- To hide an address, explain a VPN and support a proxy. Do not suggest Tor, because BitTorrent clients can reveal the real address through it.

**Proposed country support:** put sources, taxonomies, tax rules, depreciation rules, calendars and currencies in one module per country. The core has no country-specific logic.

**Proposed plugins:** a plugin runs in a separate process with only the permissions that the user grants. Plugins are code, so they never arrive or run automatically through data distribution or sync.

**Open:**

- Local storage and query engines for company data.
- Which Ganbaru crates to reuse, and whether to share or copy them.
- How a phone later reaches the user's desktop from anywhere. The project cannot pay for a server, so check the self-hosted relay and VPN options of Ganbaru first.
- Who builds and signs the shared data, and where the signing key lives.

## Earlier work

The repository started as school and university work. That code is only in the Git history, without its images and data. Commit `3d03a22` is the last one that has it. It is not part of the app.

- Do not extend, fix or import legacy code.
- Do not use the names OpenFinancialData, SOLARIS or VEGA.
- Legacy methods are examples, not specifications. For instance, they pick forecasts by error on known data and drop companies with short histories.
- Do not commit datasets, generated images or other large files. Old ones made each clone 837 MB, so the history was rewritten once in December 2026 to remove them.

`goal/` holds local planning notes and is ignored by Git.

## Working rules

- The maintainer's first language is not English. Ask when a request is unclear or has more than one relevant meaning.
- Challenge a technical choice when you see a better option, and explain why. Check current sources, because libraries and data terms change.
- Work on `dev`. Do not push directly to `main` unless the maintainer asks.
- Write documentation in simplified technical English: short sentences, active voice and one idea per sentence.
- Use sentence case. Do not hard-wrap paragraphs. Do not use em dashes or double dashes in prose.
- Add build, test and check commands to this file when they exist.
