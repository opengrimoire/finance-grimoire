import { expect, type Page, test } from "@playwright/test";
import { chooseFiling, markedNumber, numberCell, openCompany, openReported } from "./company";

/** Net sales in each annual report. The older one had no marks, so its place was found by a match. */
const SALES = [
  {
    period: "26 Sep 2026",
    report: "2026, inline",
    shown: "478,834",
    document: "aapl-20260926.htm",
  },
  {
    period: "30 Sep 2017",
    report: "2017, matched",
    shown: "229,234",
    document: "a10-k20179302017.htm",
  },
] as const;

for (const { period, report, shown, document } of SALES) {
  test(`a click on a number shows it in its filing (${report})`, async ({ page }) => {
    await openReported(page);
    await chooseFiling(page, period);
    await numberCell(page, shown).click();
    const frame = page.locator("iframe");
    await expect(frame).toHaveAttribute("sandbox", "");
    await expect(frame).toHaveAttribute("title", document);
    const marked = markedNumber(page);
    await expect(marked).toHaveText(shown);
    await expect(marked).toBeInViewport();
    await expect(marked).toHaveCSS("background-color", "rgb(255, 225, 115)");
  });
}

/** Everything that a page could try. Each attempt would ask for an address of `outside.test`. */
const HOSTILE = `<html><head>
<meta http-equiv="refresh" content="0;url=http://outside.test/refresh">
<link rel="stylesheet" href="http://outside.test/link.css">
<style>@import "http://outside.test/import.css"; body { background: url(http://outside.test/style.png) }</style>
</head><body>
<p id="text">still text</p>
<img src="http://outside.test/image.png" onerror="document.getElementById('text').textContent = 'changed'">
<iframe src="http://outside.test/frame"></iframe>
<object data="http://outside.test/object"></object>
<form action="http://outside.test/form"><button id="send">Send</button></form>
<a id="top" href="http://outside.test/top" target="_top">top</a>
<a id="new" href="http://outside.test/new" target="_blank">new</a>
<script>document.getElementById("text").textContent = "changed"; top.location = "http://outside.test/script";</script>
</body></html>`;

async function openHostilePage(page: Page): Promise<string[]> {
  const asked: string[] = [];
  await page.context().route("http://outside.test/**", async (route) => {
    asked.push(route.request().url());
    await route.abort();
  });
  // The headers stay those of the server, so the test covers the policy that the page really gets.
  await page.route("**/filing/aapl/**", async (route) => {
    await route.fulfill({ response: await route.fetch(), body: HOSTILE });
  });
  await openReported(page);
  await numberCell(page, SALES[0].shown).click();
  return asked;
}

test("a hostile page can do nothing", async ({ page }) => {
  const asked = await openHostilePage(page);
  const address = page.url();
  const frame = page.locator("iframe").first().contentFrame();
  await expect(frame.locator("#text")).toHaveText("still text");
  for (const id of ["#send", "#top", "#new"]) await frame.locator(id).click();
  // Nothing should happen, so there is no event to wait for.
  await page.waitForTimeout(500);
  await expect(frame.locator("#text")).toHaveText("still text");
  expect(asked).toEqual([]);
  expect(page.url()).toBe(address);
  expect(page.context().pages()).toHaveLength(1);
});

test("a page that never arrives does not hold up the next one", async ({ page }) => {
  await page.route(`**/filing/**/${SALES[1].document}*`, () => undefined);
  await openReported(page);
  const marked = markedNumber(page);
  await chooseFiling(page, SALES[1].period);
  await numberCell(page, SALES[1].shown).click();
  await expect(page.locator("iframe")).toHaveAttribute("title", SALES[1].document);
  await chooseFiling(page, SALES[0].period);
  await numberCell(page, SALES[0].shown).click();
  await expect(marked).toHaveText(SALES[0].shown);
  await expect(marked).toBeInViewport();
});

