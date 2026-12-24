import { expect, it } from "vitest";
import { Route } from "./route.svelte";

it("goes back through the views, and the same view counts once", () => {
  const route = new Route();
  route.back();
  expect(route.view).toEqual({ area: "companies" });
  route.open({ area: "company", company: "aapl" });
  route.open({ area: "company", company: "aapl" });
  route.open({ area: "settings" });
  route.back();
  expect(route.view).toEqual({ area: "company", company: "aapl" });
  route.back();
  route.back();
  expect(route.view).toEqual({ area: "companies" });
});
