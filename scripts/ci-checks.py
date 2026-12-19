"""Run repository checks on GitHub Actions and summarize their performance."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
MODEL_STATE_BUDGET = {
    "AccountLink": 150,  # 92 reachable states across two tables.
    "BigTwo": 80_000,
    # BigTwo with ThreeDiamondsOpens = FALSE (Seat 2 leads with any legal combo,
    # 101,992 distinct states; #550).
    "BigTwoFreeLead": 130_000,
    # BigTwo with StopOnFirstOut = TRUE (hand stops on first seat out, remaining
    # ranked by cards left, 17,863 distinct states; #550).
    "BigTwoStopFirstOut": 25_000,
    "CardTable": 900_000,
    "CardHandling": 200_000,
    "ChipLedger": 3_500_000,
    "CommandProtocol": 6_000,
    # Computer seats (#1564): three seats, two hands of three moves,
    # 2,824 distinct states. The 5,000 budget leaves headroom for a
    # fourth seat kind or one more pacing step.
    "ComputerSeats": 5_000,
    # GameFlow grew from 65 to 483 states when the run/hand phase layer
    # (lobby -> dealing -> playing -> settled, dealer rotation, run
    # scores, pinned game) joined the stage machine (#64); parameterizing
    # the per-run seat count (2..4) and checking 4 hands took it to
    # 6,074 states. The Abort (#73) and MoveDeal admin actions took it
    # to 63,554 states: the per-run `aborts` counter (MaxAborts = 2) and
    # the new abort / move-dealer branches multiply the reachable
    # (phase, dealer, hand) combinations. The SetTurnTimer setting
    # (#581, off by default, pinned at StartHand) doubles it to 127,108
    # states locally: every reachable state exists with the timer off
    # and with it on. The 200,000 budget leaves headroom for one more
    # boolean table setting.
    "GameFlow": 200_000,
    "Hearts": 40_000,
    # HeartsMatch checks two-hand matches (Target 16, MaxHands 2):
    # score folding, the target end, the shared tie, the cap end, and
    # the left-to-right pass rotation step. 201,676 states: each distinct
    # first-hand score vector spawns a second-hand subtree. The 250,000
    # budget leaves headroom for one more score vector family.
    "HeartsMatch": 250_000,
    # Euchre: one hand, reduced 16-card deck, 14,003 states. Grew to
    # 31,557 when the defend-alone flip (#42) joined as a per-hand choice
    # (both settings in one run, plus the defenders' decide step). The
    # 45,000 budget leaves headroom for a wider deal or an extra trick.
    "Euchre": 45_000,
    "HoldemBetting": 16_000,
    "HoldemPots": 11_000,
    "InviteLimits": 15_000,  # Rolling windows and join rotation, 10,300 states.
    "LocalAuthority": 4_000,
    # Grew from 6,348 to 8,664 states when the #70 account-deletion
    # extension (pending/completed deletion, tombstone, account index and
    # credentials) joined the model; the 12,000 budget leaves headroom for
    # one more deletion-related field.
    # Grew from 8,664 to 34,656 states when the #71 member-blocking
    # extension (the per-principal `blocked` relation, Block/Unblock,
    # and the both-directions Join precondition) joined the model;
    # the 40,000 budget leaves headroom for one more blocking-related
    # field.
    # Grew from 34,656 to 78,408 states when the #86 recorded hand
    # participants (the `hands` log record plus its `started` ghost)
    # joined the model; the 90,000 budget leaves headroom for one more
    # history-related field.
    "Membership": 90_000,
    # #70: the account-level deletion coordinator across tables — the
    # retirement sequence, the all-tables-committed ordering, and the
    # deferral while any hand is in progress. 96 distinct states for two
    # tables; the 500 budget leaves headroom for a third table.
    "PrivacyData": 500,
    # Presence timeouts (#75): two members, threshold 2, clock 0..5,
    # 647 distinct states locally; 2,000 leaves headroom for a third member.
    "Presence": 2_000,
    # Presence-driven leadership (#87): three members, owner + one
    # seated + one rail, 51 distinct states locally; 500 leaves
    # headroom for a fourth member.
    "PresenceLeadership": 500,
    # #288 extended the integration check to the service path: BeginHand
    # pins the starting stacks, Bet steps escrow chips one at a time,
    # Settle pays the pot credits (or the fold-win winner-takes-all),
    # Abort refunds, and Reset is refused mid-hand (the mid-hand-reset
    # alternative breaks the settled-stack invariants). 412,104 distinct
    # states locally; the 500,000 budget leaves headroom for one more
    # hand-path action.
    "SettlementIntegration": 500_000,
    # Two tables racing index-carrying commits on independent heads (#175).
    "StoreIndexes": 250_000,
    # Table activity time (#359): two instances with clocks 0..3 and up to
    # three commits, 208 distinct states locally; 2,000 leaves headroom for
    # a third instance.
    "TableActivity": 2_000,
    # TableLifecycle grew from 158,704 to 238,088 distinct states when a
    # hand start began carrying its computer-seat count (#1582,
    # MaxComputers = 1): every drafted begin request now exists with and
    # without a computer seat. 300,000 leaves headroom for one more
    # request field.
    "TableLifecycle": 300_000,
    # The leader rail move (`rail` request kind, #73 slice 2) added a third
    # host command alongside move/start: 374,056 distinct states locally.
    # The 500,000 budget leaves headroom for one more seat or player.
    "TableSeating": 500_000,
    # Game switching (#84): 499,275 states. Five seats and five
    # members (a larger Hold'em table switching to a 4-seat game, with
    # someone going to the rail), versioned drafts, stacks, run totals
    # and per-game history, bounded by MaxOps = 5. The 600,000 budget
    # leaves headroom for one more switch cycle, not a larger table.
    "TableSwitch": 600_000,
    "Timers": 500,  # 127 distinct states for the three-turn model.
    # Visibility (#55): self-composed two-trace noninterference over a
    # five-card deck, 5,760 distinct states; the 10,000 budget leaves
    # headroom for one more deal position.
    "Visibility": 10_000,
    # #291: the in-process JWKS refresh (background + forced, shared
    # key cache): 2,977 distinct states. The 5,000 budget leaves
    # headroom for one more refresh actor or failure mode.
    "KeyRefresh": 5_000,
}
STATE_COUNT = re.compile(r"([\d,]+) distinct states found, 0 states left on queue")
TLC_VIOLATION = re.compile(r"^Error: (?:Invariant|Action property|Temporal property) (\w+) is violated\.")
EXPECTED_VIOLATIONS = r"\* CI expects: "
LINK = re.compile(r"\[[^\]]+\]\(([^)]+)\)")


def _strip_code_blocks(text, strip_indented=False):
    """Drop fenced code blocks (and, for generated files, indented code blocks).

    Link-like text inside code is not a link. Indented code is stripped only
    for generated files (e.g. docs/legal/notices.md), which inline verbatim
    license texts as indented code; those texts can contain bracket-paren
    patterns that point at files inside the licensed package, not at
    repository docs. Stripping indented lines everywhere would also hide
    nested list items and list-item continuation paragraphs, which CommonMark
    writes the same way (#200 review).
    """
    kept = []
    in_fence = False
    for line in text.splitlines():
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence or (strip_indented and (line.startswith("    ") or line.startswith("\t"))):
            continue
        kept.append(line)
    return "\n".join(kept)


def check_doc_links():
    """Validate relative Markdown links in repository documentation and check skill pointers."""
    documents = [
        ROOT / "AGENTS.md",
        ROOT / "README.md",
        ROOT / "app" / "README.md",
        ROOT / "infra" / "README.md",
        *sorted((ROOT / "docs").rglob("*.md")),
        *sorted((ROOT / ".agents" / "skills").glob("**/*.md")),
        *sorted((ROOT / ".claude" / "skills").glob("**/*.md")),
    ]
    broken = []
    for skill in sorted((ROOT / ".agents" / "skills").glob("*/SKILL.md")):
        pointer = ROOT / ".claude" / "skills" / skill.parent.name / "SKILL.md"
        if not pointer.is_file():
            broken.append(f"{skill.relative_to(ROOT)} has no Claude Code pointer at {pointer.relative_to(ROOT)}")
    for doc in documents:
        # Only the generated notices file inlines third-party license text as
        # indented code; every other document keeps its indented lines checked.
        strip_indented = doc == ROOT / "docs" / "legal" / "notices.md"
        for match in LINK.finditer(_strip_code_blocks(doc.read_text(), strip_indented=strip_indented)):
            target = match[1].split("#", 1)[0]
            if target and "://" not in target and not (doc.parent / target).exists():
                broken.append(f"{doc.relative_to(ROOT)} -> {target}")
    print("\n".join(broken) if broken else f"Checked links in {len(documents)} documents")
    return bool(broken)


def check_web_cache_headers():
    """Pin the web deploy cache policy in firebase.json (#590).

    No URL in the Flutter web build output is content-hashed
    (main.dart.js, flutter_bootstrap.js, index.html served at SPA
    routes, asset manifests), so Firebase Hosting's default
    Cache-Control max-age=3600 lets a cached client keep running the
    previous build for up to an hour after a deploy. The catch-all
    header rule must therefore force browser revalidation
    (max-age=0 + must-revalidate; the ETag keeps unchanged files a
    304), while s-maxage may keep the CDN caching between deploys
    because Hosting purges the CDN on every deploy. No narrower rule
    may reintroduce a positive browser max-age.
    """
    config = json.loads((ROOT / "firebase.json").read_text())
    rules = config["hosting"]["headers"]
    problems = []
    catch_all = None
    for rule in rules:
        headers = {header["key"].lower(): header["value"] for header in rule["headers"]}
        if rule.get("source") == "**":
            catch_all = headers
        cache_control = headers.get("cache-control")
        if cache_control is None:
            continue
        directives = {
            part.strip().split("=", 1)[0].lower(): part.strip().partition("=")[2]
            for part in cache_control.split(",")
        }
        if directives.get("max-age") != "0":
            problems.append(
                f"firebase.json rule {rule.get('source')!r} Cache-Control "
                f"{cache_control!r} must set browser max-age=0 (#590)"
            )
    if catch_all is None:
        problems.append("firebase.json has no catch-all '**' header rule (#590)")
    else:
        cache_control = catch_all.get("cache-control", "")
        if "must-revalidate" not in cache_control:
            problems.append(
                f"firebase.json catch-all Cache-Control {cache_control!r} "
                "must include must-revalidate (#590)"
            )
        for key in ("content-security-policy", "strict-transport-security"):
            if key not in catch_all:
                problems.append(f"firebase.json catch-all rule lost its {key} header")
    print("\n".join(problems) if problems else "Checked web cache headers in firebase.json")
    return bool(problems)


def checked_command(label, args, report_dir, cwd=ROOT, model=None, expected_violations=None):
    started = time.monotonic()
    log = report_dir / f"{label}.log"
    with log.open("w") as output:
        result = subprocess.run(args, cwd=cwd, stdout=output, stderr=subprocess.STDOUT)
    elapsed = round(time.monotonic() - started, 2)
    lines = log.read_text().splitlines()
    passed = result.returncode == 0
    count = None
    if expected_violations is not None:
        violations = {match[1] for line in lines if (match := TLC_VIOLATION.match(line))}
        passed = result.returncode > 0 and bool(violations & expected_violations)
        if not passed:
            print(f"::error title=Unexpected TLC result::{label} expected one of "
                  f"{', '.join(sorted(expected_violations))}.")
    if model and passed:
        match = STATE_COUNT.search("\n".join(lines))
        passed = match is not None
        if match:
            count = int(match[1].replace(",", ""))
            if count > MODEL_STATE_BUDGET[model]:
                print(f"::warning title=TLC state growth::{model} explored {count:,} states. See the performance policy.")
        else:
            print(f"::error title=Incomplete TLC report::{model} did not report a completed state count.")
    print(f"{label} {'passed' if passed else 'failed'} in {elapsed:.2f}s", flush=True)
    if not passed:
        print("\n".join(lines[-50:]))
    return {"check": label, "status": "pass" if passed else "fail", "seconds": elapsed, "states": count}


def check_alternatives(report_dir, temp_dir):
    spec_dir = ROOT / "spec"
    models = sorted(
        (path.stem for path in spec_dir.glob("*.cfg") if path.with_suffix(".tla").is_file()),
        key=len, reverse=True,
    )
    results = []
    for config in sorted((spec_dir / "alternatives").glob("*.cfg")):
        label = f"tlc-alternative-{config.stem}"
        model = next((name for name in models if config.stem.startswith(name)), None)
        first_line = config.read_text().partition("\n")[0]
        header, separator, names = first_line.partition(EXPECTED_VIOLATIONS)
        expected = set(names.split()) if separator and not header else set()
        if model is None or not expected:
            print(f"::error title=Invalid TLC alternative::{config.name} needs a matching model and a CI expects header.")
            results.append({"check": label, "status": "fail", "seconds": None, "states": None})
            continue
        args = [
            os.environ["DEKKI_JAVA"], "-XX:+UseParallelGC", "-cp", os.environ["DEKKI_TLA_JAR"],
            "tlc2.TLC", "-workers", "2", "-metadir", temp_dir / label, "-config", config, model,
        ]
        results.append(checked_command(label, args, report_dir, spec_dir, expected_violations=expected))
    return results


def has_public_api_tag():
    """Return True once the first public release tag (v* or api/v*) exists."""
    tags = subprocess.check_output(
        ["git", "tag", "--list", "v*", "api/v*"], cwd=ROOT, text=True
    ).splitlines()
    return any(tag.strip() for tag in tags)


def compare_schema(base, temp_dir, report_dir):
    if not base or set(base) == {"0"}:
        return {"check": "protobuf-compatibility", "status": "no base", "seconds": None, "states": None}
    subprocess.run(["git", "cat-file", "-e", f"{base}^{{commit}}"], cwd=ROOT, check=True)
    exists = subprocess.run(
        ["git", "cat-file", "-e", f"{base}:api/buf.yaml"], cwd=ROOT, capture_output=True
    )
    if exists.returncode != 0:
        return {"check": "protobuf-compatibility", "status": "first schema", "seconds": None, "states": None}

    baseline = temp_dir / "baseline"
    baseline.mkdir()
    archive = subprocess.check_output(["git", "archive", base, "api"], cwd=ROOT)
    subprocess.run(["tar", "-xf", "-", "-C", baseline], input=archive, check=True)
    result = checked_command(
        "protobuf-compatibility", ["buf", "breaking", "api", "--against", baseline / "api"], report_dir
    )
    if result["status"] == "fail" and not has_public_api_tag():
        print(
            "::warning title=Pre-release protobuf breaking change::"
            "Breaking changes before the first public release tag require a `proto-break` note in the PR body. "
            "See docs/architecture.md."
        )
        result["status"] = "advisory"
    return result


def write_report(results, report_dir):
    (report_dir / "metrics.json").write_text(json.dumps(results, indent=2) + "\n")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with Path(summary).open("a") as out:
            print("## Verification and performance\n", file=out)
            print("| Check | Result | Seconds | Distinct TLC states |", file=out)
            print("| --- | --- | ---: | ---: |", file=out)
            for result in results:
                states = result["states"]
                seconds = result["seconds"]
                duration = "—" if seconds is None else f"{seconds:.2f}"
                count = "—" if states is None else f"{states:,}"
                print(f"| {result['check']} | {result['status']} | {duration} | {count} |", file=out)


def main():
    if sys.argv[1:] == ["--doc-links"]:
        return check_doc_links()
    if sys.argv[1:] == ["--web-cache-headers"]:
        return check_web_cache_headers()
    report_dir = Path(os.environ["DEKKI_REPORT_DIR"])
    report_dir.mkdir(parents=True, exist_ok=True)
    results = []
    with tempfile.TemporaryDirectory(prefix="dekki-ci-") as name:
        temp_dir = Path(name)
        results.append(checked_command("claim-race", ["bash", "scripts/check-claims.sh"], report_dir))
        results.append(checked_command("doc-links", [sys.executable, __file__, "--doc-links"], report_dir))
        results.append(checked_command(
            "web-cache-headers", [sys.executable, __file__, "--web-cache-headers"], report_dir
        ))
        results.append(checked_command("protobuf-lint", ["buf", "lint", "api"], report_dir))
        descriptor = temp_dir / "schema.bin"
        results.append(checked_command(
            "protobuf-build",
            ["buf", "build", "api", "--as-file-descriptor-set", "--exclude-source-info", "-o", descriptor],
            report_dir,
        ))
        results.append(checked_command(
            "protobuf-descriptor-freshness",
            ["cmp", ROOT / "crates/proto/schema/dekki.card.v1.bin", descriptor],
            report_dir,
        ))
        results.append(compare_schema(os.environ.get("DEKKI_BASE_SHA"), temp_dir, report_dir))

        configs = sorted((ROOT / "spec").glob("*.cfg"))
        if not configs:
            print("No TLC configurations found.")
            results.append({"check": "model-discovery", "status": "fail", "seconds": None, "states": None})
        for config in configs:
            model = config.stem
            if not config.with_suffix(".tla").is_file() or model not in MODEL_STATE_BUDGET:
                print(f"{config.name} needs a matching TLA+ module and a reviewed state budget.")
                results.append({"check": f"model-{model}", "status": "fail", "seconds": None, "states": None})
                continue
            args = [
                os.environ["DEKKI_JAVA"], "-XX:+UseParallelGC", "-cp", os.environ["DEKKI_TLA_JAR"],
                "tlc2.TLC", "-workers", "2", "-metadir", temp_dir / model, model,
            ]
            results.append(checked_command(f"tlc-{model}", args, report_dir, config.parent, model))
        results.extend(check_alternatives(report_dir, temp_dir))
    write_report(results, report_dir)
    return any(result["status"] == "fail" for result in results)


if __name__ == "__main__":
    raise SystemExit(main())
