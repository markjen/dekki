// Verify the self-referential GitHub blob links in the built site.
//
// GitHub answers automated checks of blob pages
// (github.com/.../blob/...) with 503, so lychee cannot check them
// (they are excluded in site/lychee.toml). These links all point at
// files in this same repository, so instead of fetching them we
// verify them against the checkout: the file must exist, and a
// `#fragment` on a Markdown file must match one of the file's
// headings (GitHub slug rules).
//
// Usage: node scripts/check-repo-links.mjs [site-dir]
//   Defaults to the built output in _site/.

import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const REPO_ROOT = join(SITE_ROOT, "..");
const SITE_DIR = resolve(process.argv[2] ?? join(SITE_ROOT, "_site"));
const BLOB_PREFIX = "https://github.com/markjen/dekki/blob/main/";

if (!existsSync(SITE_DIR)) {
  console.error(`Site output ${SITE_DIR} does not exist — run \`npm run build\` first.`);
  process.exit(1);
}

function* htmlFiles(dir) {
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) yield* htmlFiles(path);
    else if (entry.endsWith(".html")) yield path;
  }
}

// GitHub heading slug: lowercase, drop punctuation, spaces become
// hyphens; duplicate headings get -1, -2, ... suffixes.
function headingSlugs(markdown) {
  const slugs = new Set();
  const seen = new Map();
  for (const line of markdown.split("\n")) {
    const match = line.match(/^#{1,6}\s+(.+?)\s*#*\s*$/);
    if (!match) continue;
    let slug = match[1]
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\- ]/gu, "")
      .replace(/ /g, "-");
    const count = seen.get(slug) ?? 0;
    seen.set(slug, count + 1);
    if (count > 0) slug = `${slug}-${count}`;
    slugs.add(slug);
  }
  return slugs;
}

const links = new Map(); // url -> first file that uses it
for (const file of htmlFiles(SITE_DIR)) {
  const html = readFileSync(file, "utf8");
  for (const match of html.matchAll(
    /href="(https:\/\/github\.com\/markjen\/dekki\/blob\/main\/[^"]+)"/g,
  )) {
    const url = match[1];
    if (!links.has(url)) links.set(url, file);
  }
}

const errors = [];
for (const [url, usedIn] of [...links.entries()].sort()) {
  const rest = url.slice(BLOB_PREFIX.length);
  const [path, fragment] = rest.split("#", 2);
  const decoded = decodeURIComponent(path);
  const abs = join(REPO_ROOT, decoded);
  let stat = null;
  try {
    stat = statSync(abs);
  } catch {
    stat = null;
  }
  if (!stat?.isFile()) {
    errors.push(`${url} (linked from ${usedIn}): no such file in the repo: ${decoded}`);
    continue;
  }
  if (fragment && decoded.endsWith(".md")) {
    const slugs = headingSlugs(readFileSync(abs, "utf8"));
    if (!slugs.has(fragment)) {
      errors.push(
        `${url} (linked from ${usedIn}): no heading with slug #${fragment} in ${decoded}`,
      );
    }
  }
}

if (errors.length > 0) {
  console.error(`Repo-link check failed (${errors.length} broken):`);
  for (const error of errors) console.error(`  ${error}`);
  process.exit(1);
}
console.log(
  `Repo-link check passed: ${links.size} github.com blob links resolve in this repo.`,
);
