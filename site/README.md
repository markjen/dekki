# Dekki public info site

A small, fast static site for the apex domain: what Dekki is, how to
play, local play, FAQ, privacy, terms, support, account & data deletion,
a press kit, and a link to the public API docs. Issue #62.

## Generator

[Eleventy](https://www.11ty.dev/) **3.1.2**, pinned in `package.json`
with a lockfile. No JavaScript is shipped: the output is plain HTML +
CSS, so the site works with JavaScript disabled. No cookies, no
third-party requests, no analytics.

Visual direction follows Material 3 (`docs/ui-design.md`): tonal
surfaces, pill buttons, light/dark via `prefers-color-scheme`. The font
stack is system-only on purpose — loading Roboto from Google Fonts
would add a third-party request and contradict the no-tracker rule.

## Build

```sh
cd site
npm ci
npm run build   # generates content, then runs Eleventy into _site/
npm run serve   # build + serve with live reload for local editing
```

## Content sources

Hand-written pages live in `src/` (landing, local play, FAQ, deletion,
press kit). Two page groups are **generated at build time** by
`scripts/build-content.mjs` into `src/generated/` (git-ignored, never
edited by hand):

| Generated pages | Source (read-only) |
| --- | --- |
| `/how-to-play/hearts/`, `/how-to-play/holdem/`, `/how-to-play/big-two/`, `/how-to-play/euchre/` | `../docs/rules/*.md` |
| `/privacy/`, `/terms/`, `/support/` | `../docs/legal/*.md` |

The build **fails if any of the four rules files is missing**, so the
site can never publish a game whose pinned rules are absent. Relative
links in the sources are rewritten to `github.com/markjen/dekki` blob
URLs (links between legal pages become site URLs), so they keep working
on the static site.

The legal pages are built from the current drafts in `docs/legal/`.
They carry their draft-status notice and refresh when the reviewed
legal text lands (#44). The support mailbox in those drafts is still
the `support@dekki.example` placeholder until the domain (#53) and
mailbox are provisioned — the site does not invent a real address.

Deliberate placeholders, all documented on the pages themselves:

- The **Play** button points at `https://play.dekki.games`, which does
  not resolve until the domain is delegated (#53). It is excluded from
  link checking (see `lychee.toml`).
- **Store badges** are "coming soon" text with no links: the apps are
  not listed yet, and the site must not link to store pages that don't
  exist.
- The **API docs** link points at the public protobuf API in the repo
  (`api/dekki/card/v1`); it moves to the published API docs when #33
  lands.
- The **deletion page** describes the email request flow that works
  today; self-serve in-app/web deletion arrives with #97 and the page
  says so.

## Checks

```sh
npm run check   # build + repo-link check + pa11y-ci accessibility check (WCAG2AA)
```

CI (`.github/workflows/site.yml`) builds the site and runs:

- **lychee** — link check over the built HTML (`lychee.toml` excludes
  `play.dekki.games`, pending #53). Needs the lychee binary locally;
  see the workflow for the pinned action version.
- **check-repo-links** — `scripts/check-repo-links.mjs` verifies every
  `github.com/markjen/dekki/blob/main/...` link in the built HTML
  against the checkout (the file must exist; a `#fragment` on a
  Markdown file must match one of its headings). GitHub answers
  automated checks of blob pages with 503, so lychee cannot check
  those links; they are excluded from lychee and covered here instead.
- **pa11y-ci** — accessibility check (WCAG2AA) over every page
  (`.pa11yci.json`), served from the built output.

## Hosting — not in this slice

Hosting is deliberately deferred: the apex domain decision is open
(#53), so there is no Terraform in this change and no deploy step in
CI. The follow-up is: choose the host (Firebase Hosting site or bucket
+ CDN next to the web app), add `infra/modules/web/site*.tf` with a
staging preview, wire a deploy job, and drop the `play.dekki.games`
lychee exclusion once the domain resolves.
