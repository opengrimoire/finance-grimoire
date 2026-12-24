import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { zstdDecompressSync } from "node:zlib";
import type { Connect, Plugin } from "vite";
import tauri from "./src-tauri/tauri.conf.json" with { type: "json" };

const ROUTE = "/filing/";
const PAGE = /^([a-z][a-z0-9-]*)\/([\d-]{20})\/([\w-][\w.-]*)$/u;
const POLICY = "Content-Security-Policy";
const companies = fileURLToPath(new URL("fixtures/companies", import.meta.url));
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

const servePage: Connect.NextHandleFunction = (request, response) => {
  const [, company, accession, document] = PAGE.exec((request.url ?? "").slice(1)) ?? [];
  const file = path.join(companies, `${company ?? ""}/pages/${accession ?? ""}/${document ?? ""}.zst`);
  response.setHeader(POLICY, filingPolicy);
  if (document === undefined || !existsSync(file)) {
    response.statusCode = 404;
    response.end();
    return;
  }
  const page = zstdDecompressSync(readFileSync(file)).toString("utf8");
  response.setHeader("Content-Type", "text/html; charset=utf-8");
  response.end(page.replace("</head>", () => `<style>${readFileSync(style, "utf8")}</style></head>`));
};

/** Serves the pages of the recorded filings as `src-tauri/src/filing_pages.rs` does in the app. */
export function fixturePages(): Plugin {
  return {
    name: "fixture-pages",
    apply: (_, { mode }) => mode === "fixtures",
    configureServer(server) {
      server.middlewares.use(ROUTE, servePage);
    },
    // The browser tests use this server, so a style or a script that the app would block fails there too.
    configurePreviewServer(server) {
      server.middlewares.use(ROUTE, servePage);
      server.middlewares.use((_, response, next) => {
        response.setHeader(POLICY, windowPolicy);
        next();
      });
    },
  };
}
