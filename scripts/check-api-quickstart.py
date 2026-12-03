"""Run the documented API quick-start requests against the local test server."""

import json
from pathlib import Path
import re
import shlex
import subprocess


QUICK_START = Path(__file__).resolve().parents[1] / "docs/api/README.md"
SERVICE_URL = "http://127.0.0.1:8080/dekki.card.v1.CardTableService/"


def request(block, method, *, session_id=""):
    args = shlex.split(block.replace("\\\n", " "))
    if args[0] != "curl" or SERVICE_URL + method not in args:
        raise ValueError(f"Expected the documented localhost curl for {method}")
    args = [arg.replace("$session_id", session_id) for arg in args[1:]]
    result = subprocess.run(
        ["curl", "--disable", "--fail", "--show-error", "--max-time", "10", *args],
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    )
    return json.loads(result.stdout)


def main():
    blocks = re.findall(
        r"^```sh\n(curl .*?)^```$",
        QUICK_START.read_text(encoding="utf-8"),
        re.MULTILINE | re.DOTALL,
    )
    if len(blocks) != 3:
        raise ValueError("Expected catalog, create and read curl blocks in the API quick start")
    catalog, create, read = blocks
    rules = request(catalog, "GetRuleCatalog")["options"]
    assert any(
        option["defaults"].get("holdEm", {}).get("smallBlind") == "1"
        for option in rules
    ), "Expected Hold'em rules with a ProtoJSON string for smallBlind"

    created = request(create, "CreateSession")["session"]
    assert created["sessionId"] and created["joinCode"], "Expected table and invite IDs"
    assert created["title"] == "Friday Hearts"
    assert created["ownerMemberId"] == created["viewerMemberId"]
    assert created["members"][0]["displayName"] == "Alice"

    fetched = request(read, "GetSession", session_id=created["sessionId"])["session"]
    for field in ("sessionId", "title", "ownerMemberId", "viewerMemberId", "joinCode"):
        assert fetched[field] == created[field], f"GetSession changed {field}"
    print("API quick-start curl examples passed")


if __name__ == "__main__":
    main()
