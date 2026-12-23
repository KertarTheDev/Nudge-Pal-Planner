"""Collect license files from the locked Linux runtime dependency graph."""
import json
import pathlib
import subprocess
import sys

def cargo(*args):
    return subprocess.check_output(["cargo", *args], text=True)

packages = json.loads(cargo("metadata", "--offline", "--locked", "--format-version", "1",
                           "--filter-platform", subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]))["packages"]
runtime = cargo("tree", "--offline", "--locked", "--edges", "normal", "--prefix", "none").splitlines()
for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
    label = package["name"] + " v" + package["version"]
    if not any(line.split(" (")[0] == label for line in runtime):
        continue
    root = pathlib.Path(package["manifest_path"]).parent
    files = [f for f in root.iterdir() if f.name.upper().startswith(("LICENSE","LICENCE","NOTICE","COPYING")) and f.is_file()]
    for directory in (root / "LICENSES", root / "licenses"):
        if directory.is_dir():
            files.extend(f for f in directory.rglob("*") if f.is_file() and f.suffix != ".json")
    if not files:
        sys.exit("Missing license file for " + label)
    print(label, package.get("license") or "")
    for f in sorted(files):
        print(f.read_text(errors="replace"))
