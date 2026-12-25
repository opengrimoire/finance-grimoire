# Forecast

The app forecasts the revenue of the next four quarters. It shows how wrong the same process was in the past, always beside "same as last year". The code is in `crates/fg-core/src/forecast.rs`.

**Decided:** the measure, the four methods, the test in the past and the range of 80%. **Proposed:** the limits in the tables below.

## Methods

Each method sees only the newest quarters without a gap. A quarter that is missing, zero or negative ends the list, because the app never fills a gap. The error is a part of the revenue, so a quarter without revenue has no error and is not in the tests.

| Method | Calculation |
| --- | --- |
| Same as last year | The same quarter of last year. |
| Same as last year with its change | The same quarter of last year, multiplied by the average change of the last four quarters against the year before. |
| Holt-Winters | Exponential smoothing on the logarithm, with a damped trend and seasons that are added. The damping stays between 0.8 and 0.98. |
| Theta | The amounts are divided by their seasons. The forecast is simple exponential smoothing plus half the slope of the line through all quarters, multiplied by the seasons again. |

The starting values of Holt-Winters follow section 2.6.1 of Hyndman, Koehler, Ord and Snyder, "Forecasting with exponential smoothing" (2008). The seasons are the average distance to the averages of one year in the first five years or less. The level and the trend are the line through the first 10 quarters without their seasons. Theta comes from Assimakopoulos and Nikolopoulos (2000), in the simple form of Hyndman and Billah (2003).

The weights are the ones with the smallest squared error of one quarter ahead. The search starts from a fixed grid and moves in smaller and smaller steps. It uses no random numbers, so the same amounts always give the same forecast. Theta adds a line, so it can fall below zero. Revenue cannot, so the app does not choose Theta then.

## Test in the past

1. Go to each day on which a new quarter became public, if the company had at least 20 quarters then.
2. Use only the filings that were public on that day.
3. Choose the method with the smallest average error so far. Only errors whose real number was already public count. "Same as last year" wins a tie, and it is the choice until all four quarters ahead have a past error.
4. Forecast the next four quarters with every method.
5. When a quarter becomes public, compare its first published number with the forecasts. A later restatement does not change the test. Another currency starts the test again.

An error is the distance between the forecast and the real number, divided by the real number. The app reports the average error of the whole process, with the choice included. The best method seen from today would have a smaller error, but nobody could know it before.

The same process then forecasts the next four quarters from today.

## Range

The range uses the errors of the process, one group for each number of quarters ahead, on the logarithm. Its width is the error with place `0.8 × (n + 1)`, rounded up, from the smallest to the largest. `n` is 14 at most: the newest errors.

Older errors stay out because of 2020. The median error of the 20 companies was 17% in that year and 4% in 2024. With 14 errors, the place is 12, so the range covers 86% of them. With all errors, the ranges held 97% of the real numbers. With the newest 14, they hold 91%. The number 14 was chosen with the same tests, so 91% is not an independent check.

A range needs at least 12 errors in each group. With fewer, the app shows the past errors and no range.

## In the app

The chart starts with the newest five years, because the next quarters are hard to read beside twelve years. All known quarters are one click away. The text below the chart says which method the forecast uses, the error of the whole process beside "same as last year", and whether the choice of a method made it worse. A click on a forecast shows how its method works, what it found and the numbers that it used. Each of them leads to its filing. The table of the past forecasts has every test.

## Checks

- `statsmodels` gives the expected results for five companies. With the same weights, our forecasts are equal. With our own search, the squared error may be at most 1% larger. `pipeline/forecast_references.py` makes the file with these results.
- The method `forecast` of `ExponentialSmoothing` in `statsmodels` 0.15.0 is wrong in the fourth quarter, because it takes the season of a year before. The script calculates the forecast from the last level, trend and seasons instead. `ETSModel` in the same package gives the same numbers as we do.
- A test changes the newest numbers, and earlier choices, forecasts and ranges stay the same.
- `pnpm run check:data` removes all filings after three days in the past, for every company, and gets the same tests.

## Limits

- The forecast knows only past revenue. It does not know prices, orders, acquisitions or plans.
- The error has a mean over few and unusual years. A year such as 2020 has a large weight in it.
- In some companies the process missed by more than "same as last year". The app says so.
