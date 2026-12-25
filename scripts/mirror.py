#!/usr/bin/env python3
"""Keeps `mirror/`: other people's crates as they were published.

    mirror.py add <Cargo.lock> <name@version>...   copy these packages of a lock file
    mirror.py verify                       compare every file with crates.io
    mirror.py diff <name-version>          record what was changed in a copy
    mirror.py releases                     list newer versions
    mirror.py patches <commit>             print the table that makes Cargo use them

A copy holds what a build needs and the license. `mirror/partial.json` lists the
files under `src` of packages of which a build reads only a few, and after a `!`
directories that no build of ours reads. Whatever it holds is the
published file, except in the packages that have a patch in `mirror/patches`.
`mirror/upstream.lock` names them all the way Cargo does, so that `cargo audit`
and `cargo deny` can look them up: they do not look at packages from Git.
"""

import concurrent.futures
import hashlib
import io
import json
import posixpath
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MIRROR = ROOT / "mirror"
LOCK = MIRROR / "upstream.lock"
PATCHES = MIRROR / "patches"
PARTIAL = MIRROR / "partial.json"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
AGENT = {"User-Agent": "crate-integrity-check"}
# Nothing that a build of a dependency reads. Only looked for at the top.
OMITTED = re.compile(
    r"(tests?|test[-_](data|macros|suite)|bench(es|marks)?|examples?|docs?|fuzz|ci|scripts|tools|"
    r"target|\..*|Cargo\.(lock|toml\.orig)|(CHANGELOG|CHANGES|CONTRIBUTING|RELEASES|HISTORY)(\.\w+)?)",
    re.I,
)
INCLUDED = re.compile(r'include(?:_str|_bytes)?!\s*\(\s*"([^"]+)"')


def listed():
    if not LOCK.exists():
        return {}
    packages = tomllib.loads(LOCK.read_text(encoding="utf-8"))["package"]
    return {(p["name"], p["version"]): p["checksum"] for p in packages}


def write(known):
    entries = [
        f'[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "{REGISTRY}"\nchecksum = "{checksum}"\n'
        for (name, version), checksum in sorted(known.items())
    ]
    head = "# Written by scripts/mirror.py. What `mirror/` was copied from.\nversion = 4\n\n"
    LOCK.write_text(head + "\n".join(entries), encoding="utf-8", newline="\n")


def fetch(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=60).read()


def published(name, version, checksum):
    """The files of a package, once its checksum is right."""
    file = f"{name}-{version}.crate"
    cached = next(Path.home().glob(f".cargo/registry/cache/index.crates.io-*/{file}"), None)
    data = cached.read_bytes() if cached else fetch(f"https://static.crates.io/crates/{name}/{file}")
    got = hashlib.sha256(data).hexdigest()
    if got != checksum:
        sys.exit(f"{name} {version}: the package has the hash {got}, not {checksum}")
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        return {
            m.name.split("/", 1)[1]: archive.extractfile(m).read()
            for m in archive.getmembers()
            if m.isfile()
        }


def needed(files, partial):
    """The paths to keep, with the files that the kept sources include."""
    without = tuple(path[1:] + "/" for path in partial if path.startswith("!"))
    sources = {path for path in partial if not path.startswith("!")}
    kept = {
        path
        for path in files
        if not OMITTED.fullmatch(path.split("/", 1)[0])
        and not path.startswith(without)
        and (not sources or not path.startswith("src/") or path in sources)
    }
    todo = [path for path in kept if path.endswith(".rs")]
    while todo:
        path = todo.pop()
        for found in INCLUDED.findall(files[path].decode("utf-8", "replace")):
            other = posixpath.normpath(posixpath.join(posixpath.dirname(path), found))
            if other in files and other not in kept:
                kept.add(other)
                if other.endswith(".rs"):
                    todo.append(other)
    return kept


def add(lock, names):
    packages = tomllib.loads(Path(lock).read_text(encoding="utf-8"))["package"]
    known = listed()
    partial = json.loads(PARTIAL.read_text(encoding="utf-8")) if PARTIAL.exists() else {}
    for package in packages:
        name, version = package["name"], package["version"]
        if f"{name}@{version}" not in names or (name, version) in known:
            continue
        into = MIRROR / f"{name}-{version}"
        files = published(name, version, package["checksum"])
        unpack({path: files[path] for path in needed(files, partial.get(into.name, []))}, into)
        known[name, version] = package["checksum"]
    write(known)


