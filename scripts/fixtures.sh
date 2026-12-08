#!/usr/bin/env bash
# songbird's tests read audio files that its published package leaves out. They
# are taken from the commit that package was built from, and are never committed.
set -euo pipefail

[ -d crates/songbird ] || exit 0
[ -d crates/songbird/resources ] && exit 0

commit=957e17fcbc687cd88979c90b76bdf79017803b09
work=$(mktemp -d)
git -C "$work" init -q
git -C "$work" fetch -q --depth 1 https://github.com/serenity-rs/songbird "$commit"
git -C "$work" checkout -q FETCH_HEAD -- resources
cp -r "$work/resources" crates/songbird/resources
