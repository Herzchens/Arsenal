#!/usr/bin/env bash
# Runs a cargo command over every feature set the crates support. `songbird`
# needs exactly one of `tungstenite` and `tws`, so it cannot take --all-features.
#
#   scripts/check.sh clippy|test|doc
set -euo pipefail

export RUSTFLAGS="-D warnings" RUSTDOCFLAGS="-D warnings"

run() {
    case "$1" in
        clippy) shift; cargo clippy --locked --all-targets "$@" -- -D warnings ;;
        test) shift; cargo test --locked "$@" ;;
        doc) shift; cargo doc --locked --no-deps "$@" ;;
        *) echo "usage: $0 clippy|test|doc" >&2; return 2 ;;
    esac
}

has() { [ -d "crates/$1" ]; }

others=()
for dir in crates/*/; do
    name=$(basename "$dir")
    [ "$name" = songbird ] && continue
    [ "$name" = reqwest ] && continue
    [ "$name" = tungstenite ] && continue
    # hax-lib also publishes a `hax-lib-macros`, so name this one by version.
    [ "$name" = hax-lib-macros ] && name=hax-lib-macros@0.3.7+1
    others+=(-p "$name")
done

# `serenity` names its features because `absolute_ratelimits` only exists to
# stop the build.
full=()
if has serenity; then
    full=(--features serenity/full,serenity/simd_json,serenity/temp_cache,serenity/tokio_task_builder,serenity/typesize)
fi
echo "== every feature: ${others[*]}"
run "$1" "${others[@]}" "${full[@]}"

# `reqwest` is only patched in, not a workspace member: its tests and their
# dev-dependencies are not in this lock, and its documentation links items of
# features no dependent enables. Its library is linted as dependents build it.
if has reqwest && [ "$1" = clippy ]; then
    echo "== reqwest library"
    cargo clippy --locked -p reqwest@0.13.5+1 --lib -- -D warnings
fi

# `tungstenite` is patched in the same way: its benchmarks, examples and tests
# need dev-dependencies that are not in this lock.
if has tungstenite && [ "$1" = clippy ]; then
    echo "== tungstenite library"
    cargo clippy --locked -p tungstenite@0.26.2+1 --lib -- -D warnings
fi

if has songbird; then
    # `internals` is for the benchmarks: it stops the mixer from waiting for its
    # ticks, so it is linted but never tested.
    internals=""
    [ "$1" = test ] || internals=,internals

    echo "== songbird with tungstenite and serenity"
    run "$1" -p songbird --features "full-doc$internals"
    echo "== songbird with tws and twilight"
    run "$1" -p songbird --no-default-features \
        --features "cached-inputs,ffprobe,driver,gateway,rustls,tws,twilight,builtin-queue,receive$internals"
    # The set Serenya builds with: no default features.
    set_serenity=builder,cache,client,gateway,http,model,rustls_backend,voice
    echo "== serenity and songbird, minimal set"
    run "$1" -p serenity --no-default-features --features "$set_serenity"
    run "$1" -p songbird --no-default-features --features driver,gateway,serenity,rustls,tungstenite
fi
