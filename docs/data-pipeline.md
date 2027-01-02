# Data pipeline

The pipeline turns the original filings of the SEC into the files that every user downloads. Only a maintainer machine runs it. [Architecture](architecture.md) explains why the parts are separate, and [Data sources](data-sources.md) explains the sources.

## Build everything

```sh
pnpm run data:build
```

The command runs these steps, and each one stops the build when something is wrong:

| Step | What it does |
| --- | --- |
| `download` | Checks each company against the SEC, and downloads the original filings that are missing. |
| `extract` | Reads each new filing with Arelle, and writes the facts, the lines of the statements and the places of the numbers. |
| `reference` | Downloads the numbers that the SEC itself read from the same filings. Only the next step uses them. |
| `prices` | Downloads the price files of the SEC that are missing, and writes the closing prices of each company. It prints one line about each share, and every change that a person must look at. |
| `compare` | Compares our numbers with those of the SEC, each total with its lines, and each year with its quarters. A company without a second reading at the SEC has only the last two. Some Mexican companies also have their years compared with their annual reports at the SEC. See "Data of Scriptorium". Amounts for each share only need to be close, because the number of shares changes. |
| `pack` | Cleans the pages of the new filings, and writes them with their numbers as a new batch. |

- To build only some companies, name them: `pnpm run data:build aapl msft`.
- The first build downloads several gigabytes and takes hours. Later builds only work on new filings. Every step can stop at any moment and go on later.
- A second build without new filings changes nothing.
- `pipeline/pipeline.toml` has the settings. The data is in `~/.cache/finance-grimoire/data`, and the variable `FG_DATA_DIR` replaces that folder.

The build does not upload anything. [Publishing](publishing.md) explains how to sign and upload the result.

## Folders

| Folder | Content |
| --- | --- |
| `sec/` | Original filings and price files, unchanged. All other folders can be built again from them. |
| `reports/` | Result of each filing |
| `companies/<company>/` | All filings of one company together |
| `published/` | The files for the users: one folder for each batch, and `list/` with the catalog and the rules |
| `rehearsal/` | Keys for tests and a signed page, from `pnpm run data:rehearse` |

A batch has three files for each company with new filings: `facts`, `lines` and `pages`. It also has a file `prices` with all prices of the company, when there are new ones. A batch with only prices replaces an older one of the same kind, so the app downloads few files. Files of a batch never change. The number of a batch is never used again, not even after the batch is withdrawn, and the build stops before it replaces a file. The same input always gives the same bytes.

## When a new filing arrives

Run the build. The new filing goes into a new batch, and old files stay as they are. If `compare` finds a difference, the build stops before anything is written:

1. Look at the numbers with the commands below, and read the filing.
2. Usually a rule needs a change. For example, the company uses a new tag for a line. Correct `data/measures.toml`.
3. Only if our number is right, write the reason in `data/differences.toml` with a link to the filing.

The command does not ask for a reason when the filings themselves prove the difference. It lists such a difference as "settled by the filings", with its size and one of these notes:

| Note | What the filings show |
| --- | --- |
| a later filing restates only some of the periods | The quarters added up to the year before a later filing changed some of them. |
| the quarters of the company do not add up to its own amount since the start of the year | The first values that the company gave for its quarters differ from the first value that it gave for the six or nine months. A company does this when it states earlier quarters again. |
| the filings give two values for a part of the year | Two filings give different values for the same period and the same line. |
| the lines of this quarter come from other filings than their total | A quarter is the difference of two filings, and a line of the sum comes from other filings than the total. |

The last three notes need the same lines in every period of the year. A line that is zero in the whole year does not count. A year with quarters in two currencies has no sum, so the command counts it as skipped.

A share split needs an entry in `data/splits.toml`.

## Prices

