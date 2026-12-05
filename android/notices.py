#!/usr/bin/env python3
"""FableOne: Writes the licence notices that ship with the app.

Everything the native library is built from comes through Cargo, so the list
is made from the locked dependency graph for the Android target: each
package's declared licence and every licence, notice and copying file its
source carries. The cases a scan would get wrong are spelled out in
THIRD_PARTY_NOTICES.md, which is put first.
"""

import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "aarch64-linux-android"
NAMES = ("licen", "copying", "notice", "unlicense", "copyright", "authors")
# Licence files that a package's own archive leaves out, kept in licenses/.
EXTRA = {"spirv": "rspirv-8afc3d0-LICENSE", "cityhasher": "cityhash-f5dc541-COPYING"}


def main():
    metadata = json.loads(subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET],
        cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    start = next(i for i, p in packages.items() if p["name"] == "droidds-title-player")
    # everything the library is built from, leaving out what only tests use
    seen, pending = set(), [start]
    while pending:
        current = pending.pop()
        if current in seen:
            continue
        seen.add(current)
        for dependency in nodes[current]["deps"]:
            if any(kind["kind"] in (None, "build") for kind in dependency["dep_kinds"]):
                pending.append(dependency["pkg"])

    out = sys.stdout
    out.write("DroiDDS: third-party notices\n")
    out.write("============================\n\n")
    out.write((ROOT / "THIRD_PARTY_NOTICES.md").read_text())
    out.write("\n\nThe app also contains Rust's standard library (MIT or Apache-2.0) and\n"
              "compiler support code from the Android NDK's LLVM (Apache-2.0 with the LLVM\n"
              "exception). It contains no game.\n")
    listed = sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"]))
    for package in listed:
        if package["name"].startswith("droidds-"):
            continue
        out.write("\n\n" + "=" * 72 + "\n")
        out.write(f"{package['name']} {package['version']}\n")
        out.write(f"Declared licence: {package.get('license') or 'see files'}\n")
        out.write(f"Source: {package.get('source') or 'this repository'}\n")
        if package.get("license") and "MPL" in package["license"]:
            out.write(f"Unmodified. Source: https://static.crates.io/crates/{package['name']}/"
                      f"{package['name']}-{package['version']}.crate\n")
        folder = pathlib.Path(package["manifest_path"]).parent
        files = sorted(path for path in folder.iterdir()
                       if path.is_file() and path.name.lower().startswith(NAMES) and path.stat().st_size < 200_000)
        if package["name"] in EXTRA:
            files.append(ROOT / "licenses" / EXTRA[package["name"]])
        if not files:
            out.write("No licence file is in its source; the declaration above is what it gives.\n")
        for path in files:
            out.write("\n--- " + path.name + " ---\n")
            out.write(path.read_text(errors="replace").rstrip() + "\n")
    # FableOne: the GPU driver loader is C++ compiled by android/build.sh,
    # so Cargo does not know it; its two licences are added here.
    for name, licence in (("libadrenotools", "LICENSE"), ("liblinkernsbypass", "lib/linkernsbypass/LICENSE")):
        out.write("\n\n" + "=" * 72 + "\n")
        out.write(f"{name}\nDeclared licence: BSD-2-Clause\nSource: vendor/libadrenotools in this repository\n")
        out.write("\n--- LICENSE ---\n")
        out.write((ROOT / "vendor" / "libadrenotools" / licence).read_text().rstrip() + "\n")
    sys.stderr.write(f"{len(listed)} packages listed\n")


if __name__ == "__main__":
    main()
