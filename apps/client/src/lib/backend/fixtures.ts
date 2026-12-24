import { type Backend, pageAddress } from "./backend";
import type { Schema } from "./schema";
import { ANSWERS } from "./types";

const answers = import.meta.glob<unknown>("../../../fixtures/answers/**/*.json", { import: "default" });

async function read<T>(name: string, schema: Schema<T>): Promise<T> {
  const load = answers[`../../../fixtures/answers/${name}.json`];
  if (!load) throw new Error(`There is no recorded answer for ${name}`);
  return schema(await load(), name);
}

/** Answers that the core gave before. They serve tests and screenshots, and are never in a release. */
export const fixtureBackend: Backend = {
  companies: () => read("companies", ANSWERS.companies),
  filings: (company) => read(`${company}/filings`, ANSWERS.filings),
  reportedStatements: (company, statement) => read(`${company}/${statement}`, ANSWERS.reported_statements),
  pageAddress: (company, place) => pageAddress("/filing/", company, place),
};
