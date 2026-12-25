import { expect, type Page, test } from "@playwright/test";
import { choose, markedNumber, openCompany } from "./company";

const panel = (page: Page) => page.getByRole("complementary", { name: "Source" });
const formula = (page: Page) => panel(page).getByRole("list", { name: "How it is calculated" });

test("a calculated number leads through its parts to the filing, and back", async ({ page }) => {
  await openCompany(page);
  await choose(page, "Periods", "Last 12 months");
  const cell = page
    .getByRole("row", { name: /^Gross profit/u })
    .getByRole("gridcell")
    .last();
  await cell.click();
  // Twelve months are four quarters and the result.
  await expect(formula(page).getByRole("listitem")).toHaveCount(5);
  await expect(formula(page)).toContainText("plus");

  await formula(page).getByRole("button").first().press("Enter");
  const trail = panel(page).getByRole("navigation", { name: "Way to this number" });
  await expect(trail.getByRole("button", { name: "Gross profit" })).toBeFocused();
  await expect(formula(page).getByRole("listitem")).toHaveCount(3);
  await expect(formula(page)).toContainText("minus");
  await formula(page).getByRole("button").first().click();
  await expect(markedNumber(page)).toBeVisible();
  await expect(trail.getByRole("button")).toHaveCount(2);

  await trail.getByRole("button").first().click();
  await expect(trail).toHaveCount(0);
  await expect(formula(page).getByRole("button").first()).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
  await expect(cell).toBeFocused();
});

test("a number that filings give with other values shows each of them", async ({ page }) => {
  await openCompany(page);
  const shares = page.getByRole("row", { name: /^Basic average shares/u });
  await shares
    .getByRole("gridcell", { name: /with other versions/u })
    .first()
    .click();
  await expect(panel(page)).toContainText("Other filings give another number:");
  await expect(panel(page)).toContainText(/10-Q, filed/u);
  await expect(markedNumber(page)).toBeVisible();
  const other = panel(page).getByRole("listitem").getByRole("button");
  const text = await other.locator("span").last().textContent();
  await other.click();
  await expect(panel(page).getByRole("navigation")).toBeVisible();
  expect(text).not.toBeNull();
});

test("shares from before a split say how they were changed", async ({ page }) => {
  await openCompany(page, "Netflix");
  await choose(page, "Periods", "Years");
  await page
    .getByRole("row", { name: /^Basic average shares/u })
    .getByRole("gridcell")
    .first()
    .click();
  await expect(formula(page)).toContainText("times");
  await formula(page)
    .getByRole("button", { name: /New shares for each old share/u })
    .click();
  await expect(panel(page)).toContainText(
    "The company split its shares after the filing with the other number",
  );
  await expect(panel(page).getByRole("link", { name: "Open at the SEC" })).toHaveAttribute(
    "href",
    /^https:\/\/www\.sec\.gov\//u,
  );
});
