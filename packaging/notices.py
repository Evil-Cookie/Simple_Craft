"""Bundle the license texts shipped with Cargo dependencies for the selected targets."""
import json
from pathlib import Path
import subprocess
import sys

packages = {}
for target in sys.argv[1:]:
    output = subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", target
    ])
    for package in json.loads(output)["packages"]:
        if package["source"]:
            packages[package["id"]] = package

for key in sorted(packages):
    package = packages[key]
    folder = Path(package["manifest_path"]).parent
    print("\n" + "=" * 70)
    print(package["name"], package["version"], package["license"])
    print(package["repository"] or "https://crates.io/crates/" + package["name"])
    for item in sorted(folder.iterdir()):
        if item.is_file() and item.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
            print(item.read_text(encoding="utf-8", errors="replace"))
