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
| `@lucide/svelte` | ISC | Icons. Only the ones that we import are in the app. |
| `serde`, `serde_json`, `thiserror` | MIT or Apache-2.0 | Typed data files and errors |
| `parquet` | Apache-2.0 | Reads the shared numbers. Only its `zstd` part is on, without Arrow. |
| `zstd` | MIT | Reads and writes the compressed pages of filings |
| `sha2` | MIT or Apache-2.0 | Hashes of the published files, from the RustCrypto project. `sqlx` already brings the package. |
| `rust_decimal` | MIT | Exact numbers. It refuses a value that it cannot hold, so nothing is rounded. |
| `jiff` | Unlicense or MIT | Dates without time zones |
| `toml` | MIT or Apache-2.0 | Reads the lists of companies, measures and splits. People edit these files by hand, and TOML allows comments. |
| `sqlx` | MIT or Apache-2.0 | The databases on the device, with SQLite included. Only the SQLite part is compiled. Every schema change is a numbered migration. |
| `tauri-plugin-opener` | MIT or Apache-2.0 | Opens a filing at the SEC in the browser of the user. Only the Rust side is used, with a list of allowed hosts. |

## Maintainer tool, never shipped

| Package | License | Reason |
| --- | --- | --- |
| `ammonia` | MIT or Apache-2.0 | Cleans the pages of filings with an allow list, on the HTML parser of the Servo project |
| `tar` | MIT or Apache-2.0 | Joins the pages of a batch in one file. The headers have no dates and no owners, so the same pages give the same bytes. The support for extended attributes is off. |

## Development only

| Package | License | Reason |
| --- | --- | --- |
| `vite`, `@sveltejs/vite-plugin-svelte`, `@tailwindcss/vite`, `@tauri-apps/cli` | MIT, Apache-2.0 | Build tools of the parts above |
| `typescript`, `svelte-check`, `@types/node` | Apache-2.0, MIT | Type checks |
| `eslint`, `@eslint/js`, `typescript-eslint`, `eslint-plugin-svelte`, `globals`, `prettier`, `prettier-plugin-svelte` | MIT | Lint and format |
| `vitest`, `jsdom`, `@playwright/test` (Apache-2.0), `axe-core` (MPL-2.0) | MIT | Tests, screenshots and accessibility checks |
| `tokio` | MIT | Runs the tests of asynchronous Rust code. The app uses the runtime of Tauri. |

## Data pipeline, never shipped

| Package | License | Reason |
| --- | --- | --- |
| `arelle-release` | Apache-2.0 | Reads XBRL and inline XBRL. It is certified by XBRL International, so we do not write a parser. |
| `lxml` | BSD-3-Clause | Reads the HTML of older filings |
| `pyarrow` | Apache-2.0 | Writes Parquet with exact decimals |
| `pytest`, `ruff`, `mypy`, `lxml-stubs` | MIT, Apache-2.0 | Tests, style and types |
