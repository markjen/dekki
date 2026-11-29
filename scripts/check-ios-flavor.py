"""Check the release configuration and resolved Runner settings for one iOS flavor."""

import json
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET


def main(flavor, bundle_id, display_name):
    ios = Path(__file__).resolve().parents[1] / "app" / "ios"
    scheme = ios / "Runner.xcodeproj" / "xcshareddata" / "xcschemes" / f"{flavor}.xcscheme"
    archive = ET.parse(scheme).find("ArchiveAction")
    configuration = archive.get("buildConfiguration") if archive is not None else None
    if configuration != f"Release-{flavor}":
        raise SystemExit(f"{flavor}: expected ArchiveAction to use Release-{flavor}, got {configuration!r}")

    output = subprocess.check_output(
        ["xcodebuild", "-workspace", "Runner.xcworkspace", "-scheme", flavor,
         "-configuration", configuration, "-sdk", "iphoneos", "-showBuildSettings", "-json"],
        cwd=ios,
    )
    runners = [item["buildSettings"] for item in json.loads(output) if item.get("target") == "Runner"]
    if len(runners) != 1:
        raise SystemExit(f"{flavor}: expected one Runner target, got {len(runners)}")
    expected = {
        "CONFIGURATION": configuration,
        "PRODUCT_BUNDLE_IDENTIFIER": bundle_id,
        "DEKKI_APP_NAME": display_name,
    }
    for key, value in expected.items():
        actual = runners[0].get(key)
        if actual != value:
            raise SystemExit(f"{flavor}: expected {key}={value!r}, got {actual!r}")
        print(f"{flavor}: {key}={actual}")


if __name__ == "__main__":
    main(*sys.argv[1:])
