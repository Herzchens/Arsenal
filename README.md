# Arsenal

Third-party Rust crates that I had to change: to clear RustSec advisories, to
drop unmaintained dependencies and to build and lint without warnings.

Each directory under `crates/` is the package published on crates.io plus the
patch in `patches/`, nothing else. `upstream.json` pins the package version and
its SHA-256, and CI rebuilds every directory from those two and compares byte for
byte. Every crate keeps its own license.

| Crate | Based on | License |
|---|---|---|
| hax-lib-macros 0.3.7+1 | hax-lib-macros 0.3.7 | Apache-2.0 |
| serde-aux 5.0.0 | serde-aux 4.7.0 | MIT |
| davey 0.2.0 | davey 0.1.5 | MIT |

## Using them

The version numbers differ from upstream's, so patch crates.io and ask for the
version listed above:

```toml
[patch.crates-io]
serenity = { git = "https://github.com/Herzchens/Arsenal", rev = "<commit>" }
```

Patch every crate you pull in: `songbird` needs the `serenity`, `davey` and
`serde-aux` of this repository.

Omitted from every package: `Cargo.lock`, `Cargo.toml.orig` and
`.cargo_vcs_info.json`.

## Checks

| Job | What fails it |
|---|---|
| integrity | a file that is not the pinned package plus its patch; a yanked pin |
| supply-chain | any advisory (including unmaintained, unsound, yanked), a banned crate (`openssl-sys`, `native-tls`), an unknown license or source. Nothing is ignored. |
| lint | any `rustc`, `clippy` or `rustdoc` warning |
| test | a failing test on Linux, Windows or macOS |

The workflow also runs every Monday. Changing a crate:

```sh
python3 scripts/upstream.py diff <crate>   # refresh patches/<crate>.patch
python3 scripts/upstream.py verify
bash scripts/check.sh clippy
bash scripts/check.sh test
```

## hax-lib-macros 0.3.7+1

Apache-2.0. [Upstream](https://github.com/hacspec/hax).

- Removed the `cfg(hax)` dependency on the unmaintained `proc-macro-error2`
  (RUSTSEC-2026-0173). The `hax` verification toolchain itself therefore does not
  work with this copy.
- `src/dummy.rs`: one `match` rewritten as `if let` (clippy).
- Dropped the redundant `homepage` key; added the upstream license text.

The number stays at 0.3.7 because `hax-lib` requires exactly `=0.3.7`.

## serde-aux 5.0.0

MIT. [Upstream](https://github.com/iddm/serde-aux).

- **Breaking:** removed the default `chrono` feature and its two
  `deserialize_datetime_utc_from_*` functions (RUSTSEC-2026-0543).
- One filter closure simplified (clippy).

## davey 0.2.0

MIT. [Upstream](https://github.com/Snazzah/davey).

- `openmls` 0.8 to `=0.10.0-rc.1` with matching companion crates, which replaces
  vulnerable or unmaintained `crypto-bigint` 0.5 (RUSTSEC-2026-0387),
  `curve25519-dalek` 4 (RUSTSEC-2026-0620), `libcrux` (RUSTSEC-2026-0330, -0331,
  -0212 and others) and `pin-utils` (RUSTSEC-2026-0441).
- Our own commit now arrives as `OwnPendingCommit`; one that does not match the
  pending commit is refused.
- New `p256` key generation API.
- A trace log no longer prints the exported media key secret.
- Added `tests/dave_group.rs`, the life cycle of a DAVE group. It does not run
  against Discord.
- One `if` simplified (clippy), redundant `homepage` removed, license text added.

`openmls` is a release candidate and is pinned exactly.
