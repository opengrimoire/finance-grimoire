import { describe, expect, it } from "vitest";
import { en } from "$lib/texts/en";
import { documentName, type Form, formName, isPart, shortFormName } from "./names";

describe("names of a filing", () => {
  it("gives a form in words, and the code of an unknown one", () => {
    const sec = (form: string): Form => ({ source: "sec", form });
    expect(formName(sec("10-K"), en)).toBe("Annual report");
    expect(formName(sec("10-KT"), en)).toBe("10-KT");
    expect(formName(sec("constructor"), en)).toBe("constructor");
    expect(formName(sec("4D"), en)).toBe("4D");
    expect(formName({ source: "cnbv", form: "4D" }, en)).toBe("Fourth quarter report, audited");
  });

  it("is short with the code only where people know the forms by it", () => {
    expect(shortFormName({ source: "sec", form: "10-K" }, en)).toBe("10-K");
    expect(shortFormName({ source: "cnbv", form: "1" }, en)).toBe("First quarter report");
  });

  it("names the documents", () => {
    const document = { name: "a.htm", type: "10-K", url: "", sha256: "", size: 1 };
    expect(documentName(document, "10-K", en)).toBe("Main document");
    expect(documentName({ ...document, type: "EX-13" }, "10-K", en)).toBe("Exhibit 13");
    expect(documentName({ ...document, type: "GRAPHIC" }, "10-K", en)).toBe("a.htm");
  });

  it("knows the large divisions", () => {
    expect(["Part I", "PART II. OTHER INFORMATION", "Part I : Financial"].every(isPart)).toBe(true);
    expect(["Item 1. Business", "Partners", "Part of the business"].some(isPart)).toBe(false);
  });
});
