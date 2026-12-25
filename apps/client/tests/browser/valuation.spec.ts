import { expect, type Page, test } from "@playwright/test";
import findProblems from "./axe";
import { choose } from "./company";
import { putCompanies } from "./list";
import { openValuation, TYPED_PRICE, typePrice } from "./valuation";

const price = (page: Page, value: string) => page.getByRole("button", { name: `Price of NFLX ${value}` });
const field = (page: Page) => page.getByRole("textbox", { name: "Newer price of NFLX" });
const use = (page: Page) => page.getByRole("button", { name: "Use this price" });

test("the newest price has its day, its source and the market value", async ({ page }) => {
  await openValuation(page, "Netflix");
  await expect(price(page, "60.93")).toBeVisible();
  await expect(page.getByText("Closing price of 27 Nov 2026, from the SEC")).toBeVisible();
  await expect(page.getByRole("button", { name: "Market value 250,198" })).toBeVisible();
  await expect(page.getByText("millions of US dollars", { exact: true })).toBeVisible();
});

test("the source of a price names the file and the row", async ({ page }) => {
  await openValuation(page, "Netflix");
  await price(page, "60.93").click();
  const panel = page.getByRole("complementary", { name: "Source" });
  await expect(panel.getByText("this one is of 30 Nov 2026")).toBeVisible();
  await expect(panel.getByRole("link", { name: "Open at the SEC" })).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
  await expect(price(page, "60.93")).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("Escape");
  await expect(price(page, "60.93")).toBeFocused();
});

test("the market value leads to the price and to the count of shares", async ({ page }) => {
  await openValuation(page, "Netflix");
  await page.getByRole("button", { name: "Market value 250,198" }).click();
  const panel = page.getByRole("complementary", { name: "Source" });
  await panel.getByRole("button", { name: /4,106,325,903/u }).click();
  await expect(panel.locator("iframe")).toBeVisible();
});

test("a typed price is used until the user removes it", async ({ page }) => {
  await openValuation(page, "Netflix");
  await typePrice(page);
  await expect(price(page, "123.45")).toBeVisible();
  await expect(page.getByText("Price that you typed for 23 Dec 2026")).toBeVisible();
  await expect(page.getByRole("button", { name: "Market value 506,926" })).toBeVisible();
  expect(await findProblems(page)).toEqual([]);

  await price(page, "123.45").click();
  await expect(page.getByText("You typed this price. It is only on this device.")).toBeVisible();
  await page.keyboard.press("Escape");

  await page.reload();
  await openValuation(page, "Netflix");
  await expect(price(page, "123.45")).toBeVisible();
  await expect(field(page)).toHaveValue("123.45");

  await page.getByRole("button", { name: "Remove the typed price" }).click();
  await expect(price(page, "60.93")).toBeVisible();
  await expect(field(page)).toHaveValue("");
  await expect(page.getByRole("button", { name: "Remove the typed price" })).toBeHidden();
});

test("a text that is not a price says what to write", async ({ page }) => {
  await openValuation(page, "Netflix");
  await expect(page.getByText("Write a number such as 123.45.")).toBeHidden();
  await field(page).fill("1,5");
  await use(page).click();
  await expect(page.getByText("Write a number such as 123.45.")).toBeVisible();
  await expect(field(page)).toBeFocused();
  expect(await findProblems(page)).toEqual([]);
  await expect(price(page, "60.93")).toBeVisible();
  await field(page).fill("150");
  await expect(page.getByText("Write a number such as 123.45.")).toBeHidden();
});

test("a price that the core refuses changes nothing", async ({ page }) => {
  await openValuation(page, "Netflix");
  // The core of the tests knows only one price.
  await field(page).fill("99");
  await use(page).click();
  await expect(page.getByText("The app cannot use this price for this day.")).toBeVisible();
  await expect(price(page, "60.93")).toBeVisible();
  await expect(field(page)).toHaveValue("99");
});

test("the days are the weekdays after the newest price", async ({ page }) => {
  await openValuation(page, "Netflix");
  await page.getByRole("combobox", { name: "Day" }).click();
  const days = page.getByRole("option");
  await expect(days.first()).toHaveText("24 Dec 2026");
  await expect(days.last()).toHaveText("30 Nov 2026");
  await expect(days).toHaveCount(19);
});

test("a company without a price still takes a typed one", async ({ page }) => {
  await openValuation(page, "Apple");
  await expect(page.getByText("The app has no price of this company.")).toBeVisible();
  await choose(page, "Day", TYPED_PRICE.day);
  await page.getByRole("textbox", { name: "Price of AAPL" }).fill(TYPED_PRICE.value);
  await use(page).click();
  await expect(page.getByRole("button", { name: "Price of AAPL 123.45" })).toBeVisible();
});

test("new data of the company does not clear what the user types", async ({ page }) => {
  await openValuation(page, "Netflix");
  await choose(page, "Day", TYPED_PRICE.day);
  await field(page).fill("98.7");
  await putCompanies(page, [
    {
      id: "nflx",
      ready: true,
      profile: null,
      size: 0,
      done: 0,
      used: 1,
      revision: "newer",
      step: { name: "idle" },
    },
  ]);
  await expect(field(page)).toHaveValue("98.7");
  await expect(page.getByRole("combobox", { name: "Day" })).toHaveText(TYPED_PRICE.day);
});
