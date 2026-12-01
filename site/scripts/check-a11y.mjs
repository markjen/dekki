// Accessibility check for the built site: serve _site/ on localhost,
// run pa11y-ci (WCAG2AA, see .pa11yci.json) against it, shut down.
//
// `.pa11yci.json` points at http://localhost:8080, so this script owns
// the server instead of assuming one is already running — `npm run
// check` works standalone, and CI uses this same path.
//
// Usage: node scripts/check-a11y.mjs

import { createServer } from "node:http";
import { existsSync, readFileSync, statSync } from "node:fs";
import { spawn } from "node:child_process";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SITE_DIR = join(SITE_ROOT, "_site");
const PORT = 8080;

if (!existsSync(SITE_DIR)) {
  console.error(`Site output ${SITE_DIR} does not exist — run \`npm run build\` first.`);
  process.exit(1);
}

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
};

const server = createServer((req, res) => {
  const urlPath = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
  let file = resolve(join(SITE_DIR, urlPath));
  if (!file.startsWith(SITE_DIR)) {
    res.writeHead(400).end();
    return;
  }
  try {
    if (statSync(file).isDirectory()) file = join(file, "index.html");
  } catch {
    // Fall through to the 404 below.
  }
  if (!existsSync(file) || !statSync(file).isFile()) {
    const notFound = join(SITE_DIR, "404.html");
    res.writeHead(404, { "content-type": TYPES[".html"] });
    res.end(existsSync(notFound) ? readFileSync(notFound) : "Not found");
    return;
  }
  res.writeHead(200, {
    "content-type": TYPES[extname(file)] ?? "application/octet-stream",
  });
  res.end(readFileSync(file));
});

server.on("error", (error) => {
  if (error.code === "EADDRINUSE") {
    console.error(
      `Port ${PORT} is already in use — stop whatever is serving there and retry.`,
    );
  } else {
    console.error(error);
  }
  process.exit(1);
});

server.listen(PORT, "127.0.0.1", () => {
  const bin = join(SITE_ROOT, "node_modules", ".bin", "pa11y-ci");
  const child = spawn(existsSync(bin) ? bin : "pa11y-ci", [
    "--config",
    ".pa11yci.json",
  ], { cwd: SITE_ROOT, stdio: "inherit" });
  child.on("error", (error) => {
    console.error(error);
    server.close(() => process.exit(1));
  });
  child.on("exit", (code) => {
    server.close(() => process.exit(code ?? 1));
  });
});
