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
    "BigTwo": 80_000,
    "CardTable": 900_000,
    "CardHandling": 200_000,
    "ChipLedger": 3_500_000,
    "CommandProtocol": 6_000,
    "GameFlow": 80,
    "Hearts": 40_000,
    "HoldemBetting": 16_000,
    "HoldemPots": 11_000,
    "LocalAuthority": 4_000,
    "SettlementIntegration": 24_000,
    "TableLifecycle": 200_000,
    "TableSeating": 160_000,
}
STATE_COUNT = re.compile(r"([\d,]+) distinct states found, 0 states left on queue")
LINK = re.compile(r"\[[^\]]+\]\(([^)]+)\)")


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
        for match in LINK.finditer(doc.read_text()):
            target = match[1].split("#", 1)[0]
            if target and "://" not in target and not (doc.parent / target).exists():
                broken.append(f"{doc.relative_to(ROOT)} -> {target}")
    print("\n".join(broken) if broken else f"Checked links in {len(documents)} documents")
    return bool(broken)


def checked_command(label, args, report_dir, cwd=ROOT, model=None):
    started = time.monotonic()
    log = report_dir / f"{label}.log"
    with log.open("w") as output:
        result = subprocess.run(args, cwd=cwd, stdout=output, stderr=subprocess.STDOUT)
    elapsed = round(time.monotonic() - started, 2)
    lines = log.read_text().splitlines()
    passed = result.returncode == 0
    count = None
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
    report_dir = Path(os.environ["DEKKI_REPORT_DIR"])
    report_dir.mkdir(parents=True, exist_ok=True)
    results = []
    with tempfile.TemporaryDirectory(prefix="dekki-ci-") as name:
        temp_dir = Path(name)
        results.append(checked_command("claim-race", ["bash", "scripts/check-claims.sh"], report_dir))
        results.append(checked_command("doc-links", [sys.executable, __file__, "--doc-links"], report_dir))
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
    write_report(results, report_dir)
    return any(result["status"] == "fail" for result in results)


if __name__ == "__main__":
    raise SystemExit(main())
