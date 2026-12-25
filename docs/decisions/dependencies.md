# Dependencies

Each entry says why a direct dependency is here. Check the version, license, maintainers and advisories before you add one. A dependency that ships in the app needs the approval of the maintainer.

Protections that stay on: no install scripts, binary wheels only for Python, and lock files with hashes. npm and Python packages also wait three days before a new version can enter a lock file.

## In the app

| Package | License | Reason |
| --- | --- | --- |
| `tauri`, `tauri-build`, `@tauri-apps/api` | MIT or Apache-2.0 | Desktop shell. The version follows Ganbaru, so both apps get the same fixes. |
| `svelte` | MIT | Interface |
| `tailwindcss` | MIT | Layout classes over our own tokens. It leaves only CSS in the app. |
| `@fontsource-variable/source-sans-3` | OFL-1.1 | The font of the interface, included so that the app never asks the network for it. Its digits have equal width. |
| `@floating-ui/dom` | MIT | Keeps menus and notes inside the window. CSS cannot do it yet in the oldest WebKitGTK that we support. |
| `d3-scale`, `d3-shape` | ISC | Round numbers for the axes, and the paths of lines and areas. Svelte draws them. `d3-scale` brings the small packages `d3-array`, `d3-interpolate`, `d3-format`, `d3-time` and `d3-time-format` of the same project. |
| `@lucide/svelte` | ISC | Icons. Only the ones that we import are in the app. |
| `serde`, `serde_json`, `thiserror` | MIT or Apache-2.0 | Typed data files and errors |
| `parquet` | Apache-2.0 | Reads the shared numbers. Only its `zstd` part is on, without Arrow. |
| `zstd` | MIT | Reads and writes the compressed pages of filings |
| `sha2` | MIT or Apache-2.0 | Hashes of the published files, from the RustCrypto project. `sqlx` already brings the package. |
| `tough` | MIT or Apache-2.0 | Signs and checks the list of data with The Update Framework. It comes from the maintainers of Bottlerocket at AWS. Its own HTTP part is off, so every request of the app goes through one client. |
| `reqwest`, `url` | MIT or Apache-2.0 | Downloads over HTTPS with `rustls` and the certificates of the operating system. HTTP/2, cookies, proxies of the system and automatic decompression are off. |
| `tokio` | MIT | The asynchronous runtime that Tauri, `sqlx`, `tough` and `reqwest` share |
| `futures-core` | MIT or Apache-2.0 | The type of a stream of bytes that `tough` expects from our network part. It has no code of its own, and `tokio` and `reqwest` already bring it. |
| `tar` | MIT or Apache-2.0 | Joins the pages of a batch in one file, and opens it on the device. The headers have no dates and no owners, so the same pages give the same bytes. The support for extended attributes is off. |
| `rustix` | Apache-2.0 or MIT | Asks Linux for the free space before a download, and hides the password in the terminal of the maintainer. The standard library can do neither. Other packages already bring it. |
| `rust_decimal` | MIT | Exact numbers. It refuses a value that it cannot hold, so nothing is rounded. |
| `jiff` | Unlicense or MIT | Dates without time zones, and the moment when a list expires |
| `libm` | MIT | Logarithms and powers of the forecasts, written in Rust. The ones of the standard library can differ between operating systems. Other packages already bring it. |
| `toml` | MIT or Apache-2.0 | Reads the lists of companies, measures and splits, and the addresses of the data. People edit these files by hand, and TOML allows comments. |
| `sqlx` | MIT or Apache-2.0 | The databases on the device, with SQLite included. Only the SQLite part is compiled. Every schema change is a numbered migration. |
| `tauri-plugin-opener` | MIT or Apache-2.0 | Opens a filing at the SEC in the browser of the user. Only the Rust side is used, with a list of allowed hosts. |
| `tauri-plugin-dialog` | MIT or Apache-2.0 | The dialog of the system that asks where to save a file. Only the Rust side is used, so a page cannot open it. It brings `rfd` and `tauri-plugin-fs`, whose commands stay without permission. The version is the newest one for our Tauri. |
| `csv` | Unlicense or MIT | Writes the quotes and lines of CSV files by the rules |
| `rust_xlsxwriter` | MIT or Apache-2.0 | Writes Excel files with real numbers, formats and links. It only writes, so it never opens a file of somebody else. |

## Maintainer tool, never shipped

| Package | License | Reason |
| --- | --- | --- |
| `ammonia` | MIT or Apache-2.0 | Cleans the pages of filings with an allow list, on the HTML parser of the Servo project |
| `pkcs8` | Apache-2.0 or MIT | Encrypts the keys that sign the list, with scrypt and AES-256, from the RustCrypto project |
| `aws-lc-rs` | ISC and Apache-2.0 | Makes the keys. `tough` and `rustls` already use it. |

## Development only

| Package | License | Reason |
| --- | --- | --- |
| `vite`, `@sveltejs/vite-plugin-svelte`, `@tailwindcss/vite`, `@tauri-apps/cli` | MIT, Apache-2.0 | Build tools of the parts above |
| `typescript`, `svelte-check`, `@types/node`, `@types/d3-scale`, `@types/d3-shape` | Apache-2.0, MIT | Type checks |
| `eslint`, `@eslint/js`, `typescript-eslint`, `eslint-plugin-svelte`, `globals`, `prettier`, `prettier-plugin-svelte` | MIT | Lint and format |
| `vitest`, `jsdom`, `@playwright/test` (Apache-2.0), `axe-core` (MPL-2.0) | MIT | Tests, screenshots and accessibility checks |
| `calamine`, `zip` | MIT | Read the Excel files back in the tests. `rust_xlsxwriter` already brings `zip`. |

## Data pipeline, never shipped

| Package | License | Reason |
| --- | --- | --- |
| `arelle-release` | Apache-2.0 | Reads XBRL and inline XBRL. It is certified by XBRL International, so we do not write a parser. |
| `lxml` | BSD-3-Clause | Reads the HTML of older filings |
| `pyarrow` | Apache-2.0 | Writes Parquet with exact decimals |
| `pytest`, `ruff`, `mypy`, `lxml-stubs` | MIT, Apache-2.0 | Tests, style and types |
| `statsmodels` | BSD-3-Clause | Makes the results that the tests of the forecasts compare with |