Each row of a [fails-to-deliver file](https://www.sec.gov/data-research/sec-markets-data/fails-deliver-data) has the closing price of the trading day before its settlement day. The `prices` step finds that day with the calendar of the New York exchanges. Prices are not adjusted for splits.

The step stops when it cannot be sure of a price:

- **A new identifier or symbol.** A share of ours has another CUSIP, for example after a merger. Read the notice of the company, and then add the CUSIP to `data/market.toml`. Some files use a symbol of their own for a few days. Add such a symbol there as a placeholder.
- **Equal prices on two days.** Nearly all shares have the same price as the day before, so the exchanges were closed on a day that the calendar does not know. Add the day to `data/market.toml`.
- **A split that the prices do not show.** Check the day and the ratio in `data/splits.toml`.

The step also lists changes of more than 40%, and changes that the next price takes back. Look at each one, for example in the filing of the next quarter. Large falls are often real, so the step never removes a price for that reason. On the first day of a split, the files often still have the price of an old share. The step leaves out that one price and says so.

Some quarters have no price in their last five trading days. For these, the step reads the [reports of funds](https://www.sec.gov/data-research/sec-markets-data/form-13f-data-sets) (Form 13F). Each report gives the value and the number of shares, and the price is the median of their quotients. The step keeps only the rows of our shares in `sec/holdings/` and deletes the large file. It also compares the reports with the prices of other shares on the same day, and lists each difference.

## When the pipeline improves

The rows of a filing that is already published may become different. The build tells which companies have such filings, but it does not replace their files. To publish them again, renew the company:

```sh
pnpm run data:build --renew aapl
```

The company gets one new batch with all its filings, and the catalog no longer lists its older batches. Every user of that company downloads it again, so renew only for a good reason. A change in the cleaning of pages gives no message, because the build does not compare pages.

If the SEC changes or removes a filing that is already published, the build stops. Find out why before you renew.

After a change in how a filing is read, raise `VERSION` in `pipeline/src/fg_pipeline/extract.py`. Then every filing is read again.

## Look at the numbers

`fg-publish` prints the standardized statements and how each number was made. Amounts are in millions.

```sh
data=~/.cache/finance-grimoire/data/companies
cargo run --release -p fg-publish -- table data $data aapl income year
cargo run --release -p fg-publish -- trace data $data aapl revenue 2025
cargo run --release -p fg-publish -- gaps data $data aapl
cargo run --release -p fg-publish -- compare data $data aapl
```

`table` prints a statement by `year`, `quarter` or `last_twelve_months`. `trace` shows the filings and tags behind one measure. `gaps` lists the numbers that are missing. It also marks with `(split?)` a number of shares that changes by 1.4 times or more from one year to the next. A smaller split, for example five shares for four, is not marked. Look for a split in the reports of those years, and add it to `data/splits.toml`.

## Data of Scriptorium

**Proposed:** this whole section.

Scriptorium collects and checks the reports of the CNBV. It writes one folder for each company, under the key of the company at the source, with the files `facts.parquet`, `lines.parquet` and `filings.json`. Some companies also send annual reports to the SEC. For them, Scriptorium also writes `second-reading.parquet` with the numbers that the SEC read from those reports. This repository sends no request for these companies. From the data sets of Form N-PORT, it writes `fund-holdings.parquet` with the holdings of the most traded share of a company that funds report to the SEC.

```sh
cargo run --release -p fg-publish -- import data <extracted data of Scriptorium> <folder of all companies> [company]...
```

The command reads the files of a company with the rules of this app. It copies them only if every row fits, every filing has the form of its source, and every row names a listed filing. For a company with `annual_reading` in the rules, it also reads and copies `second-reading.parquet`, if Scriptorium wrote one. Otherwise it removes the `second-reading.parquet` of an earlier run, so that no comparison uses old numbers. A company whose files do not fit keeps the files that it had. Without names, the command brings every company that has a key at a source of Scriptorium.

For a company with `fund-holdings.parquet` and exactly one listed share class that takes prices, the command also calculates the prices of the ends of months and writes `prices.parquet`. If Scriptorium has no `fund-holdings.parquet` of the company any more, the command empties the `prices.parquet` of an earlier run and says that funds reported no price. It prints the number of months with a price, each month without one with its reason, the changes to look at, and the holdings that gave no price with their reason. Read these lines before a pack: a month is refused when fewer than five funds agree, when they are not more than half, or when the currency is not one that the tool accepts. For a company with prices in US dollars, the command also prints in how many months the funds were compared in another currency. The command also lists each change of more than 40% between two prices in a row, and each change of more than 15% that the next price takes back. Such a change can be a split that nobody wrote down, or a wrong price. The command removes no price for it, because large falls are often real. [data-sources.md](data-sources.md#mexican-prices) has the method.

After the import, `fg-publish table`, `gaps` and `pack` work as for a company of the SEC. A Mexican company has no pages, so its batch has `facts`, `lines` and, with prices, `prices`.

`compare` checks our numbers against the ones that the SEC read. The SEC reads only the reports that a company sends to it. So the command has three levels, and the report names the level under each Mexican company. Without names, `compare` takes the companies that have files on this device and names the other ones.

| Level | Companies | What the command compares |
| --- | --- | --- |
| Second reading | The companies of the United States | Each number with the number that the SEC read from the same filing, each total with its lines, and each year with its quarters |
| Years with the SEC | A Mexican company with `annual_reading = "sec"` in `data/companies.toml` | Each total with its lines, each year with its quarters, and each year with the numbers that the SEC read from the annual reports (form 20-F) that the company sends there |
| Only with itself | The other Mexican companies | Each total with its lines, and each year with its quarters |

The totals include the earnings for each share. With the average number of shares, the command divides the income by it, and the result must be equal to the reported earnings. The Mexican reports have no average number of shares, and some columns of the other reports have none. For them, the command takes the shares at the end of the period:

- For a year, and for a quarter without a year to take, the reported earnings and the income for each share of the end can differ by a factor of two at most. The average is not the number at the end, and shares with other rights take a part of the income. A larger difference has another cause, for example a wrong unit.
- For a quarter, the command also takes its fiscal year, or the year before it until the annual report arrives. A quarter gives a share the same part of the income as the year does, within 25%. A larger difference is a number of another period or in another unit. A year with earnings near zero says nothing about this part, so the quarter then has the rule of the year.

Diluted earnings count more shares than the basic ones. So the command also checks that they are between zero and the basic earnings. Two numbers that filings give with the same rounding keep their order. A number with another rounding, or a calculated number, has the room of its rounding. A reason for this check has the check `dilution`.

### Years with the SEC

Scriptorium writes `second-reading.parquet` in the folder of such a company, and `import` copies it. The annual report at the SEC is another document than the report at the CNBV. The company writes both, and they do not always give the same number for a line. So a difference alone does not stop the build. The command sorts each number of ours that has one tag:

| Result | Meaning |
| --- | --- |
| equal | An annual report at the SEC gives the same number for the same tag and period. |
| equal within the rounding of the other reports | The other report has fewer digits. A total there can also differ by one of its last digit, because it adds rounded numbers. |
| equal to an earlier number of the other reports | A later annual report at the SEC gives another number, and an earlier one gives ours. |
| the other reports have an earlier number of ours | A later report at the CNBV restated our number, and the annual report at the SEC still has the first one. |
| without a reason | The difference has the mark of a reading mistake: the opposite sign, a power of ten, or the number of a part of the company. It stops the build as every other difference does. |
| stated differently in the other reports of the company | Every other difference. The report lists each one with both numbers. It is not a problem and needs no reason. |

A wrong sign that a later annual report corrects is not a mark of a mistake.

The first comparison of the five companies found these kinds of difference in the last group:

- The annual report at the SEC uses the same tag for another line. For example, a cost of sales without depreciation.
- The report at the CNBV is a fixed form. It has a zero where the annual report has a number in another line.
- The fourth quarter at the CNBV is not audited. The annual report comes later and has the audited numbers.
- One of the two reports states an old year again, and the other one does not.

The same comparison found wrong signs in two annual reports at the SEC. `data/differences.toml` has a reason for each one, and the other numbers of the same report prove it.

A check of this kind finds a number that we read wrongly. It does not choose between the two reports of a company. The app shows the number of the report at the CNBV.

Without names, `pack` takes the companies that have files on this device and names the other ones. So `pnpm run data:build` still works on a device that has only the companies of the United States.

**Proposed:** `sign` takes a company of each level. Before it asks for the approval, it names each company that is compared only with itself, and each company that has a second reading only of its years. The app shows the level on the page of each company.

To see them in the app, use the folder for trials as the data folder:

```sh
FG_DATA_DIR=<folder for trials> pnpm run data:rehearse --app
```

`crates/fg-publish/tests/fixtures/scriptorium` has a small invented example of the files of Scriptorium. The tests of the import read it, so a change of form in Scriptorium must also change this copy.

**Proposed:** Finance Grimoire signs everything that its app shows, with its one publishing key and its one list, on the same host as the data of the United States. Scriptorium publishes its own files apart, for other projects. The maintainer approved this direction on 2027-01-01 and has published no Mexican data yet. Until the first real list with a Mexican company, pack them only into a folder for trials, and sign them only with the keys for tests.

## Rules

| File | Content |
| --- | --- |
| `data/companies.toml` | Companies, their country, their identifiers at the SEC or their key at the CNBV, the second reading of their annual reports, and their classes of shares |
| `data/measures.toml` | Lines of the statements, their tags and formulas, and the exceptions of single companies |
| `data/splits.toml` | Share splits |
| `data/market.toml` | Identifiers of the shares in the price files, and the days on which the exchanges were closed outside their usual holidays |
| `data/differences.toml` | Reasons for the differences that are right |

Each exception, split and reason has a link to a filing that proves it.

## Tests

`pnpm run validate` needs only small files that are in the repository. `pnpm run check:data` also reads original filings, and it opens every published company as the app does. It opens 200 numbers at their marked place and compares them with the page. `pipeline/cut_fixtures.py` makes the small files of the period tests again from the local data, and `pipeline/cut_companies.py` makes the small companies of the interface tests.
