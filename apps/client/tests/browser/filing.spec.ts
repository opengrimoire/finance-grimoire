import { expect, type Page, test } from "@playwright/test";

/** Net sales in each annual report. The older one had no marks, so its place was found by a match. */
const SALES = [
  {
    table: 0,
    report: "2026, inline",
    value: "478834000000",
    shown: "478,834",
    document: "aapl-20260926.htm",
  },
  {
    table: 2,
    report: "2017, matched",
    value: "229234000000",
    shown: "229,234",
    document: "a10-k20179302017.htm",
  },
] as const;

for (const { table, report, value, shown, document } of SALES) {
  test(`a click on a number shows it in its filing (${report})`, async ({ page }) => {
    await page.goto("/");
    await page.getByRole("table").nth(table).getByRole("button", { name: value, exact: true }).click();
    const frame = page.locator("iframe");
    await expect(frame).toHaveAttribute("sandbox", "");
    await expect(frame).toHaveAttribute("title", document);
    const marked = page.locator("iframe").contentFrame().locator(":target");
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
  await page.goto("/");
  await page.getByRole("button", { name: SALES[0].value, exact: true }).first().click();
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

test("each frame loads its page before it moves to the number", async ({ page }) => {
  const addresses: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "debug") addresses.push(message.text());
  });
  await page.addInitScript(() => {
    new MutationObserver((changes) => {
      for (const { type, target, addedNodes } of changes) {
        const frames = type === "attributes" ? [target] : [...addedNodes];
        for (const frame of frames) {
          if (frame instanceof HTMLIFrameElement) console.debug(new URL(frame.src).hash);
        }
      }
    }).observe(document, { subtree: true, childList: true, attributeFilter: ["src"] });
  });
  // The page of 2017 never arrives, so the user leaves it before it was painted.
  await page.route(`**/${SALES[1].document}`, () => undefined);
  await page.goto("/");
  const [first, second] = SALES.map(({ table, value }) =>
    page.getByRole("table").nth(table).getByRole("button", { name: value, exact: true }),
  );
  const marked = page.locator("iframe").contentFrame().locator(":target");
  await first?.click();
  await expect(marked).toHaveText(SALES[0].shown);
  await second?.click();
  await expect(page.locator("iframe")).toHaveAttribute("title", SALES[1].document);
  await first?.click();
  await expect(marked).toHaveText(SALES[0].shown);
  expect(addresses).toEqual(["", "#f-76", "", "", "#f-76"]);
});
