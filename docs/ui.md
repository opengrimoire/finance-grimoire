# Interface

Labels such as **Decided** and **Proposed** are explained in [AGENTS.md](../AGENTS.md).

**Decided:** two themes (light and dark) that can follow the system, English and Spanish from the start, and the keyboard and copy rules below. **Proposed:** the rest of this file, until the maintainer has judged the first version on a real screen.

## Idea

The app is a **printed financial report that you can question**. It looks like good paper with numbers on it. The numbers are the interface: there are few boxes, few buttons and no decoration.

It has one signature: **the marker**. When you check a number, it gets a yellow mark in the table, and the same mark appears on the page of the original filing. Nothing else in the app uses that yellow.

A person who knows nothing about finance can read the page, because each term explains itself where it stands. A professional can work without the mouse.

## What we do not do

- Cards with one big number, an icon and a percentage. Cards inside cards. Use space and a thin rule.
- Gradients, glows, glass, colored shadows and large rounded corners.
- An icon beside each heading or menu entry. Icons are for actions without room for a word.
- Badges and pills for plain text, or capital letters with wide spacing as labels.
- Welcome messages, slogans, and empty states with an illustration.
- Text that repeats what is visible.
- Green and red on every number. Growth is not good or bad by itself.
- A message for something that the screen already shows.
- Animation when a page or a list appears.

## Color

The neutral colors are those of the default themes of Ganbaru, our other app. `text-2`, `text-3` and `rule-strong` are a little stronger than there, because small text needs the contrast below.

Components use the names and never a value. `pnpm run check:rules` finds the exceptions. The values are in `apps/client/src/lib/styles/tokens.css`, and tests check their contrast.

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `frame` | `#EEEEF1` | `#151518` | Title bar, navigation, area around the page |
| `frame-hover` | `#E0E0E5` | `#2A2B2F` | Button of the frame under the pointer |
| `surface` | `#FFFFFF` | `#1F2023` | The page, its tables and the source panel |
| `raised` | `#FFFFFF` | `#353638` | Menus, popovers, dialogs |
| `hover` | `#E8E8ED` | `#3B3B3F` | Row or control under the pointer, never the selected state |
| `scrim` | `#17171F` at 35% | black at 55% | Over the page, behind a dialog |
| `rule` | `#000014` at 10% | `#FFFFFF` at 10% | Thin lines, borders of buttons, lists and the page |
| `rule-strong` | `#82828E` | `#868692` | Borders of text fields, total lines, underline of the marker |
| `text` | `#17171F` | `#ECECF2` | Numbers and main text |
| `text-2` | `#52525C` | `#C2C2CC` | Labels, headers, units |
| `text-3` | `#676772` | `#A8A8B4` | Notes and planned areas |
| `accent` | `#404048` | `#ECECF2` | Links, focus outline, line of the selected tab, main button |
| `on-accent` | `#F4F4F7` | `#27282A` | Text on the main button |
| `close` | `#D93B3B` | `#E54545` | The button that closes the window, under the pointer |
| `on-close` | `#FFFFFF` | `#FFFFFF` | Its icon |
| `marker` | `#FFE173` | `#5E4B0E` | Only the number that is being checked |
| `positive` | `#1C6B3C` | `#74C291` | Only a signed change that the user asked to see |
| `negative` | `#A83222` | `#EE8F7F` | The same |
| `caution` | `#7A5200` | `#DDB158` | The icon of a notice, never its text or background |

Text has a contrast of at least 4.5 on every background, and `rule-strong` has at least 3. The light marker has a low contrast with the page, so a marked number also has an underline of 2 px.

Chart series have a fixed order that was checked for color blindness. A series keeps its color while it is on screen. Five is the limit. Text never has a series color.

| Slot | 1 | 2 | 3 | 4 | 5 |
| --- | --- | --- | --- | --- | --- |
| Light | `#00809A` | `#C2571A` | `#6A50B8` | `#A07F00` | `#C2417A` |
| Dark | `#0FA3BE` | `#DC6F2C` | `#9079DE` | `#B0921A` | `#DB5F92` |

