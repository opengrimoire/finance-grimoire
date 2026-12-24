import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { zstdDecompressSync } from "node:zlib";
import type { Plugin } from "vite";

const ROUTE = "/filing/";
const PAGE = /^([a-z][a-z0-9-]*)\/([\d-]{20})\/([\w-][\w.-]*)$/u;
const companies = fileURLToPath(new URL("fixtures/companies", import.meta.url));
const style = fileURLToPath(new URL("../../crates/fg-data/src/viewer_style.css", import.meta.url));

/** Serves the pages of the recorded filings as `src-tauri/src/filing_pages.rs` does in the app. */
export function fixturePages(): Plugin {
  return {
    name: "fixture-pages",
    apply: (_, { mode }) => mode === "fixtures",
    configureServer(server) {
      server.middlewares.use(ROUTE, (request, response) => {
        const [, company, accession, document] = PAGE.exec((request.url ?? "").slice(1)) ?? [];
        const file = path.join(companies, `${company ?? ""}/pages/${accession ?? ""}/${document ?? ""}.zst`);
        response.setHeader(
          "Content-Security-Policy",
          "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; sandbox",
        );
        if (document === undefined || !existsSync(file)) {
          response.statusCode = 404;
          response.end();
          return;
        }
        const page = zstdDecompressSync(readFileSync(file)).toString("utf8");
        response.setHeader("Content-Type", "text/html; charset=utf-8");
        response.end(page.replace("</head>", () => `<style>${readFileSync(style, "utf8")}</style></head>`));
      });
    },
  };
}
