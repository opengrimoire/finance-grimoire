import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { zstdDecompressSync } from "node:zlib";
import type { Connect, Plugin } from "vite";
import tauri from "./src-tauri/tauri.conf.json" with { type: "json" };

const ROUTE = "/filing/";
const PAGE = /^aapl\/([\d-]{20}\/[\w-][\w.-]*)$/u;
const POLICY = "Content-Security-Policy";
const pages = readArchive(readFileSync(new URL("fixtures/companies/aapl/aapl-1-pages.tar", import.meta.url)));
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

/** Reads the files of a `tar` by name. The parts of a header have fixed places. */
function readArchive(archive: Buffer): ReadonlyMap<string, Buffer> {
  const block = 512;
  const files = new Map<string, Buffer>();
  let start = 0;
  while (archive[start]) {
    const name = archive.toString("latin1", start, start + 100).replace(/\0.*$/u, "");
    const size = Number.parseInt(archive.toString("latin1", start + 124, start + 135), 8);
    const content = start + block;
    files.set(name, archive.subarray(content, content + size));
    start = content + Math.ceil(size / block) * block;
  }
  return files;
}

const servePage: Connect.NextHandleFunction = (request, response) => {
  const [, name] = PAGE.exec((request.url ?? "").slice(1)) ?? [];
  const file = pages.get(`${name ?? ""}.zst`);
  response.setHeader(POLICY, filingPolicy);
  if (file === undefined) {
    response.statusCode = 404;
    response.end();
    return;
  }
  const page = zstdDecompressSync(file).toString("utf8");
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
