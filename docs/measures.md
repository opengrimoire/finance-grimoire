# Measures and ratios

Labels such as **Decided** and **Proposed** are explained in [AGENTS.md](../AGENTS.md).

**Proposed:** every definition in this file, until the maintainer has judged the first version.

This file explains how the app calculates a number that no filing states. The formulas themselves are in two places: [data/measures.toml](../data/measures.toml) has the lines of the statements and the sums between them, and `crates/fg-core/src/ratios.rs` has the ratios. In the app, each calculated number shows its formula with the real numbers, and each input leads to its filing.

## Rules for all ratios

- **Periods.** A quarter has less than a full year of sales, so a ratio between a flow and a balance would change four times in size. Activity, returns, leverage, valuation, net debt to EBITDA and interest coverage use the 12 months that end with the quarter. Margins use the quarter itself, because both parts cover the same days.
- **Averages.** A ratio between a flow and a balance uses the average of the balance at the end of the 12 months and the balance one year before. The exceptions are net debt to EBITDA and the valuation ratios, which use the balance at the end.
- **Restated numbers.** A company sometimes restates a number, but not the one of a year before. The two then have different bases. A change between them would show the restatement and not the business, so the app gives no result and says why. An average still counts if the restatement moved the newer number by 1% or less, because the average is then wrong by half of that at most. This removes about 2% to 8% of the yearly averages of the 20 companies, depending on the ratio.
- **Precision.** Amounts are exact decimals. The app rounds one time, at the end of the formula, to 8 decimals. The table shows fewer.
- **Missing input.** If an input is missing, the ratio is missing. The source panel says which input. Some inputs are optional, for example short-term investments: a company without that line does not have them, and the formula leaves them out.
- **No meaning (n/m).** A division by zero, by a negative number or by a number close to zero has no meaning. "Close to zero" is less than 10 times the smallest step of the reported number. With fewer steps, the rounding of the filing alone can change the result by more than 5%.
- **Does not apply (n/a).** A company without inventory has no days of inventory and no cash conversion cycle.
- **Newest version.** A past column uses the newest version of each number, also when a later filing changed it. It does not show what an investor knew on that day. A later filing can also print the same number with fewer digits, for example in millions and not in tenths of a million. The app then uses the rounded one, so the last digit of a ratio can differ from a calculation with the first filing. A balance sheet is different: all its lines come from the newest report that prints the balance sheet of that day, so that it adds up. When a later report gives a restated equity only in its statement of equity, the column keeps its own number and the app shows the later one beside it. An average that needs both has no result, because the two have different bases.
- **Columns of a report.** A report can repeat some numbers of another period in a note. The app takes a period as a column of a statement only if it has at least half as many lines as the fullest column of that statement in the report, or at least half as many lines with an amount. The second part is for a form with fixed lines: a company fills the unused lines of the newest period with zero, and can leave them out of the earlier periods.

## Definitions with more than one use

These names have no single definition in accounting standards. The app has one for each.

| Name | Definition in the app | What to know |
| --- | --- | --- |
| EBIT | Income before tax + interest expense | It starts from income before tax, so it includes other income, such as interest received. It leaves out what a company reports after tax, such as discontinued operations. It can differ from operating income. |
| EBITDA | EBIT + depreciation and amortization | Depreciation and amortization come from the cash flow statement. The app adds nothing else back. Many companies publish an "adjusted EBITDA" that adds more. |
| Total debt | Long-term debt + short-term debt | It includes finance leases only when they are in the debt lines of the company or have their own debt lines. If only the long-term part is in a debt line, the part that is due within one year counts too. It leaves out operating leases. |
| Net debt | Total debt − cash − short-term investments | It leaves out long-term investments. For a company such as Apple, which has many long-term securities, net debt looks higher than in other sources. |
| Invested capital | Net debt + total equity + temporary equity | Book values of debt and equity, less cash. |
| EBIT after tax | EBIT × (income before tax − income tax) ÷ income before tax | It uses the tax rate of the same 12 months. With a loss before tax there is no meaningful rate, so the result is n/m. |
| Free cash flow | Operating cash flow − capital expenditure | Interest paid is already in operating cash flow. |
| Enterprise value | Market value + net debt + equity of minority owners + temporary equity + preferred shares | All parts except the market value are book values at the end of the period. |

