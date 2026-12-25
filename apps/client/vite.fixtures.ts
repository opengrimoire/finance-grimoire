import { existsSync, readFileSync } from "node:fs";
import type { ServerResponse } from "node:http";
import { fileURLToPath } from "node:url";
import { zstdDecompressSync } from "node:zlib";
import type { Connect, Plugin } from "vite";
import tauri from "./src-tauri/tauri.conf.json" with { type: "json" };

/** These must match the routes in `src/lib/backend/fixtures.ts`. */
const PAGES_ROUTE = "/filing/";
const PARTS_ROUTE = "/parts/";
const NUMBERS_ROUTE = "/numbers/";
const FORECASTS_ROUTE = "/forecasts/";
const COMPANY = /^[a-z][a-z0-9-]*$/u;
const fixtures = new URL("fixtures/", import.meta.url);
const POLICY = "Content-Security-Policy";
/** An address without a host needs one to be read. */
const LOCAL = "http://localhost";
const style = fileURLToPath(new URL("../../crates/fg-data/src/viewer_style.css", import.meta.url));
const filingPolicy = readFileSync(new URL("src-tauri/filing-policy.txt", import.meta.url), "utf8").trim();

/** The policy of the window in a release. Only the core and the filings have another address here. */
const windowPolicy = Object.entries({
  ...tauri.app.security.csp,
  "connect-src": "'self'",
  "frame-src": "'self'",
})
  .map(([name, sources]) => `${name} ${sources}`)
  .join("; ");

/** A document with its parts in each language. The core cut it, so there is no second way to do it here. */
type Document = Readonly<Record<string, readonly string[]>>;

/** The documents of each company, by its identifier. They are read once. */
const pages = new Map<string, Readonly<Record<string, Document>>>();

/** Reads a recorded answer that is compressed, because it is large. */
function readAnswer(company: string, name: string): Buffer | undefined {
  const file = new URL(`answers/${company}/${name}.json.zst`, fixtures);
  return COMPANY.test(company) && existsSync(file) ? zstdDecompressSync(readFileSync(file)) : undefined;
}

/** Finds the document of an address such as `/aapl/0000320193-26-000026/a.htm`. */
function findDocument(path: string): Document | undefined {
  const [, company = "", name = ""] = /^\/([^/]*)\/(.*)$/u.exec(path) ?? [];
  let documents = pages.get(company);
  if (documents === undefined) {
    const answer = readAnswer(company, "pages");
    if (answer === undefined) return undefined;
    documents = JSON.parse(answer.toString("utf8")) as Readonly<Record<string, Document>>;
    pages.set(company, documents);
  }
  return Object.hasOwn(documents, name) ? documents[name] : undefined;
}

function refuse(response: ServerResponse): void {
  response.statusCode = 404;
  response.end();
}

const servePage: Connect.NextHandleFunction = (request, response) => {
  const { pathname, searchParams } = new URL(request.url ?? "", LOCAL);
  const parts = findDocument(pathname)?.[searchParams.get("language") ?? "en"];
  const page = parts?.[Number(searchParams.get("part") ?? 1) - 1];
  response.setHeader(POLICY, filingPolicy);
  if (page === undefined) {
    refuse(response);
    return;
  }
  response.setHeader("Content-Type", "text/html; charset=utf-8");
  response.end(page.replace("<style></style>", () => `<style>${readFileSync(style, "utf8")}</style>`));
};

/** Answers in which part of a page a place is. The address ends with `?` and the place, or only with `?`. */
const servePart: Connect.NextHandleFunction = (request, response) => {
  const { pathname, search } = new URL(request.url ?? "", LOCAL);
  const parts = findDocument(pathname)?.["en"];
  if (parts === undefined) {
    refuse(response);
    return;
  }
  const place = decodeURIComponent(search.slice(1));
  const marks = [` id="${place}"`, ` name="${place}"`];
  const part = parts.findIndex((content) => marks.some((mark) => content.includes(mark)));
  response.setHeader("Content-Type", "application/json");
  response.end(JSON.stringify({ part: Math.max(part, 0) + 1, lost: place !== "" && part === -1 }));
};

/** Serves one of the large recorded answers of a company. */
const serveAnswer =
  (name: string): Connect.NextHandleFunction =>
  (request, response) => {
    const company = (request.url ?? "").slice(1);
    const answer = readAnswer(company, name);
    if (answer === undefined) {
      refuse(response);
      return;
    }
    response.setHeader("Content-Type", "application/json");
    response.end(answer);
  };

/** Serves the recorded numbers, and the pages of the filings as `src-tauri/src/filing_pages.rs` does. */
export function fixtureFiles(): Plugin {
  return {
    name: "fixture-files",
    apply: (_, { mode }) => mode === "fixtures",
    configureServer(server) {
      server.middlewares.use(PAGES_ROUTE, servePage);
      server.middlewares.use(PARTS_ROUTE, servePart);
      server.middlewares.use(NUMBERS_ROUTE, serveAnswer("numbers"));
      server.middlewares.use(FORECASTS_ROUTE, serveAnswer("forecast"));
    },
    // The browser tests use this server, so a style or a script that the app would block fails there too.
    configurePreviewServer(server) {
      server.middlewares.use(PAGES_ROUTE, servePage);
      server.middlewares.use(PARTS_ROUTE, servePart);
      server.middlewares.use(NUMBERS_ROUTE, serveAnswer("numbers"));
      server.middlewares.use(FORECASTS_ROUTE, serveAnswer("forecast"));
      server.middlewares.use((_, response, next) => {
        response.setHeader(POLICY, windowPolicy);
        next();
      });
    },
  };
}