## Type and space

One family, Source Sans 3, included in the app. Weight and space make the hierarchy, not a second font. All sizes use `rem`, so the text size of the system works.

| Role | Size and line | Weight |
| --- | --- | --- |
| Company name | 24 / 30 | 600 |
| Page title | 20 / 26 | 600 |
| Section | 16 / 22 | 600 |
| Body, table, field, button | 14 / 20 | 400, and 600 for totals |
| Note, unit, axis | 12.5 / 16 | 400 |

- Prose is at most 68 characters wide.
- Space has steps of 4 px: 4, 8, 12, 16, 24, 32, 48. Related things are close, and separate things are clearly apart.
- Table rows are 28 px high and controls are 32 px. A touch pointer gets 44 px.
- Corners are 6 px on controls, and 8 px on floating surfaces, the page and the source panel. Tables have square corners.
- The page and the source panel are two sheets on the frame, 6 px apart. There are no other sheets.
- Only floating surfaces have a shadow.
- Motion takes 120 ms for color and 160 ms for the source panel. There is none when the system asks for reduced motion.

## Numbers

- Every number on screen is a `Figure`: a reported value with its source, a calculated value with its formula, or a reason why there is no value. A component cannot show a plain number.
- A price always shows its day and its source. The app never fills the days between two prices. When the user typed the price, the page says so. A company without prices in the app has one sentence in place of the price field.
- Digits have equal width and align right.
- A table shows whole periods only. All its columns have the same width, and a faint edge tells that there is more.
- A total is bold and has a thin line above it. The filing says which lines are totals.
- A table states its unit once, above it, and names every currency of its numbers. Cells have no currency or unit. The exception is a table whose numbers have more than one currency: each column then says its currency under its name, and a cell says its own when its column has more than one. The list of companies does the same for the revenue.
- The app never converts money. A result that needs numbers in two currencies is missing, and it says so.
- Negative numbers use the real minus sign (U+2212), not brackets and not red. An export uses the plain hyphen.
- Percentages have one decimal and ratios have two. A per-share value has as many as the company reports, and at least two.
- An amount that is too small for the unit of the table gets decimals until its first digit shows.
- A missing value is an en dash. "n/m" means without meaning, and "n/a" means that it does not apply. All three open the reason.
- Large numbers in prose use words: "391.0 billion" in English and "391.0 mil millones" in Spanish. Never "billones" for billions.

## Window

- The smallest window is 800 by 560, and layouts work down to 480 px of width. A layout depends on the space that it has and on the size of text.
- The app draws its own title bar, as Ganbaru does, so that the window has one look. It has the name of the app and the buttons to minimize, maximize and close. It moves the window, and two clicks maximize it. Without room for the navigation, it also has the menu button, so there is never a second bar.
- A dialog blocks the page, but the buttons of the window still work.
- The navigation has words only. Without room for it, a menu button opens it.
- The source panel stands beside the page, takes 40% of the width at first, and can be resized. Without room for both, it covers the page and has a way back at the top left.
- Each capability that does not exist yet has its place in the navigation. It can receive the focus, says "Work in progress" and opens nothing.

## Checking a number

1. One click or Enter marks the number and opens the panel on the filing, already scrolled to the number, which has the same mark.
2. The panel says the words of the company, the exact value, the period, the form and its date.
3. A calculated number shows its formula with real numbers. Each input can be checked in the same way.
4. When the exact place is not known, a plain sentence says what is shown and why.
5. The arrow keys move the mark, and the panel follows after 120 ms.
6. Escape or a second click closes the panel, and the focus returns to the number.
7. A number of a source without pages, such as the CNBV, shows its tag, the name of the data file and the identifier of the fact. It has no link and no page.

The page of a filing is white in both themes, because it is a document and not part of the app.

