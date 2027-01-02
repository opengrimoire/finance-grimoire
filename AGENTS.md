# Finance Grimoire

Finance Grimoire helps people access, export, visualize, analyze and chat with clean financial data from public companies. It starts with the United States and Mexico and later expands to all countries. It is a free, open-source (AGPL 3.0), local-first app, centered on the desktop.

The first version works from the source on Linux and Windows, with 20 companies of the United States. It has no public release and no public data yet.

## How to read this file

Every product and architecture statement, here and in `docs/`, has one of these labels:

- **Decided:** the maintainer chose it. Do not change it without asking.
- **Proposed:** the current recommendation. The maintainer can still reject it, so confirm it before you build something that is hard to undo.
- **Open:** no choice exists. Ask before you assume one.

Update the label when a decision changes. Keep this file short: it holds durable context and a map of the docs, not detailed designs.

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

**Decided first version, built:** 20 US companies with statements, ratios, one forecast, charts, comparison and export. The ratios include valuation ratios, which need share prices.

**Proposed, built and not published:** the app also reads the data that Scriptorium extracts for 10 Mexican companies. They have statements, a forecast and the ratios that need no share price. They follow IFRS, and the app says so. The app can calculate month-end prices of their shares from the holdings that funds report to the SEC, and it takes a typed price. In a trial with the reports of funds from 2019 to 2026, they have valuation ratios for those years. Before 2019, valuation ratios need a typed price.

**Intended capabilities.** The first version has the statements, a revenue forecast, and all the ratios of the third point. The other points do not exist yet:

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

## Scriptorium

[Scriptorium](https://github.com/opengrimoire/scriptorium) is a separate public repository (Apache 2.0) that collects public data for all Open Grimoire projects. Its `AGENTS.md` has its direction and its rules for sources.

**Decided:**

- The collection of data from official sources moves there, starting with Mexico. Do not add new collection work to this repository.
- The maintainer controls each collection by hand and sees what is saved, missing or expected next. An agent never sends a request to a source unless the maintainer asks for it, and never deletes a downloaded original without confirmation.
- Users of this app choose only the regions they want.

**Proposed:**

- Scriptorium gives checked data. This app gives it meaning: standardized measures, ratios, valuation, forecasts and explanations.
- `pipeline/` stays here for the United States until the design of Scriptorium works with Mexico. Then it moves.

Scriptorium collects the reports of the CNBV and writes files that this app reads. [docs/data-pipeline.md](docs/data-pipeline.md) describes how the maintainer brings them in, and how `pipeline/` makes the data of the United States. **Proposed:** this project signs the Mexican files with its own publishing key and list, and publishes them beside the data of the United States. Scriptorium publishes its own files apart. This repository is AGPL and Scriptorium is Apache, so the maintainer approves each part of the code that moves.

## Docs

| File | Content |
| --- | --- |
| [docs/data-sources.md](docs/data-sources.md) | Sources, legal basis, Mexican filings and share prices |
| [docs/architecture.md](docs/architecture.md) | Parts, languages, sources and accounting standards, storage, data distribution, signing and devices |
| [docs/data-pipeline.md](docs/data-pipeline.md) | How a maintainer builds, checks and renews the shared data |
| [docs/publishing.md](docs/publishing.md) | How the maintainer makes the keys, signs and uploads the data, and undoes a mistake |
| [docs/measures.md](docs/measures.md) | How the app calculates each measure and ratio, and the source of each definition |
| [docs/forecast.md](docs/forecast.md) | The methods of the forecast, their test in the past and the range |
| [docs/ui.md](docs/ui.md) | Interface rules |
| [docs/decisions/dependencies.md](docs/decisions/dependencies.md) | Why each dependency is here |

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
- Work in short-lived topic branches from `dev`, with neutral names such as `feat/first-version`. Open pull requests into `dev`. Do not push directly to `dev` or `main`. Merge your own pull request into `dev` when the work is done and the checks pass. Merge into `main` only when the maintainer asks.
- Write documentation in simplified technical English: short sentences, active voice and one idea per sentence.
- Use sentence case. Do not hard-wrap paragraphs. Do not use em dashes or double dashes in prose.
- Add build, test and check commands to this file when they exist.

## Commands

You need Node, Rust, `uv`, `cargo-audit` and the [system libraries of Tauri](https://v2.tauri.app/start/prerequisites/). `shots:app` also needs `xvfb` and `ffmpeg`. Run `pnpm install` and `pnpm run setup` once. The setup installs the Python packages, a browser for tests and a Git hook that checks commit messages.

| Command | What it does |
| --- | --- |
| `pnpm run app` | Starts the app for development |
| `pnpm run validate` | Runs every check: format, repository rules, lint, types, tests, builds, licenses and audits |
| `pnpm run format` | Formats Rust, TypeScript, Svelte and Python |
| `pnpm run test` | Runs all tests. `test:rust`, `test:web`, `test:browser` and `test:pipeline` run one part. |
| `pnpm run data:build` | Downloads new filings, checks the numbers and writes the files to publish. See [docs/data-pipeline.md](docs/data-pipeline.md). |
| `pnpm run data:rehearse` | Signs the published files with keys for tests and serves them on this device like GitHub does. With `--app`, it also starts the app. See [docs/publishing.md](docs/publishing.md). |
| `pnpm run check:data` | Runs the tests that need the original filings or the published files. It downloads missing filings. It is not part of `validate`. |
| `pnpm run shots` | Saves screenshots of the interface with fixture data, by screen, width, theme and language, in `~/.cache/finance-grimoire/shots` |
| `pnpm run shots:app` | Saves one screenshot of the real app on a virtual display |
| `pnpm run test:app` | Uses a built app as a new user does, from an empty profile to work without a connection. See "Packages" in [docs/architecture.md](docs/architecture.md). |
| `pnpm run check:rules` | Finds colors outside the token file, native controls, texts outside the catalogs and wrong commit messages |
| `pnpm run check:root` | Checks that a release build stops without a trusted root and with a root for tests |

`validate` needs only small fixtures, so it also runs in CI. Put an exception to an audit in `.cargo/audit.toml` with its date and reason. An advisory with a fix that can be installed is never ignored.
