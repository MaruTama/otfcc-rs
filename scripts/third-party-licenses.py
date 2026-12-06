#!/usr/bin/env python3
"""Write the license notices a built otfcc-rs binary must carry.

The tools link their dependencies statically, so an archive of the binaries
redistributes them, and the MIT and BSD licenses ask for their notices to go
along. The output is THIRD-PARTY-NOTICES (code otfcc itself carried), then
the license files of every crate linked for the target, then the Rust
standard library's.

    scripts/third-party-licenses.py --target x86_64-unknown-linux-gnu -o FILE

Exits 1 when a linked crate ships no license file, so that a new dependency
cannot go out without one.
"""

import argparse
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BAR = "-" * 72
LICENSE_FILE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")

RUST_STD = """\
The Rust standard library, linked into the tools
https://github.com/rust-lang/rust
License: MIT OR Apache-2.0

Copyright (c) The Rust Project Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""


def linked_packages(target):
    """The packages linked into the workspace's binaries for `target`:
    everything reachable through normal dependencies, the workspace's own
    crates left out."""
    metadata = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
            cwd=ROOT,
            check=True,
            stdout=subprocess.PIPE,
        ).stdout
    )
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    members = set(metadata["workspace_members"])
    seen = set()
    stack = list(members)
    while stack:
        package = stack.pop()
        if package in seen:
            continue
        seen.add(package)
        for dep in nodes[package]["deps"]:
            # `kind` is null for a normal dependency; build and dev
            # dependencies are not part of the binary.
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    packages = [p for p in metadata["packages"] if p["id"] in seen - members]
    return sorted(packages, key=lambda p: (p["name"], p["version"]))


def license_files(package):
    directory = pathlib.Path(package["manifest_path"]).parent
    return sorted(
        path
        for path in directory.iterdir()
        if path.is_file() and path.name.upper().startswith(LICENSE_FILE_PREFIXES)
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target", required=True, help="Rust target triple the binaries are built for")
    parser.add_argument("-o", "--output", required=True)
    args = parser.parse_args()

    sections = [(ROOT / "THIRD-PARTY-NOTICES").read_text(encoding="utf-8").rstrip()]
    missing = []
    for package in linked_packages(args.target):
        files = license_files(package)
        if not files:
            missing.append(f"{package['name']} {package['version']}")
            continue
        head = [
            f"{package['name']} {package['version']}, linked into the tools",
            package.get("repository") or "",
            f"License: {package['license']}",
        ]
        parts = ["\n".join(line for line in head if line)]
        for path in files:
            text = path.read_text(encoding="utf-8", errors="replace").strip()
            parts.append(f"[{path.name}]\n\n{text}")
        sections.append("\n\n".join(parts))
    if missing:
        print("no license file in: " + ", ".join(missing), file=sys.stderr)
        return 1
    sections.append(RUST_STD.rstrip())

    separator = f"\n\n{BAR}\n"
    pathlib.Path(args.output).write_text(separator.join(sections) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