test("the user reads a filing part by part", async ({ page }) => {
  await openReported(page);
  await numberCell(page, SALES[0].shown).click();
  const filing = page.locator("iframe").contentFrame();
  const parts = filing.locator(".fg-parts");
  await expect(parts).toHaveText(["Part 1 of 2Next part", "Part 1 of 2Next part"]);

  // The table of contents leads to another part.
  await filing.getByRole("link", { name: "Notes to Consolidated Financial Statements" }).click();
  await expect(parts.first()).toHaveText("Previous partPart 2 of 2");
  await expect(filing.locator(":target")).toBeInViewport();

  // The way back continues where the first part ended.
  await parts.first().getByRole("link").click();
  await expect(parts.last()).toHaveText("Part 1 of 2Next part");
  await expect(parts.last()).toBeInViewport();
  await expect(parts.last()).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await parts.last().getByRole("link").click();
  await expect(parts.first()).toHaveText("Previous partPart 2 of 2");

  // Another number brings its own part back.
  await numberCell(page, SALES[0].shown).press("ArrowDown");
  const number = page.locator("td[aria-current=true]");
  await expect(number).not.toHaveText(SALES[0].shown);
  await expect(markedNumber(page)).toHaveText((await number.textContent())?.trim() ?? "none");
  await expect(markedNumber(page)).toBeInViewport();
});

test("the arrow keys go on in another filing", async ({ page }) => {
  await openCompany(page);
  const table = page.getByRole("grid");
  await table
    .getByRole("row", { name: /^Revenue/u })
    .getByRole("gridcell")
    .last()
    .click();
  const frame = page.locator("iframe");
  const documents = new Set<string | null>();
  for (let step = 0; step < 3; step += 1) {
    const number = page.locator("td[aria-current=true]");
    const shown = (await number.textContent())?.trim() ?? "none";
    await expect(markedNumber(page)).toHaveText(shown);
    await expect(markedNumber(page)).toBeInViewport();
    documents.add(await frame.getAttribute("title"));
    await page.keyboard.press("ArrowLeft");
    await expect(number).not.toHaveText(shown);
  }
  expect(documents.size).toBeGreaterThan(1);
});

test.describe("in Spanish", () => {
  test.use({ locale: "es-MX" });

  test("the links between the parts have the language of the app", async ({ page }) => {
    await openReported(page);
    await numberCell(page, SALES[0].shown).click();
    const parts = page.locator("iframe").contentFrame().locator(".fg-parts");
    await parts.first().getByRole("link", { name: "Parte siguiente" }).click();
    await expect(parts.first()).toHaveText("Parte anteriorParte 2 de 2");
  });
});

test("a move to another number adds nothing to the history", async ({ page }) => {
  await openReported(page);
  const entries = await page.evaluate(() => history.length);
  await numberCell(page, SALES[0].shown).click();
  const marked = markedNumber(page);
  await expect(marked).toHaveText(SALES[0].shown);
  for (let step = 0; step < 3; step += 1) {
    await page.keyboard.press("ArrowDown");
    const number = page.locator("td[aria-current=true]");
    const shown = (await number.count()) === 0 ? "none" : ((await number.textContent())?.trim() ?? "none");
    await expect(marked).toHaveText(shown);
  }
  expect(await page.evaluate(() => history.length)).toBe(entries);
});

test("a page that cannot be read has a sentence and still a link", async ({ page }) => {
  await page.route(`**/parts/**/${SALES[0].document}*`, (route) => route.fulfill({ status: 404 }));
  await openReported(page);
  await numberCell(page, SALES[0].shown).click();
  const source = page.getByRole("complementary", { name: "Source" });
  await expect(source).toContainText("This page cannot be read on this device.");
  await expect(page.locator("iframe")).toHaveCount(0);
  await expect(source.getByRole("link", { name: "Open at the SEC" })).toBeVisible();
});