The staff of the SEC says that "earnings" in EBIT and EBITDA means net income as reported, and that a measure with other adjustments needs another name ([Non-GAAP financial measures, question 103.01](https://www.sec.gov/rules-regulations/staff-guidance/corporation-finance-interpretations/non-gaap-financial-measures)). Our EBIT starts from income before tax, so the two agree when a company has nothing after tax except the tax itself. Invested capital and the return on it follow [Damodaran](https://pages.stern.nyu.edu/~adamodar/pdfiles/eqnotes/valpacket2spr25.pdf): book debt plus book equity less cash, and operating income after tax over it. Damodaran often uses the capital at the start of the year. The app uses the average, as in its other returns.

## Ratios

| Ratio | Formula |
| --- | --- |
| Current ratio | Current assets ÷ current liabilities |
| Quick ratio | (Cash + short-term investments + receivables) ÷ current liabilities |
| Cash ratio | (Cash + short-term investments) ÷ current liabilities |
| Days of inventory | Average inventories ÷ (cost of revenue ÷ days) |
| Days of receivables | Average receivables ÷ (revenue ÷ days) |
| Days of payables | Average payables ÷ (cost of revenue ÷ days) |
| Cash conversion cycle | Days of inventory + days of receivables − days of payables |
| Asset turnover | Revenue ÷ average assets |
| Gross margin | Gross profit ÷ revenue |
| Operating margin | Operating income ÷ revenue |
| Net margin | Net income ÷ revenue |
| Return on assets | Net income ÷ average assets |
| Return on equity | Net income of the parent company ÷ its average equity |
| Return on invested capital | EBIT after tax ÷ average invested capital |
| Debt to equity | Total debt ÷ total equity |
| Debt to assets | Total debt ÷ assets |
| Net debt to EBITDA | Net debt ÷ EBITDA |
| Interest coverage | EBIT ÷ interest expense |

"Days" are the real days of the 12 months, so a fiscal year of 53 weeks has 371.

Operating margin needs a line of operating income in the filing. Disney, Johnson & Johnson, Pfizer and ExxonMobil do not report one, so the ratio is missing for them. The app does not build its own.

## Leverage

These three compare the change of one amount with the change of another one, from one year to the next.

| Degree of leverage | Formula |
| --- | --- |
| Operating (DOL) | Change of EBIT ÷ change of revenue |
| Financial (DFL) | Change of net income of common shares ÷ change of EBIT |
| Total (DTL) | Change of net income of common shares ÷ change of revenue |

Total leverage is the product of the other two ([source](https://www.wallstreetprep.com/knowledge/degree-of-total-leverage-dtl/)). This is true here because both use the same EBIT, and a test checks it with real numbers. EBIT includes other income, such as gains on investments, so the operating leverage here can differ from one that uses operating income.

A change needs a positive amount one year before, so a loss in that year gives n/m. A change below 1% cannot divide another one, and also gives n/m. Below that limit, each point of change above the line becomes 100 or more in the result, so a small accident of one year decides it.

## Valuation

| Ratio | Formula |
| --- | --- |
| Market value | Price × shares, for each class of shares, added together |
| Price to earnings | Market value ÷ net income of common shares |
| Price to sales | Market value ÷ revenue |
| Price to book | Market value ÷ (equity of the parent company − preferred shares) |
| Enterprise value to EBITDA | Enterprise value ÷ EBITDA |
| Free cash flow yield | Free cash flow ÷ market value |
| Dividend yield | Dividends paid to common shares ÷ market value |

- **Day of the price.** A past column uses the first price on or after the day of the filing, because the numbers were not public before. The table shows that day. If a company has more than one listed class, it is the first day that has a price of each class, so all classes have the price of the same day. The free prices have days without a value, so the day can be some days after the filing. If no price exists in the 31 days after the filing, the column has no valuation.
- **Last column.** It uses the newest price, or the price that the user typed, with the newest 12 months. Only this column changes when the user types a price. The newest price can be older than the newest filing, because the free prices arrive late: weeks for a share of the United States and months for a Mexican share. The column shows the day of the price.
- **Shares.** The number of shares is the one on the cover of the filing, which is some weeks newer than the balance sheet. Some companies round it, for example to 10 million shares.
- **Splits.** The price and the number of shares are always on the same side of a split. [data-sources.md](data-sources.md) explains the prices.
- **Units of trade.** The shares of some companies trade only as units of several shares. Then the price is for one unit, and the market value is the price × (shares ÷ shares in one unit).
- **Currency.** The market value has the currency of the price. A ratio with a price in one currency and statements in another one is missing.
- **Whole company.** The ratios use totals and not amounts per share. A price to earnings ratio with diluted earnings per share is a little higher.
- **Dividends.** The yield uses the dividends that the company paid in the 12 months, from its cash flow statement. If no quarter of the 12 months has a line of dividends, the yield is missing and not zero, except for companies that say that they pay none. If at least one quarter has the line, the quarters without it count as none, and the source panel names them. For example, Boeing has no yield for 2024, and the 12 months until the first quarter of 2025 have a yield of zero for the common shares.
- **Small divisors.** A small positive amount gives a very large ratio. Boeing had common equity of only 237 million dollars in the first quarter of 2026, so its price to book was 769. The number is correct, but it says more about the small divisor than about the price.
- **Versions.** A past column divides the price of that day by the newest version of each reported number.

## IFRS

**Proposed:** every choice in this section.

Mexican companies report with IFRS, in the form of the CNBV. [data/measures.toml](../data/measures.toml) has a list of tags for IFRS beside the list for US GAAP. Most lines have one clear tag. These are the choices that are not obvious:

| Measure | Choice for IFRS | Why |
| --- | --- | --- |
| Interest expense | Interest charged plus other finance costs, from the note of the Mexican form. Without the note, the line "finance costs" of the statement. | The line of the statement also has losses from exchange rates and from fair values, which are not interest. |
| Receivables and payables | Trade receivables and payables to suppliers, from the notes. Without the notes, the lines of the balance sheet, which include other receivables and payables. | The days of receivables and of payables are about customers and suppliers. |
| Short-term and long-term debt | Loans from banks, loans from the market and other loans with a cost, from the note of the Mexican form, plus lease liabilities. | IFRS has one kind of lease since 2019 (IFRS 16), so all leases count as debt. The debt of a company with many leases, such as Walmart de México, rises in that year. |
| Capital expenditure | Purchases of property, plant and equipment, plus purchases of intangible assets. | A company with a concession, for example of airports, buys its works as intangible assets. |
| Net borrowing | Loans received − loans repaid − payments of leases. | It follows the choice for debt. |
| Dividends paid | Dividends in financing activities, plus dividends in operating activities when a company puts them there. | IFRS allows both places. |
| Shares outstanding | The number of shares in circulation from the Mexican form. | IFRS has no cover page with a share count. |

These measures have no tag for IFRS yet, so they are missing for a company that reports with it: research and development, short-term and long-term investments, temporary and preferred equity, preferred dividends, net income to common shareholders, dividends per share, and the average number of shares. A measure that uses one of them only as an optional part still has a result.

US GAAP and IFRS are not directly comparable. The main differences for the numbers of the app are the leases (above), the place of interest and dividends in the cash flow statement, and the lines that a company can choose for its costs. The comparison says when the chosen companies follow different standards.

**Known limits:**

- A company that changes the currency of its reports has no result for a period that needs numbers in both currencies. Cemex reports in US dollars since 2019, and Gruma since 2022.
- When a later report states an older number again in another currency, the two values cannot be compared, and the app treats them as a restatement.
- **Proposed:** a valuation needs a price that funds reported to the SEC, or a price that the user types. Such a price exists only for the last day of a month, from the end of 2019, and some months after that day. So the newest columns often have no valuation, and no column before 2019 has one. [data-sources.md](data-sources.md#mexican-prices) has the rules.
- The market value of a Mexican company takes the price of its most traded series for all its shares. FEMSA, Coca-Cola FEMSA and Cemex trade as units of several shares, so their price is for one unit and the market value counts units. The source panel shows the division.
- A Mexican report of the fourth quarter gives the three months for every line, so the app reads them. A report of the SEC gives only the year, so there the fourth quarter is the year without the first nine months.
- Several Mexican companies state earlier quarters again in each report. Their quarters as first reported do not add up to their own amount since the start of the year, so the four quarters of the app can differ from the year. The maintainer tool lists each such case.
- The Mexican reports have a tag for the dividends per share (`DividendsPaidOrdinarySharesPerShare`). The app does not use it: five of the ten companies report zero in every year, although their cash flows show dividends, and a sixth reports zero or, in one year, a total amount. The reports have no tag for the average number of shares.
- A restated column can have fewer lines than the first report of the period. The app never mixes the two, so a line that only the first report has is then missing. The report of ASUR for 2018 gives the cash flow of 2017 again without some lines, such as the payments for property, so 2017 has no free cash flow.
- One report of ASUR (fourth quarter of 2017) gives the earnings for each share multiplied by 1,000. The app divides these numbers by 1,000, and the source panel shows the correction. The reports of ASUR from 2015 to 2019, and of Coca-Cola FEMSA for the year 2015 and its fourth quarter, give zero as the diluted earnings for each share, beside basic earnings that are not zero. The app shows these periods as missing.
- One report of FEMSA (first quarter of 2017) gives the number of shares multiplied by 1,000. The app divides it by 1,000, and the source panel shows the correction.
- Some reports of FEMSA and one report of Bimbo give, in the column of a quarter, the earnings for each share of a longer period or a number that does not fit the income. Four reports of FEMSA give the earnings of a share of series D as the diluted earnings, 1.25 times the earnings of a share of series B. The rules name each report and quarter. The app then takes the number of another report, but only when that report gives the same column. Otherwise the quarter is missing.

## Comparing companies

Fiscal periods end in different months, so the comparison puts each period in the column of its closest calendar period, and shows the real end of the period below each number.

- **Quarters and last 12 months.** The column is the calendar quarter that contains the day 45 days before the end of the period. For example, a quarter that ends on 26 April or on 3 April stands around March.
- **Years.** The column is the calendar year that contains the day 165 days before the end of the fiscal year. The year that Nvidia ends in January 2026 stands in 2025, and the year that Microsoft ends in June 2026 stands in 2026. This can be another year than the fiscal year in the name of the period.
- **First period = 100.** Number ÷ number of the first period × 100. The first period is the first column in which every company has a number. A company without any number for the line does not count for this choice. If the first number of a company is zero or negative, the company has no result. If there is no common period, the table shows the values.
- **Currency.** The comparison does not convert money. Each number says its currency when the chosen companies report in more than one, and the chart has one part for each currency. "First period = 100" has no unit, so it compares companies with different currencies. A number in another currency than the first period of its company has no index. In an exported file, each number has its unit beside it when a company changed its currency.
- **Accounting standard.** One sentence names the companies of each standard when the chosen ones follow different standards.

## Differences between companies

Companies do not put the same costs in the same line, so some ratios are not directly comparable. The source panel shows the lines that each number uses.

- **Disney:** depreciation has its own line and is not part of the cost of revenue. This makes the gross margin higher, and it changes the days of inventory and of payables.
- **Alphabet:** since 2023 the cash flow statement has the depreciation of property and equipment, but no line for the amortization of intangible assets. EBITDA and the ratios that use it are a little lower than with both lines.
- **Amazon and Alphabet:** the balance sheet does not show all debt that is due within one year. Amazon has it inside accrued expenses. Alphabet has a part of it there in some periods. The app adds the parts from the notes.
- **McDonald's:** in some periods, the note about debt names an amount that is due within one year, but the balance sheet keeps it in long-term debt. The app uses the balance sheet, so it does not count the amount twice.
- **Finance leases:** the debt lines of some companies include them, for example those of Tesla. Those of Alphabet include them in the filings before the yearly report of 2024, and not later. This report also takes them out of the end of 2023. Debt ratios with and without them are not directly comparable.
- **Delta:** the short-term debt includes what the company owes for fuel that it bought with a card. The balance sheet has its own line for it.
- **Shares without a price:** the class B shares of Alphabet and the class A shares of Nike and UPS are not listed. Each can turn into one listed share, so its market value uses the price of the listed class. The source panel says so.

## Sources of the explanations

The app explains each line, ratio, method and main word of a filing in our own words, in `apps/client/src/lib/texts/explanations/`. These sources define the meaning:

- **Lines of the statements:** the definitions in the [US GAAP taxonomy of 2025](https://xbrl.fasb.org/us-gaap/2025/elts/us-gaap-doc-2025.xml). The text of the taxonomy belongs to its owner, so we do not copy it.
- **Ratios:** the sections above.
- **Forecast methods:** [forecast.md](forecast.md).
- **Reports:** the instructions of [Form 10-K](https://www.sec.gov/files/form10-k.pdf) and [Form 10-Q](https://www.sec.gov/files/form10-q.pdf). [Rule 12b-15](https://www.law.cornell.edu/cfr/text/17/240.12b-15) describes an amended report.
- **Sections of a report:** the same forms, [Item 103 of Regulation S-K](https://www.law.cornell.edu/cfr/text/17/229.103) for legal proceedings and [AS 2415](https://pcaobus.org/oversight/standards/auditing-standards/details/AS2415) for doubts about the future of a company.
