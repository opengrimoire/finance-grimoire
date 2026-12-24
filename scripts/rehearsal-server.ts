import { createReadStream } from "node:fs";
import { stat } from "node:fs/promises";
import {
  type IncomingMessage,
  type RequestListener,
  type Server,
  type ServerResponse,
  createServer,
} from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";

/** Only this device can reach the server. */
const HOST = "127.0.0.1";
/** The same paths as in `crates/fg-updates/src/source.rs`. */
const PAGE = "/page/";
const RELEASES = "/releases/download/";
/** One folder and one file, such as `batch-1/aapl-1-facts.parquet`. A name never starts with a dot. */
const FILE = /^[\w-][\w.-]*\/[\w-][\w.-]*$/u;
const RANGE = /^bytes=(\d+)-$/u;

/** The folders that the server shows. */
export interface Folders {
  /** The page with the signed list. */
  page: string;
  /** The data files, with one folder for each batch. */
  published: string;
}

/** A server that runs. */
export interface Rehearsal {
  /** The address for `FG_TEST_SERVER`. */
  address: string;
  close: () => Promise<void>;
}

function refuse(response: ServerResponse, status: number): void {
  response.writeHead(status, { "content-length": 0 }).end();
}

/** Sends one file, or the rest of it. */
async function send(
  request: IncomingMessage,
  response: ServerResponse,
  folder: string,
  name: string,
): Promise<void> {
  const file = path.join(folder, name);
  const found = FILE.test(name) ? await stat(file).catch(() => null) : null;
  if (found === null || !found.isFile()) {
    refuse(response, 404);
    return;
  }
  const range = RANGE.exec(request.headers.range ?? "");
  const start = Number(range?.[1] ?? 0);
  const size = String(found.size);
  const last = String(found.size - 1);
  if (range !== null && start >= found.size) {
    response.writeHead(416, { "content-range": `bytes */${size}`, "content-length": 0 }).end();
    return;
  }
  const headers = { "accept-ranges": "bytes", "content-length": found.size - start };
  if (range === null) response.writeHead(200, headers);
  else
    response.writeHead(206, {
      ...headers,
      "content-range": `bytes ${String(start)}-${last}/${size}`,
    });
  const content = createReadStream(file, { start });
  content.on("error", (error) => response.destroy(error));
  response.on("close", () => content.destroy());
  content.pipe(response);
}

async function listen(listener: RequestListener, port: number): Promise<Server> {
  const server = createServer(listener);
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, HOST, resolve);
  });
  return server;
}

function addressOf(server: Server): string {
  const { port } = server.address() as AddressInfo;
  return `http://${HOST}:${String(port)}`;
}

async function close(server: Server): Promise<void> {
  const closed = new Promise<void>((resolve) =>
    server.close(() => {
      resolve();
    }),
  );
  server.closeAllConnections();
  await closed;
}

/**
 * Serves the data with the paths of GitHub Pages and GitHub Releases.
 *
 * GitHub answers the download of a release with a temporary address at another host. So a second server has
 * the data files, and the first one only leads to it.
 */
export async function serve(folders: Folders, port: number): Promise<Rehearsal> {
  const storage = await listen((request, response) => {
    const { pathname } = new URL(request.url ?? "/", `http://${HOST}`);
    void send(request, response, folders.published, pathname.slice(1));
  }, 0);
  const front = await listen((request, response) => {
    const { pathname } = new URL(request.url ?? "/", `http://${HOST}`);
    if (pathname.startsWith(PAGE)) {
      void send(request, response, folders.page, pathname.slice(PAGE.length));
    } else if (pathname.startsWith(RELEASES)) {
      const target = `${addressOf(storage)}/${pathname.slice(RELEASES.length)}?temporary=key`;
      response.writeHead(302, { location: target, "content-length": 0 }).end();
    } else {
      refuse(response, 404);
    }
  }, port).catch(async (error: unknown) => {
    await close(storage);
    throw error;
  });
  return {
    address: `${addressOf(front)}/`,
    close: async () => {
      await Promise.all([close(front), close(storage)]);
    },
  };
}
