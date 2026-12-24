import { describe, expect, it } from "vitest";
import { type ListState } from "$lib/backend";
import { ANSWERS } from "$lib/backend/types";
import { canRetry, noticeOf } from "./notice";

const good = { version: 3, expires: "2027-03-24T00:00:00Z", expired: false, revoked: false };
const state = (list: Partial<typeof good> | null, problem: ListState["problem"]): ListState => ({
  list: list && { ...good, ...list },
  problem,
});

describe("the notice about the list of data", () => {
  it("is quiet without a network as long as the list is good", () => {
    for (const problem of [null, "connection", "server"] as const)
      expect(noticeOf(state({}, problem))).toBeUndefined();
    expect(noticeOf(state(null, null))).toBeUndefined();
  });

  it("asks for a network on a device without a list", () => {
    expect(noticeOf(state(null, "connection"))).toBe("connection");
    expect(noticeOf(state(null, "server"))).toBe("server");
  });

  it("says that a list is too old or was withdrawn, also without a network", () => {
    expect(noticeOf(state({ expired: true }, "connection"))).toBe("expired");
    expect(noticeOf(state({ expired: true, revoked: true }, "connection"))).toBe("revoked");
  });

  it("always shows a problem with the new list", () => {
    for (const problem of ["expired", "older", "signature", "newer_app", "content", "disk"] as const)
      expect(noticeOf(state({}, problem))).toBe(problem);
  });

  it("can name every problem of the core", () => {
    const problems = [
      ...["no_source", "other_app", "connection", "server", "expired"],
      ...["older", "signature", "newer_app", "content", "disk", "space", "revoked", "damaged"],
    ];
    for (const problem of problems)
      expect(noticeOf(ANSWERS.refresh_list({ list: null, problem }, "answer"))).toBe(problem);
  });

  it("offers another try only when it can help", () => {
    expect(canRetry("connection")).toBe(true);
    expect(canRetry("newer_app")).toBe(false);
    expect(canRetry("no_source")).toBe(false);
  });
});
