#!/usr/bin/env python3
"""Keeps every crate equal to its published package plus its recorded patch.

    upstream.py verify          check all of them (what CI runs)
    upstream.py diff <name>     rewrite patches/<name>.patch from crates/<name>
    upstream.py releases        compare the pinned versions with crates.io
"""

import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AGENT = {"User-Agent": "crate-integrity-check"}

# The one change not recorded in a patch: an example in `serenity`'s docs is shaped
# like a real Discord token, which a patch would have to quote to remove. It is
# replaced in the package before anything is compared.
REDACT = {
    ("serenity", "src/utils/token.rs"): (
        rb'(?<=validate\(")[\w-]{24}\.[\w-]{6}\.[\w-]{27}(?="\))',
        b"example.not-a.token",
    ),
}


def catalog():
    path = ROOT / "upstream.json"
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}


def fetch(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=60).read()


def pristine(name, entry, into):
    """The published package, checked against the pinned hash, as `into`."""
    version = entry["version"]
    data = fetch(f"https://static.crates.io/crates/{name}/{name}-{version}.crate")
    got = hashlib.sha256(data).hexdigest()
    if got != entry["sha256"]:
        sys.exit(f"{name} {version}: package hash {got} differs from the pinned one")
    unpacked = Path(tempfile.mkdtemp())
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        archive.extractall(unpacked, filter="data")
    omitted = set(entry["omitted"])
    root = unpacked / f"{name}-{version}"
    shutil.copytree(root, into, ignore=lambda d, n: omitted & set(n) if Path(d) == root else set())
    for (crate, path), (pattern, placeholder) in REDACT.items():
        if crate == name:
            file = into / path
            text, found = re.subn(pattern, placeholder, file.read_bytes())
            if found != 1:
                sys.exit(f"{name}: expected one string to redact in {path}, found {found}")
            file.write_bytes(text)


def tree(root):
    return {p.relative_to(root).as_posix(): p.read_bytes() for p in root.rglob("*") if p.is_file()}


def kept(name):
    """Files of crates/<name> that git does not ignore, such as fetched test fixtures."""
    listed = git("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", f"crates/{name}", cwd=ROOT)
    prefix = f"crates/{name}/"
    return sorted(p.decode()[len(prefix):] for p in listed.split(b"\0") if p)


def git(*args, cwd, ok=(0,)):
    done = subprocess.run(["git", "-c", "core.autocrlf=false", "-c", "core.safecrlf=false", *args], cwd=cwd, capture_output=True)
    if done.returncode not in ok:
        sys.exit(done.stderr.decode(errors="replace"))
    return done.stdout


def diff(name):
    work = Path(tempfile.mkdtemp())
    pristine(name, catalog()[name], work / "a")
    for path in kept(name):
        target = work / "b" / path
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / "crates" / name / path, target)
    patch = git("diff", "--no-index", "--no-renames", "--binary", "--src-prefix=", "--dst-prefix=", "a", "b", cwd=work, ok=(0, 1))
    (ROOT / "patches").mkdir(exist_ok=True)
    (ROOT / "patches" / f"{name}.patch").write_bytes(patch)


def verify():
    entries = catalog()
    present = {p.name for p in (ROOT / "crates").glob("*") if p.is_dir()}
    problems = []
    if present != set(entries):
        problems.append(f"crates/ holds {sorted(present)} but upstream.json lists {sorted(entries)}")
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8") if entries else ""
    lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8") if entries else ""
    for name, entry in sorted(entries.items()):
        heading = f"## {name} {entry['fork']}"
        if not re.search(rf"^{re.escape(heading)}$", readme, re.M):
            problems.append(f"README.md has no section '{heading}'")
        manifest_version = (ROOT / "crates" / name / "Cargo.toml").read_text(encoding="utf-8")
        if f'\nversion = "{entry["fork"]}"' not in manifest_version.split("[package]", 1)[1].split("\n[", 1)[0]:
            problems.append(f"crates/{name} is not at version {entry['fork']}")
        # One that only others build with would be a patch Cargo does not use.
        used = f'\nname = "{name}"\n' in lock
        if used and f'{name} = {{ path = "crates/{name}" }}' not in manifest:
            problems.append(f"Cargo.toml does not patch {name} to crates/{name}")
        work = Path(tempfile.mkdtemp())
        pristine(name, entry, work / "a")
        git("apply", str(ROOT / "patches" / f"{name}.patch"), cwd=work / "a")
        expected = tree(work / "a")
        actual = {path: (ROOT / "crates" / name / path).read_bytes() for path in kept(name)}
        for path in sorted(set(expected) | set(actual)):
            if expected.get(path) != actual.get(path):
                problems.append(f"{name}: {path} is not what the package and the patch give")
        print(f"checked {name} {entry['version']}")
    if problems:
        sys.exit("\n".join(problems))


def releases():
    rows = ["| Crate | Pinned | Latest on crates.io | Yanked |", "|---|---|---|---|"]
    yanked = []
    for name, entry in sorted(catalog().items()):
        index = f"{len(name)}/{name}" if len(name) <= 3 else f"{name[:2]}/{name[2:4]}/{name}"
        versions = [json.loads(line) for line in fetch(f"https://index.crates.io/{index}").splitlines()]
        stable = [v["vers"] for v in versions if not v["yanked"] and "-" not in v["vers"]]
        latest = max(stable, key=lambda v: [int(x) for x in v.split("+")[0].split(".")])
        gone = next(v["yanked"] for v in versions if v["vers"] == entry["version"])
        rows.append(f"| {name} | {entry['version']} | {latest} | {'yes' if gone else 'no'} |")
        if gone:
            yanked.append(name)
    table = "\n".join(rows)
    print(table)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as out:
            out.write(table + "\n")
    if yanked:
        sys.exit(f"pinned versions were yanked: {', '.join(yanked)}")


if __name__ == "__main__":
    command = sys.argv[1:]
    if command == ["verify"]:
        verify()
    elif command == ["releases"]:
        releases()
    elif len(command) == 2 and command[0] == "diff":
        diff(command[1])
    else:
        sys.exit(__doc__)
