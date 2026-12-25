# Finance Grimoire

Finance Grimoire shows the financial statements of public companies, calculates with them, and lets you check every number in the original filing. It is a free and open-source desktop app for Linux and Windows, in English and Spanish.

It has no account, ads, subscription or payment. Your data stays on your device.

## What it does

The first companies are 20 large companies of the United States, such as Apple, Coca-Cola, Boeing and Exxon Mobil, with about ten years of annual and quarterly reports.

- **Statements:** income statement, balance sheet and cash flow, by year or by quarter. You see them in one standard form or as the company reported them.
- **Every number has a source:** click a number to see it marked in the original filing. A calculated number shows its formula, and each part leads to its own filing.
- **Ratios and valuation:** liquidity, activity, profitability, debt and leverage, and ratios such as price to earnings. The app shows the date and the source of each price, and you can type your own price.
- **Forecast:** the revenue of the next four quarters with four simple methods. The app tests each method in the past, shows how much it missed, and shows a range instead of one line.
- **Charts and comparison:** put any line in a chart, and compare up to five companies.
- **Export:** CSV and Excel files, with the source of each number.
- **Explanations:** names with a dotted line explain what they mean, how the app calculates them, and what can mislead.
- **Without a connection:** the companies that you downloaded stay on your device.

A missing number stays missing, with its reason. The app never fills a gap silently.

Finance Grimoire gives data and explains methods. It does not give investment advice.

## Install

There are no installers to download yet. Build the app from the source, as the next section explains.

## Build

You need:

- Node, in the version of `.node-version`, and [pnpm](https://pnpm.io/installation)
- [Rust](https://rustup.rs/), and the [system libraries of Tauri](https://v2.tauri.app/start/prerequisites/)
- [uv](https://docs.astral.sh/uv/) for the data tools in Python

Prepare the repository once:

```sh
pnpm install
pnpm run setup
```

To look at the interface in a browser, with a small set of data that is in the repository:

```sh
pnpm --dir apps/client exec vite dev --mode fixtures
```

Then open <http://localhost:1430>.

To use the app itself, first make the data. The app does not have a public address for its data yet, so these commands build it from the filings of the SEC and serve it on your own device:

```sh
pnpm run data:build ko nflx       # names of the companies, or none for all of them
pnpm run data:rehearse --app      # serves the data and starts the app
```

All 20 companies need several gigabytes and some hours the first time. [docs/data-pipeline.md](docs/data-pipeline.md) explains each step. The SEC asks automated clients for a contact address, so put your own in `pipeline/pipeline.toml` before you download.

## Where the data comes from

| Data | Source |
| --- | --- |
| Statements | The original annual and quarterly reports (10-K and 10-Q) that companies file at the [SEC](https://www.sec.gov/search-filings) |
| Share prices | Closing prices inside two public data sets of the SEC: failed deliveries and the holdings of funds. They do not cover every day. |

Before publication, the numbers are compared with those that the SEC reads from the same filings. [docs/data-sources.md](docs/data-sources.md) has the details and the legal basis, [docs/measures.md](docs/measures.md) has every definition, and [docs/forecast.md](docs/forecast.md) has the methods of the forecast.

The SEC does not endorse this project, and the data can have errors. Check a number in its filing before you depend on it.

## License

[AGPL 3.0](LICENSE)
