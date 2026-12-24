# Finance Grimoire

Finance Grimoire helps people access, export, visualize, analyze and chat with clean financial data from public companies. It starts with the United States and Mexico and later expands to all countries. It is a free, open-source (AGPL 3.0), local-first app for Linux, Windows, macOS, Android and iOS.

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

**Intended capabilities.** None of these exist yet:

- **Statements:** income statement, balance sheet and cash flow across periods and companies, with charts, tables and export.
- **Forecasts:** several methods, compared by measured error, for the statements and their main drivers.
- **Ratios:** activity, liquidity, profitability, debt and valuation ratios, plus degree of operating, financial and total leverage (DOL, DFL, DTL).
- **Market analysis:** prices, returns, risk-free rate, variance, beta, R-squared, Sharpe, Treynor and Jensen's alpha.
- **Portfolios and strategies:** optimization, buy and sell signals, and backtests against a benchmark and buy and hold.
- **Investor profile:** goals, horizon, risk tolerance and thesis shape the analysis.
- **Project evaluation:** depreciation and amortization, net present value (NPV), internal rate of return (IRR), profitability index (PI), scenarios and sensitivity analysis.
- **Econometrics:** macroeconomic series and statistical models that relate them to companies and portfolios.
- **Chat and plugins:** agents that discuss the user's data and build custom analyses.

## Product principles

**Decided:**

- No account, ads, subscription or payment. The project does not sell anything.
- User data stays on the user's devices and syncs directly between them.
- Free sources and methods come first. A paid API or service is always optional, and the user turns it on.
- Tax and depreciation rules follow the real law of each country. Do not apply one generic method everywhere.
- The app proposes scenarios from evidence. It never invents optimistic or pessimistic numbers without support.

**Proposed rules for correct results:**

- **Traceability:** every number links to its original filing, tag, period and unit. The user can always open the source.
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
| SEC EDGAR | US filings and XBRL facts | Free API and nightly bulk files, no key, at most 10 requests per second, declared user agent | The SEC FAQ says that filings are free to reuse. Known from search summaries, so read the page before release. |
| CNBV | Mexican filings in XBRL | Public viewer, no documented API | **Open:** no reuse terms found |
| BMV | Mexican filings and prices | Do not use | Its legal notice forbids copying, parsing and reproduction without written permission |
| BIVA | Mexican filings | Not checked | **Open** |
| Banco de México | Rates, inflation, exchange rates | Free API with a user token | Allowed if the source and its web address are cited |
| INEGI | Mexican national statistics | Free API | Allowed with credit to INEGI. Known from search summaries. |
| FRED | US and world macroeconomic series | Free API with a key | Its API terms appear to forbid caching and redistribution. Prefer the original publisher of each series. |
| Share prices | Daily prices and volume | **Open** | **Open:** no source with confirmed redistribution rights |

Rules:

- Only data with confirmed redistribution rights enters the shared network. For any other source, each user's device downloads its own copy under the terms of that source.
- Respect rate limits and access terms. Do not bypass a block, login or captcha.
- Never turn off TLS verification. The CNBV server omits its intermediate certificate, so supply that certificate and keep the check on.
- Do not put personal contact details in requests. Where a source requires a contact, use the project contact from configuration.

## Architecture

**Decided:**

- One multi-platform app built with Tauri v2, Rust and Svelte 5, similar to [Ganbaru](https://github.com/opengrimoire/ganbaru). Check how Ganbaru solves a problem before you design a new solution.
- Shared data travels over BitTorrent. Each user downloads only the data they need, because the project cannot pay for large storage.
- AI uses the official command-line tools of the providers, with the user's own subscription, on the user's computer. It is opt-in.
- The first release covers a limited set of companies.

**Proposed languages, by where the code runs:**

- **App core: Rust.** It covers parsing, storage, ratios, valuation, portfolios and common statistics. It is the only option here that runs well on every target device.
- **Data pipeline: Python is allowed.** It runs on maintainer machines, not on user devices. XBRL processing uses Arelle (Apache 2.0) instead of a new parser. OCR is only for documents without structured data.
- **R and Python as references.** Tests compare Rust results with established R and Python packages.
- **R and Python as plugins.** Desktop users can run them for advanced models. The core never needs them.
- **C only through existing libraries** with maintained Rust bindings.

Rust has strong linear algebra and optimization crates, but its econometrics crates are young. Do not depend on one without checking its results, maintainers and use.

**Proposed charts:** Svelte with D3 for scales, layout and interaction. Draw dense series on canvas or WebGL, because one SVG element per point is slow. Reduce points to the screen resolution before drawing.

**Proposed data distribution:**

- Publish immutable, versioned files, split so that a user can get one company without the rest.
- Sign a manifest that lists the current files and their hashes. The app rejects data that does not match.
- Use an existing library such as `librqbit`. Do not write a new BitTorrent implementation.
- Keep the transport behind an interface, with plain HTTPS as an alternative for blocked networks and unsupported platforms.
- Uploading to other users is opt-in. Peers can see an IP address and the files it requests, so tell the user first.

**Proposed country support:** put sources, taxonomies, tax rules, depreciation rules, calendars and currencies in one module per country. The core has no country-specific logic.

**Proposed plugins:** a plugin runs in a separate process with only the permissions that the user grants. Plugins are code, so they never arrive or run automatically through data distribution or sync.

**Open:**

- Local storage and query engines for company data.
- What to reuse from Ganbaru, and how.
- Platform order, including how data reaches iOS.
- Who builds, signs and permanently seeds the data.
- Whether the app gives personalized recommendations or only analysis.
- Interface languages at launch.

## Existing content

Everything except `LICENSE`, `.gitignore`, `AGENTS.md` and `goal/` is legacy school and university work. It shows the direction of the project, and the README is the best summary.

- Treat the repository as new. Do not extend, fix or import legacy code.
- Do not use the names OpenFinancialData, SOLARIS or VEGA.
- Do not delete legacy content until the maintainer asks.
- Legacy methods are examples, not specifications. For instance, they pick forecasts by error on known data and drop companies with short histories.

`goal/` holds local planning notes and is ignored by Git.

## Working rules

- The maintainer's first language is not English. Ask when a request is unclear or has more than one relevant meaning.
- Challenge a technical choice when you see a better option, and explain why. Check current sources, because libraries and data terms change.
- Work on `dev`. Do not push directly to `main` unless the maintainer asks.
- Write documentation in simplified technical English: short sentences, active voice and one idea per sentence.
- Use sentence case. Do not hard-wrap paragraphs. Do not use em dashes or double dashes in prose.
- Add build, test and check commands to this file when they exist.