def differences(key, checksum):
    name, version = key
    here = MIRROR / f"{name}-{version}"
    files = published(name, version, checksum)
    patch = PATCHES / f"{name}-{version}.patch"
    if patch.exists():
        files = patched(files, patch)
    found = []
    for file in here.rglob("*"):
        if file.is_file():
            path = file.relative_to(here).as_posix()
            if files.get(path) != file.read_bytes():
                found.append(f"{here.name}/{path}")
    if not (here / "Cargo.toml").exists():
        found.append(f"{here.name} is missing")
    return found


def unpack(files, directory):
    for path, data in files.items():
        file = Path(directory, path)
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(data)


def diff(directory):
    here = MIRROR / directory
    key = next(key for key in listed() if "-".join(key) == directory)
    files = published(*key, listed()[key])
    kept = {f.relative_to(here).as_posix(): f.read_bytes() for f in here.rglob("*") if f.is_file()}
    with tempfile.TemporaryDirectory() as both:
        # What a copy leaves out is not a change to it.
        unpack({path: data for path, data in files.items() if path in kept}, Path(both, "a"))
        unpack(kept, Path(both, "b"))
        command = ["git", "-c", "core.autocrlf=false", "diff", "--no-index", "--no-renames", "a", "b"]
        changes = subprocess.run(command, cwd=both, capture_output=True).stdout
    PATCHES.mkdir(exist_ok=True)
    changes = changes.replace(b" a/a/", b" a/").replace(b" b/b/", b" b/")
    (PATCHES / f"{directory}.patch").write_bytes(changes)


def patched(files, patch):
    with tempfile.TemporaryDirectory() as directory:
        unpack(files, directory)
        command = ["git", "-c", "core.autocrlf=false", "apply", "--whitespace=nowarn", patch]
        subprocess.run(command, cwd=directory, check=True)
        return {
            f.relative_to(directory).as_posix(): f.read_bytes()
            for f in Path(directory).rglob("*")
            if f.is_file()
        }


def verify():
    known = listed()
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        wrong = [path for paths in pool.map(lambda item: differences(*item), known.items()) for path in paths]
    copies = {d.name for d in MIRROR.iterdir() if d.is_dir() and d != PATCHES}
    wrong += sorted(copies - {f"{name}-{version}" for name, version in known})
    if wrong:
        sys.exit("not as published:\n  " + "\n  ".join(wrong))
    print(f"{len(known)} packages are as published")


def releases():
    def latest(key):
        name, version = key
        low = name.lower()
        at = {1: "1", 2: "2", 3: f"3/{low[0]}"}.get(len(low), f"{low[:2]}/{low[2:4]}")
        lines = fetch(f"https://index.crates.io/{at}/{low}").decode().splitlines()
        rows = [r for r in map(json.loads, lines) if not r["yanked"] and "-" not in r["vers"].split("+")[0]]
        # A copy may be of a version before the release of the same number.
        def number(v):
            release, _, before = v.split("+")[0].partition("-")
            return tuple(map(int, release.split("."))), not before

        return name, version, max((*(r["vers"] for r in rows), version), key=number)

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        for name, version, newest in pool.map(latest, listed()):
            if newest != version:
                print(f"{name} {version} -> {newest}")


def patches(commit):
    """The table names the versions too: it is the list of what a build takes in."""
    known = sorted(listed())
    names = [name for name, _ in known]
    for name, version in known:
        at = f'version = "{version.split("+")[0]}", git = "https://github.com/Herzchens/Arsenal", rev = "{commit}"'
        if names.count(name) == 1:
            print(f"{name} = {{ {at} }}")
        else:
            key = f"{name}-{version}".replace(".", "-").replace("+", "-")
            print(f'{key} = {{ package = "{name}", {at} }}')


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["add", lock, *names]:
            add(lock, set(names))
        case ["verify"]:
            verify()
        case ["diff", directory]:
            diff(directory)
        case ["releases"]:
            releases()
        case ["patches", commit]:
            patches(commit)
        case _:
            sys.exit(__doc__)
