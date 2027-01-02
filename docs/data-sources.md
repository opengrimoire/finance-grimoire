# Data sources

Labels such as **Decided** and **Proposed** are explained in [AGENTS.md](../AGENTS.md).

Data that is public to read is not always free to redistribute. Read the current terms of a source before you add it, and record the result here.

| Source | Content | Access | Redistribution |
| --- | --- | --- | --- |
| SEC EDGAR | US filings and XBRL facts | Free API and nightly bulk files, no key, at most 10 requests per second, declared user agent | Allowed. The [SEC site policy](https://www.sec.gov/about/privacy-information) says that information on sec.gov is public and can be copied and distributed without permission. Cite the SEC. |
| CNBV | Mexican filings in XBRL | The [public query portal](https://stivconsultasexternas.cnbv.gob.mx/) lists filings and serves XBRL files without a login. No documented API. Scriptorium collects from it, with its own limits. The quarterly reports of 10 companies from 2016 are collected. | See [Mexican filings](#mexican-filings) |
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

## Mexican filings

**Decided:** the project extracts these filings from the CNBV and shares them with users. This includes the numbers and the text that the company wrote. Images are a separate, optional download. In one tested filing of 14.7 MB, images were 73% of the size, and the rest compressed to about 0.4 MB.

**Proposed:**

- Keep all text that has content. Drop only empty fields and visual formatting. Do not guess which text is useless.
- Show the filing inside the app and highlight the number there. The CNBV page of a filing opens from a plain link, but it only offers a zip file with raw XBRL.
- Store the CNBV link and the hash of the original file, so that anyone can compare the shared copy with the original.

**Built for now, proposed:** the app reads the numbers that Scriptorium extracted from these reports. A report has no page yet, so a number shows its tag, the name of the XBRL file and the identifier of the fact, without a link. The address of a report at the CNBV and the text of the reports are not in the app.

This is a reading of the [laws](https://www.diputados.gob.mx/LeyesBiblio/index.htm) in force in December 2026, not legal advice:

- **In favor:** the protection of a database does not extend to its data (Ley Federal del Derecho de Autor, article 107). The securities registry is public, and issuers must publish their reports (Ley del Mercado de Valores, articles 70 and 104).
- **Remaining risk:** whoever makes a non-original database has exclusive use of it for 5 years (Ley Federal del Derecho de Autor, article 108). Text and images can have their own copyright, so they have less legal support than the numbers. The project has not found reuse terms for the CNBV portal.

## Share prices

**Decided:** use three layers, so that a user without any account still gets prices.

1. **Public prices from the SEC,** collected and shared by the project. They are enough for valuation ratios and long-term charts.
2. **Complete daily prices** from a private provider, with the user's own free key. This is optional.
3. **The user's own source,** as a file, a typed price or a plugin.

The first version has the public prices and the typed price.

A price is for one share, or for one unit of trade if the shares trade only as units. It is in US dollars for a share of the United States. [Mexican prices](#mexican-prices) has the rules for Mexico.

Two SEC data sets contain real closing prices of US companies. Tested in December 2026 with the current S&P 500 members:

- **[Fails-to-deliver data](https://www.sec.gov/data-research/sec-markets-data/fails-deliver-data):** each row has the closing price of the previous trading day. The files go back to 2004. In the last 10 years they had a price for 41% of the trading days on average, and for 99% of the months. All 1,529 IBM prices matched Alpha Vantage. New files arrive 2 to 4 weeks late.
- **[Form 13F data](https://www.sec.gov/data-research/sec-markets-data/form-13f-data-sets):** funds report the value and number of their shares, so value divided by shares gives the price at the end of the quarter. The median gave a price for 495 of 503 companies in one quarter. It matched the fails-to-deliver price in all 119 companies that had both. In the build of December 2026, both sources had a price for the same share and day in 167 cases, and all of them were equal.

These prices are not adjusted for splits, and they have no volume, highs or lows. They do not support daily returns or backtests. The SEC does not guarantee that they match other sources.

Private providers, with terms and plans read in December 2026:

- **Alpaca:** the best candidate for daily history. The free plan has data since 2016, 200 requests per minute and up to 10,000 daily prices per request. Not tested, because it needs an account. Personal, non-commercial use only.
- **Massive (formerly Polygon):** the free plan has 2 years of history and 5 requests per minute. One request returns the whole US market for one day. Its personal license allows storage and any software, but the user must delete the data when the license ends.
- **Alpha Vantage:** the free plan allows 25 requests per day. One request returns the full weekly or monthly history of one company, but only the latest 100 days of daily prices. Personal, non-commercial use only, which excludes people who work for advisors, banks, brokers or insurers.
- **EODHD:** the free plan gives 20 calls per day and 1 year of history. Non-professionals can store the data, but the terms are unclear about apps that display it.
- **Do not use:** Tiingo (its free plan forbids storage), Twelve Data (its free plan forbids display) and Yahoo.
- **Why not Yahoo:** packages such as `quantmod` and `yfinance` can download its prices, but its terms forbid automated collection without permission. Yahoo has no official API, and it changes or blocks the access without notice.

Do not calculate a valuation ratio from a price that is adjusted for dividends. Use the real closing price, with share counts or earnings per share on the same split basis.

### Mexican prices

**Proposed:** this whole part. These prices exist only in a trial on the device of the maintainer, and none is published. Without them, a Mexican company has only the price that the user types.

The fails-to-deliver files and Form 13F have no shares that trade in Mexico. Funds that are registered in the United States hold such shares, and each month they tell the SEC the value and the number of each holding ([Form N-PORT](https://www.sec.gov/data-research/sec-markets-data/form-n-port-data-sets)). Scriptorium collects the rows about the most traded share of each company and chooses nothing. `fg-publish import` calculates the prices from them:

1. Only a holding that is counted in shares gives a price: its value divided by its number.
2. A fund gives the value in US dollars and the exchange rate that it used. If the statements of the company are in US dollars on that day, the price is in US dollars. If not, the price is in the currency of the holding, with the rate of the same report. A holding in a third currency or without a rate gives no price.
3. A rate has no fixed direction in the reports. The app reads a rate below 1 as dollars for one unit of the currency, and another rate as units of the currency for one dollar. This is right only for a currency that is worth less than one dollar, so the tool accepts only the Mexican peso and refuses every other one.
4. Each fund counts once for a day, with its newest report and its largest holding. A fund is a series, or a registrant that names no series. A report that names neither gives no price. A later report replaces an earlier one, also when the later one gives no price. A month has one day: the one with the most funds.
5. The funds agree when their prices are within 0.5% of the lowest of the group. A month has a price only if at least five funds agree and they are more than half of the funds that gave a price for that day.
6. A fund takes the price at the exchange and changes it to US dollars with the exchange rate of an hour that it chooses. So funds that agree at the exchange can differ in dollars. For a price in US dollars, the tool compares the funds in the currency of the holding, with the rate of each report, when more than half of the funds give that currency and a rate. A fund without them cannot be compared then. It still counts among the funds of the day, so the funds that agree must be more than half of all of them. If not, it compares the funds in US dollars.
7. The price is the one of the fund in the middle of that group. If the funds were compared in another currency than the one of the price, it is the fund in the middle by the prices in dollars. It is a number that a real report gives, and the source panel opens that report at the SEC. The app says in which currency the funds agree.

Tested in January 2027 with the 28 data sets from the last quarter of 2019 to the third quarter of 2026, and the 10 companies:

- The months go from September 2019 to July 2026. The rules gave a price for 826 of the 830 months of all companies. Each company has a price for 82 or 83 of its 83 months.
- A month with a price had 12 funds or more, and 8 or more of them agreed.
- In the other 4 months, the funds were in two or three groups that used different prices at the exchange for the same day, 0.5% to 2.4% apart. No group was more than half, so the month has no price.
- Grupo México, Cemex and, from 2022, Gruma have prices in US dollars: 217 months. All were compared in pesos. Without rule 6, five more months of Grupo México and Cemex had no price, because the funds used exchange rates of different hours. One month of Grupo México had a price that came from two groups with different prices in pesos, and rule 6 gives it none. The other prices in dollars changed by at most 0.6%, because another fund is in the middle.
- A yearly valuation needs the price of one month, so a month without a price can leave a year without valuation ratios. This happens in no year from 2019 to 2025.
- No comparison with the closing prices of an exchange was made. Two prices were compared with public pages that give the price of a near day, and they are close.

**Limits:**

- It is the price of the last day of a month, as funds valued it. It is not a closing price of an exchange, and two funds can use prices of different hours or exchanges.
- A price in US dollars that was compared in pesos has the exchange rate of one fund, the one in the middle. Another fund with the same price in pesos can give another price in dollars. In the trial, the farthest one was 1.5% away, and in 183 of the 217 months all were within 0.5%.
- The data sets start at the end of 2019, and a report becomes public 2 to 5 months after its month.
- Funds of the same manager count one by one, and they often use the same source of prices. So five funds that agree are not always five independent prices.
- A fund that sends a report again without the share still counts with its earlier report, because the rows of Scriptorium have only the reports with the share.
- A valuation uses the first price in the 31 days after a filing, so the price can be up to a month newer than the report.
- FEMSA, Coca-Cola FEMSA and Cemex trade only as units of several shares (5, 8 and 3). `shares_per_unit` in `data/companies.toml` has the number, from the annual report of each company. The price is for one unit, and the market value counts units. The rules have one number for the whole history, and the first prices are from after the last change of a unit (Coca-Cola FEMSA, April 2019).
- The market value takes the price of the most traded series for all shares. This is exact only when all series are worth the same. It is an estimate for a company with series that have other rights or no market, for example FEMSA, Kimberly-Clark de México, ASUR, and América Móvil before 2023.

