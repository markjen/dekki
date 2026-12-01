// Generate the site's rules and legal pages from the repository sources.
//
// Sources (read-only — this script never writes outside site/src/generated):
//   ../docs/rules/{hearts,holdem,big-two,euchre}.md  -> src/generated/how-to-play/*.md
//   ../docs/legal/{privacy,terms,support}.md        -> src/generated/legal/*.md
//
// The build FAILS if any of the four rules files is missing, so the site
// can never publish a game whose pinned rules are absent. Legal pages are
// built from the current drafts in docs/legal/; they refresh when #44
// lands the reviewed legal text.
//
// Relative links in the sources point at the repository (spec/, api/,
// docs/). They are rewritten to github.com/markjen/dekki blob URLs so
// they keep working on the static site; links between legal pages are
// rewritten to the site's own URLs.

import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const SITE_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const REPO_ROOT = join(SITE_ROOT, "..");
const OUT_ROOT = join(SITE_ROOT, "src", "generated");

const REPO_BLOB = "https://github.com/markjen/dekki/blob/main";

const GAMES = [
  { slug: "hearts", file: "hearts.md", title: "Hearts" },
  { slug: "holdem", file: "holdem.md", title: "Texas Hold'em" },
  { slug: "big-two", file: "big-two.md", title: "Big Two" },
  { slug: "euchre", file: "euchre.md", title: "Euchre" },
];

const LEGAL = [
  { slug: "privacy", file: "privacy.md", title: "Privacy Policy" },
  { slug: "terms", file: "terms.md", title: "Terms of Service" },
  { slug: "support", file: "support.md", title: "Support" },
];

// Rewrite a relative link target found in a source document.
// `fromDir` is the source file's directory relative to the repo root
// (e.g. "docs/rules" or "docs/legal").
function rewriteLink(target, fromDir) {
  const [path, anchor] = target.split("#", 2);
  const suffix = anchor ? `#${anchor}` : "";
  if (!path) return target; // anchor-only link: leave alone
  if (/^[a-z][a-z0-9+.-]*:/i.test(path) || path.startsWith("/")) return target;

  // Links between legal pages become site URLs.
  if (fromDir === "docs/legal") {
    const legalPage = LEGAL.find((p) => p.file === path);
    if (legalPage) return `/${legalPage.slug}/${suffix}`;
  }

  // Every other relative link points into the repo; resolve it against
  // the source directory and point at the file on GitHub.
  const parts = fromDir.split("/").filter(Boolean);
  for (const segment of path.split("/")) {
    if (segment === "." || segment === "") continue;
    if (segment === "..") parts.pop();
    else parts.push(segment);
  }
  const repoPath = parts.join("/");
  // Markdown sources link to their .md page on GitHub.
  return `${REPO_BLOB}/${repoPath}${suffix}`;
}

function rewriteLinks(markdown, fromDir) {
  return markdown.replace(
    /\[([^\]]*)\]\(([^)\s]+)\)/g,
    (match, text, target) => `[${text}](${rewriteLink(target, fromDir)})`,
  );
}

function splitTitle(markdown, fallbackTitle) {
  // The source H1 becomes the page title; the body keeps the rest.
  const match = markdown.match(/^#\s+(.+?)\s*\n/);
  if (!match) return { title: fallbackTitle, body: markdown };
  return { title: match[1].trim(), body: markdown.slice(match[0].length) };
}

function generate(sourcePath, outPath, permalink, banner, fallbackTitle, fromDir) {
  let markdown;
  try {
    markdown = readFileSync(sourcePath, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") {
      throw new Error(
        `Missing required source ${sourcePath} — the site build refuses to publish without it.`,
      );
    }
    throw error;
  }
  const { title, body } = splitTitle(markdown, fallbackTitle);
  const frontMatter = [
    "---",
    `layout: base.njk`,
    `title: ${JSON.stringify(title)}`,
    `permalink: ${permalink}`,
    "---",
    "",
  ].join("\n");
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, `${frontMatter}${banner}${rewriteLinks(body, fromDir)}`);
}

rmSync(OUT_ROOT, { recursive: true, force: true });

for (const game of GAMES) {
  const source = join(REPO_ROOT, "docs", "rules", game.file);
  // A missing rules file must fail the build: generate() throws on ENOENT.
  generate(
    source,
    join(OUT_ROOT, "how-to-play", `${game.slug}.md`),
    `/how-to-play/${game.slug}/`,
    `> **How Dekki plays it.** This page is generated from the pinned rules in ` +
      `[docs/rules/${game.file}](${REPO_BLOB}/docs/rules/${game.file}). ` +
      `If this page and the game disagree, the pinned rules win.\n\n`,
    `How to play ${game.title}`,
    "docs/rules",
  );
}

for (const page of LEGAL) {
  generate(
    join(REPO_ROOT, "docs", "legal", page.file),
    join(OUT_ROOT, "legal", `${page.slug}.md`),
    `/${page.slug}/`,
    `> **Source.** This page is generated from the draft in ` +
      `[docs/legal/${page.file}](${REPO_BLOB}/docs/legal/${page.file}). ` +
      `The drafts are pending legal review (issue #44) and will be refreshed here when the reviewed text lands.\n\n`,
    page.title,
    "docs/legal",
  );
}

console.log(
  `Generated ${GAMES.length} how-to-play pages and ${LEGAL.length} legal pages into src/generated/`,
);
