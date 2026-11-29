"""Run the iOS Connect check with time left for simulator diagnostics."""

from collections import deque
import json
import os
from pathlib import Path
import signal
import subprocess
import sys


def run_bounded(stage, command, timeout_seconds, output=None, stderr=subprocess.STDOUT):
    """Stop the command group on timeout and return 124, like coreutils timeout."""
    print(f"{stage} (timeout: {timeout_seconds}s)", flush=True)
    with subprocess.Popen(
        command, stdout=output, stderr=stderr, start_new_session=True
    ) as process:
        try:
            return process.wait(timeout=timeout_seconds)
        except subprocess.TimeoutExpired:
            print(f"{stage} timed out after {timeout_seconds}s", flush=True)
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                pass
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            return 124


def print_tail(path, label, lines):
    print(f"{label} ({path.name}, last {lines} lines)", flush=True)
    with path.open(errors="replace") as log:
        for line in deque(log, maxlen=lines):
            print(line, end="")


def run(runner, output_dir):
    output_dir.mkdir(parents=True, exist_ok=True)
    simulator_list = output_dir / "devices.json"
    discovery_log = output_dir / "discovery.log"
    with simulator_list.open("w") as output, discovery_log.open("w") as errors:
        status = run_bounded(
            "Simulator discovery",
            ["xcrun", "simctl", "list", "devices", "available", "-j"],
            120,
            output,
            errors,
        )
    if status != 0:
        print_tail(discovery_log, "Simulator discovery diagnostics", 120)
        return status
    devices = json.loads(simulator_list.read_text())["devices"]
    for runtime, available in devices.items():
        device = next((entry for entry in available if entry["name"].startswith("iPhone")), None)
        if device is not None:
            break
    else:
        raise SystemExit("No available iPhone simulator")

    udid = device["udid"]
    selection = f"Selected iOS simulator {device['name']} ({udid}) on {runtime}"
    print(selection, flush=True)
    (output_dir / "simulator.txt").write_text(selection + "\n")

    status = run_bounded("Simulator boot", ["xcrun", "simctl", "bootstatus", udid, "-b"], 180)
    if status == 0:
        flutter_log = output_dir / "flutter.log"
        with flutter_log.open("w") as output:
            status = run_bounded("Flutter device test", ["bash", runner, udid, "ios", output_dir], 720, output)
        print_tail(flutter_log, "Flutter device test", 30 if status == 0 else 120)

    if status != 0:
        for name in ("app.stdout.log", "app.stderr.log"):
            app_log = output_dir / name
            if app_log.exists():
                print_tail(app_log, "Simulator app output", 120)
        simulator_log = output_dir / "simulator.log"
        with simulator_log.open("w") as output:
            run_bounded(
                "Simulator log capture",
                ["xcrun", "simctl", "spawn", udid, "log", "show", "--last", "5m",
                 "--style", "compact", "--predicate",
                 'process == "Runner" OR process == "SpringBoard" OR process == "runningboardd"'],
                30,
                output,
            )
        print_tail(simulator_log, "Simulator diagnostics", 120)
    return status


if __name__ == "__main__":
    sys.exit(run(Path(sys.argv[1]), Path(sys.argv[2])))
