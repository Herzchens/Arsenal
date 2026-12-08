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
echo "== every feature: ${others[*]+"${others[*]}"}"
run "$1" ${others[@]+"${others[@]}"} ${full[@]+"${full[@]}"}

if has songbird; then
    # `internals` is for the benchmarks: it stops the mixer from waiting for its
    # ticks, so it is linted but never tested.
    internals=""
    [ "$1" = test ] || internals=,internals

    echo "== songbird with tungstenite and serenity"
    run "$1" -p songbird --features "full-doc$internals"
    echo "== songbird with tws and twilight"
    run "$1" -p songbird --no-default-features \
        --features "driver,gateway,rustls,tws,twilight,builtin-queue,receive$internals"
    # The set Serenya builds with: no default features.
    set_serenity=builder,cache,client,gateway,http,model,rustls_backend,voice
    echo "== serenity and songbird, minimal set"
    run "$1" -p serenity --no-default-features --features "$set_serenity"
    run "$1" -p songbird --no-default-features --features driver,gateway,serenity,rustls,tungstenite
fi