A filing appears in parts, because a whole one would stop the window for seconds. "Previous part", "Part 3 of 40" and "Next part" are at both ends of each part, in the language of the app.

**Known limit:** the page of a filing is isolated from the app. After a click inside it, the keys go to the page until the user clicks outside it.

## Charts

- The parts are in `apps/client/src/lib/chart`. D3 calculates scales and paths, and Svelte draws the SVG.
- A chart has one unit and one axis, with three to five horizontal lines on round numbers. Lines are 2 px. The axis starts at zero when the smallest value is under half of the largest. Bars always start at zero and show one series.
- The unit stands once above the chart, for example "Billions of US dollars". A number that the chart names has four digits and a word: "391.0 billion".
- The names stand at the ends of the lines when they fit there without touching. Otherwise a list above the chart has them. Each series has its own shape besides its color, at the end of its line and beside its name.
- A missing number is a gap in the line. The app never joins the two sides.
- A forecast has a dashed line and hollow dots. Its range has a pattern of thin lines, so it does not depend on color.
- The pointer shows one note with all series of the closest period, from the largest value. A click checks the number.
- The chart is one stop of the Tab key. The left and right arrows change the period, up and down change the series, and Enter checks the number. A hidden table has the same numbers for a screen reader, except when the visible table stands below.
- A table of statements, ratios or valuation has its chart above it. A click or Space on the name of a line adds the line to the chart or removes it. A line with another unit gets its own chart, never a second axis. A line that changes its currency is drawn once for each currency, and two charts with the same lines say their unit in their name. Money of one line over quarters or years has bars, and everything else has lines.
- The user can hide these charts. The app remembers it for all tables.
- The comparison has one measure, up to five companies, one chart and one table. It places each point at its real date, and each cell shows the end of its period, because fiscal years end in different months. [measures.md](measures.md) explains the columns and "first period = 100". One sentence names the companies without a number and says why. Another one names the companies of each accounting standard when the chosen ones follow different standards.

## Explaining a term

A term with an explanation has a dotted underline. It opens a small surface that says what it is, how it is calculated, and what can mislead, in one sentence each. It never says that a value is good, bad, cheap or expensive, and never what to do.

- The pointer opens it after 400 ms, and the keyboard focus does the same. A click opens it at once if the click has no other use there. In a table with a chart, a click on a line changes the chart.
- A calculated line shows its formula with the newest numbers of the company. A reported line has no formula.
- A press, Escape or a scroll of the term closes it. The pointer can go from the term to the text.
- The accounting standard of a company stands under its name as one word with an explanation.
- A new measure, ratio, method or form needs an explanation in both languages. A test finds a missing one, and words that judge a value.

## Behavior

- A selected state is a check mark or a line in `accent`, never only a background.
- A text field has no outline on focus. Everything else has one of 2 px for the keyboard only.
- Menus and popovers stay inside the window, close with Escape, a click outside or a second press, and return the focus.
- Loading shows nothing for 200 ms, and then the shape of the table. There is no spinner and no word "Loading".
- A pending button keeps its label and its width.
- An error is one plain sentence with an action. It says what happened and what still works.
- To be offline is normal, not an error.
- Without a list of companies, the app asks for it every 5 seconds. "Try again" stays busy for at least 600 ms, so a try that fails at once can be seen.
- Text and numbers can be selected. Copied cells work in a spreadsheet.
- Controls are our own parts from `apps/client/src/lib/parts`, never the native `select` or `window.confirm`. `/src/dev/parts.html` of the development server shows them all.

## Words

- Sentence case, short verbs, and the same word for the same thing.
- No system words such as "sync", "fetch" or "index".
- A heading has no description below it.
- Spanish is written as Spanish for a reader in Mexico, with the accounting terms of Mexican companies, and not translated word by word.

## Looking at the result

Nobody can judge a screen from its code. `pnpm run shots` saves each screen at three widths, in both themes and languages, also with text at 200%. Look at them after each change, and add a new screen to `apps/client/tests/browser/screens.ts`.
