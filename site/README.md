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
the `support@dekki.example` placeholder until the mailbox is
provisioned — the site does not invent a real address.

Deliberate placeholders, all documented on the pages themselves:

- **Store badges** are "coming soon" text with no links: the apps are
  not listed yet, and the site must not link to store pages that don't
  exist.
- The **API docs** link points at the public protobuf API in the repo
  (`api/dekki/card/v1`); it moves to the published API docs when #33
  lands.
- The **deletion page** describes the shipped in-app flow (Settings →
  **Delete account** for signed-in players, **Clear guest data** for
  guests, with a still-finishing deletion resuming the same recorded
  request) and keeps email as the web path. Self-serve deletion
  started from the page itself is not available — the static site
  ships no JavaScript and cannot sign anyone in (sign-in providers
  are gated under #69) — and the page says so.

The **Play** button points at `https://play.dekki.games`, live since
Dec 5 2026 (#61); lychee checks it like any other link.

## Checks

```sh
npm run check   # build + repo-link check + pa11y-ci accessibility check (WCAG2AA)
```

CI (`.github/workflows/site.yml`) builds the site and runs:

- **lychee** — link check over the built HTML (`lychee.toml` excludes
  only the `github.com/.../blob/main/...` links — see below). Needs the
  lychee binary locally; see the workflow for the pinned action version.
- **check-repo-links** — `scripts/check-repo-links.mjs` verifies every
  `github.com/markjen/dekki/blob/main/...` link in the built HTML
  against the checkout (the file must exist; a `#fragment` on a
  Markdown file must match one of its headings). GitHub answers
  automated checks of blob pages with 503, so lychee cannot check
  those links; they are excluded from lychee and covered here instead.
- **pa11y-ci** — accessibility check (WCAG2AA) over every page
  (`.pa11yci.json`), served from the built output.

## Hosting

Live since Dec 5 2026 (#61, #62): the apex domain `dekki.games`
serves this site from its own Firebase Hosting site `dekki-landing`
(not the web app's `dekki-prod` site) — see
`infra/envs/production/landing.tf`. The apex custom domain moved off
`dekki-prod` when the site landed; the apex A record is unchanged
and `play.dekki.games` still serves the Flutter app.

- **Config:** `site/firebase.json` pins the `dekki-landing` site and
  the `_site` output directory, with HSTS + a strict CSP (the site
  ships no JavaScript: `script-src 'none'`) and `cleanUrls`.
- **Deploy:** `.github/workflows/site-deploy-prod.yml` builds the
  site and runs `firebase deploy --only hosting` against
  `dekki-prod` on push to main touching the site content, as
  `dekki-deploy-production` via the github-deploy WIF provider
  (admitted in `infra/bootstrap/main.tf`, like `web-deploy-prod.yml`).
  PRs never deploy to production — `site.yml` builds + checks only.
- **Staging preview on PRs:** `.github/workflows/site-preview.yml`
  builds the PR head and deploys it to a Firebase Hosting preview
  channel `pr-<number>` on the `dekki-landing` site, posting the URL
  as a PR comment; channels expire 7 days after creation. It runs as
  `pull_request_target` (the WIF provider admits only
  `refs/heads/main`) and splits the work across two jobs so the
  deploy identity is never exercised from PR code: the build job has
  no GCP credentials, and the deploy job checks out `main` and
  deploys only the prebuilt artifact under `main`'s `firebase.json`.
  Same-repo PRs only; fork PRs get no preview. The WIF provider
  condition and the `deploy_site_preview_wif` service-account
  binding in `infra/bootstrap/main.tf` admit `site-preview.yml`
  (same pattern as `deploy_site_prod_wif`), so the deploy job
  authenticates as `dekki-deploy-production` and posts the preview
  URL.
- **Verify:** `https://dekki-landing.web.app/` always serves the new
  release; `https://dekki.games/` serves it once the custom domain
  has moved and its certificate has provisioned (usually within a
  few hours, up to 24 after the move).
