# Arsenal

> [!NOTE]
> I maintain these crates because I use them. I have fixed quite a few problems
> in them, but there may be others I have not found, and some changes break the
> upstream API. You are welcome to use them at your own risk, and I will help as
> far as I can: open an issue if something goes wrong.

Third-party Rust crates that I had to change: to clear RustSec advisories, to
drop unmaintained dependencies and to build and lint without warnings.

Each directory under `crates/` is the package published on crates.io plus the
patch in `patches/`, nothing else. `upstream.json` pins the package version and
its SHA-256, and CI rebuilds every directory from those two and compares byte for
byte. Every crate keeps its own license.

`mirror/` is the rest of what Serenya builds from, as published, so that a
build does not depend on what others host. A crate that has to be changed moves
from there to `crates/`.
See [below](#the-mirror).

| Crate | Based on | License |
|---|---|---|
| hax-lib-macros 0.3.7+1 | hax-lib-macros 0.3.7 | Apache-2.0 |
| serde-aux 5.0.0 | serde-aux 4.7.0 | MIT |
| davey 0.2.0 | davey 0.1.5 | MIT |
| serenity 0.13.0 | serenity 0.12.5 | ISC |
| songbird 0.7.0 | songbird 0.6.1 | ISC |
| reqwest 0.13.5+1 | reqwest 0.13.5 | MIT OR Apache-2.0 |
| discortp 0.6.0 | discortp 0.6.0 | ISC |
| libopus_sys 0.3.3 | libopus_sys 0.3.3 | MIT |
| opus2 0.4.0 | opus2 0.4.0 | MIT OR Apache-2.0 |
| serde-saphyr 3.1.0 | serde-saphyr 3.1.0 | MIT OR Apache-2.0 |
| symphonia-bundle-flac 0.6.1+1 | symphonia-bundle-flac 0.6.1 | MPL-2.0 |
| symphonia-format-isomp4 0.6.1+1 | symphonia-format-isomp4 0.6.1 | MPL-2.0 |
| symphonia-bundle-mp3 0.6.1+1 | symphonia-bundle-mp3 0.6.1 | MPL-2.0 |
| rusty_aac 2.3.1+1 | rusty_aac 2.3.1 | Apache-2.0 |
| symphonia-codec-aac 0.6.1+1 | symphonia-codec-aac 0.6.1 | MPL-2.0 |
| symphonia-codec-alac 0.6.1+1 | symphonia-codec-alac 0.6.1 | MPL-2.0 |
| symphonia-core 0.6.1+1 | symphonia-core 0.6.1 | MPL-2.0 |
| symphonia-format-mkv 0.6.1+1 | symphonia-format-mkv 0.6.1 | MPL-2.0 |
| serenity-voice-model 0.3.0 | serenity-voice-model 0.3.0 | ISC |
| tokio-tungstenite 0.30.0 | tokio-tungstenite 0.30.0 | MIT |
| tungstenite 0.30.0+1 | tungstenite 0.30.0 | MIT OR Apache-2.0 |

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
| supply-chain | for the crates and the mirror: any advisory (including unmaintained, unsound, yanked), a banned crate (`openssl-sys`, `native-tls`), an unknown license or source. Nothing is ignored. |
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

- `openmls` 0.8 to `=0.10.0` with matching companion crates, which replaces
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

Dependencies: DAVE has one ciphersuite, `MLS_128_DHKEMP256_AES128GCM_SHA256_P256`.
The new `provider` module carries that one alone, over `p256`, `aes-gcm`, `hkdf`
and `sha2`, and refuses every other. It replaces `openmls_rust_crypto`, which
brings P-384, X25519, Ed25519, ChaCha20, ML-KEM and a general HPKE library. The
module writes out the base mode of HPKE (RFC 9180); its tests check it against
the vectors of that document and, both ways, against `openmls_rust_crypto`. The
`js` feature of `openmls` is only for WebAssembly now.

Memory: `KeyStore` replaces `openmls_memory_storage`, whose own documentation
says it is for tests. OpenMLS writes the whole state of a group after every
change, for an application that loads the group again; a DAVE session never does.
The store keeps the four kinds of key that are read back and wipes them when they
go. A session that waits takes 3.4 KB instead of 10.6. A frame is encrypted with
one allocation instead of four.

`DaveSession::set_receiving(false)` is for a session that only sends: it derives
no keys and holds no decryptors for the other members. `songbird` calls it when
its `receive` feature is off.

**Breaking:** the fingerprints of pairs and the verification code are behind the
`fingerprint` feature, which is on by default. Without it, `scrypt` is not built.

## serenity 0.13.0

ISC. [Upstream](https://github.com/serenity-rs/serenity). This is not upstream's
0.13.

Security:

- `tokio-tungstenite` 0.21 to 0.30 with the gateway ported, which removes
  `rustls` 0.22 and `rustls-webpki` 0.102 (RUSTSEC-2026-0346, -0349, -0382).
- `ed25519-dalek` 2 to 3 for `interactions_endpoint` (RUSTSEC-2026-0620), with a
  new RFC 8032 signature test.
- The token example in the docs is a placeholder. `scripts/upstream.py` replaces
  the original before comparing, so the patch does not quote it.

**Breaking:**

- Removed the `chrono` feature (RUSTSEC-2026-0543).
- `Timestamp` no longer wraps or converts to `time::OffsetDateTime`. It is a
  number of microseconds, 8 bytes instead of 16, always in UTC. `to_rfc3339`
  returns a `String`. The years 0 to 9999 are valid.
- Removed `native_tls_backend` and `default_native_tls`; TLS is `rustls`.
- Removed the deprecated `standard_framework` and its dependencies.
- Removed the deprecated `Message::interaction`, `MessageInteraction` and the
  `PresencesReplace` event.
- The type of an uploaded file comes from a short list of common extensions
  instead of `mime_guess`.

Memory:

- Gateway payloads are read straight from their text. The `Deserialize` path
  builds each payload as a `Value` tree, and `Event` buffers it once more for
  its untagged `Unknown` variant; a large guild's `GUILD_CREATE` spent megabytes
  on those copies. The envelope is read first, the most frequent and largest
  events go straight into their types, and the rest, or one of those that does
  not parse, takes the general path with the same result. Not with
  `simd_json`.
- `cache::Settings::cache_expressions`, default true, leaves each cached
  guild's emojis and stickers out. They were about half of a large guild's
  cached size.
- `EventHandler::observe` sees every event in order, before the cache, so a bot
  can turn the guild cache off and keep only what it reads.
- A shard sleeps until its next heartbeat is due. It woke up twice a second to
  look whether one was.
- The queue that starts shards sleeps while no shard waits. It woke up every five
  seconds.
- The gateway connection reads 8 KiB at a time instead of tungstenite's
  128 KiB, which stayed allocated, and was zeroed on every read, for the life
  of the connection.
- `Ratelimiter` forgets the buckets that have reset whenever its map would have
  to grow. Every interaction has a bucket of its own, so each command or button
  press used to add one for the life of the process.

Connection:

- A heartbeat without an answer resumes the session, as Discord asks for. It
  used to ask for a new one, and Discord ends the voice connections of a session
  that is given up.
- A session is resumed at `resume_gateway_url`, with up to seven attempts over
  45 seconds plus the time they take. One failed attempt used to give it up.
- A message that cannot be sent makes the shard resume. It used to end the shard
  without a word, and the bot stayed offline.
- Messages wait for the session while it is being resumed.
- The end of the stream counts as a closed connection instead of being read again
  at once, over and over.
- A shard that restarts no longer waits five seconds for itself.
- Opening a connection may take ten seconds, and not as long as the system waits.

Dependencies: `dashmap` 5 to 6.2, so the references that the cache returns no
longer name the hasher, `typemap_rev` 0.4 and `serenity-voice-model` 0.3.
`typesize` measures the maps of `dashmap` 5 alone, so the cache measures its own.

Also: unused imports, deprecated calls and clippy findings fixed. `examples/` is
omitted.

Start:

- `ClientBuilder::signed_in` takes the gateway and the bot's own user from a
  program that has asked for them, instead of asking again.

## songbird 0.7.0

ISC. [Upstream](https://github.com/serenity-rs/songbird).

Security:

- `ringbuf` 0.4 to 0.6 (RUSTSEC-2026-0293).
- The unmaintained `derivative` (RUSTSEC-2024-0388) is replaced by written-out
  `Debug` implementations.
- Unused `tracing-futures` removed.

**Breaking:**

- Removed the `native` TLS feature.
- With `internals`, `ParkedMixer` methods return `MixerGone` instead of `()`.
- Requires `serenity` 0.13, `davey` 0.2 and `serde-aux` 5 from this repository.
- `manager::Iter` has no lifetime. It goes over the calls there were when it was
  made, so it holds no lock while it is used.

A voice gateway that leaves two heartbeats in a row without an answer is resumed
on a new connection. The system may take a quarter of an hour to report such a
connection, and until then changes of the encryption keys do not arrive.

Also: gateway-only items are gated on `gateway`; clippy findings fixed over every
feature set; the DCA metadata URL is the repository; redundant `homepage`
removed, license text added.

Memory: the voice gateway socket reads into 1 KiB instead of tungstenite's
128 KiB, which it keeps and zeroes on every read for the life of a call. Larger
frames, such as DAVE commits, still get their whole length.
The mixer builds its Opus encoder (48 KiB) for the first frame it mixes, so a
call that only passes Opus through has none. The same goes for the buffers it
mixes in (23 KiB).
The Opus decoder of a track (40 KiB) is built for its first decoded packet in the
same way.

A move to a channel that Discord does not answer, as for one that does not exist,
keeps the call where it is. It lost the working connection.
Discord is told that the call is silent when it connects with nothing to play and
when it leaves in the middle of a track. Clients otherwise went on showing it as
speaking.

Scheduling: an overloaded worker sends the packets of the current tick before it
gives a mixer away. It did so in between, and each packet then went out under
the header of another mixer, or not at all.

Pacing: on Linux 6.12 and newer, the threads that send ask for turns of 0.1 ms, so
they run soon after they wake while others want the processor. With 100 calls
on two processors that also encoded, 99 of 100 packets left within 0.2 ms of their
20 ms instead of 1.2.

Passthrough: the mixer interleaves the samples of a tick only when there are
any. It copied its empty buffer for every frame of every call.

Events: the task of a call that fires them is told how many steps have passed
only before another message, or while it has a timed event to check. It was
woken for every step, fifty times a second in every call, also when idle.
The scheduler of the parked calls, those without a track, likewise woke up fifty
times a second. It now sleeps until a keepalive or a timed event is due, at most
a second. A timed event that a handler returns, instead of one the driver is
given, may fire up to a second late the first time.

A worker thread without a call likewise kept its 20 ms step, for the minute it
waits for the next track. It now waits for that alone, and starts it at once.
A call whose tracks are all paused kept its worker ticking as well, for as long
as the pause. It is parked like a call without a track, and a command for one of
its tracks wakes it. `Scheduler::total_tasks` no longer counts calls that ended
while parked.

Commands: a worker mixed the next packet right after it sent the last one, so a
pause, seek or new track was heard 20 to 40 ms later. It now waits until shortly
before the packet is due, 0 to 20 ms. The more it has to mix, the earlier it
starts, so a busy worker keeps the whole step for its work.

A call that starts to play on a worker that serves others also waited for their
step. Its first packet is now sent at once and the second keeps to the step, so
music starts up to 20 ms sooner. A call moved here from a full worker is in the
middle of its sound and gets no such packet.

Answers: what was asked of a track while the mixer let go of it, such as
`get_info`, was never answered, and whoever awaited it waited forever. It is told
now that the track has finished.

Tasks: the task of a call held room for the futures that connect it, 10.7 KiB for
as long as the call lasts. They are boxed, which leaves 1.7 KiB.

Keepalives: a call that was connected long after it was made sent one for every
five seconds in between, fifty a second. It sends one.

Dependencies: tracks are opened on the blocking threads of the Tokio runtime
instead of a `rusty_pool` of its own. `dashmap`, `enum-map` and `nohash-hasher`
gave way to maps and an array of the standard library, behind the locks of
`parking_lot` where they are shared. Of `futures` only what is used is built, and
`davey` comes without its fingerprints.

**Breaking:** Symphonia 0.5 to 0.6, whose types are part of the interface of
`input`. `Parsed::meta` and the `probe` field of `Metadata` are gone: what is
found while a format is detected is in the metadata of its reader. Timestamps of
Opus in Ogg and Matroska count from the first sample that is heard.
Also `flume` 0.12, `tokio-websockets` 0.13, `twilight` 0.18, `rubato` 5,
`stream_lib` 0.6 and `reqwest` 0.13, which `http-inputs` shares with it.

The audio files the tests read are not in the published package.
`scripts/fixtures.sh` fetches them from the commit it was built from. The
tests that read over HTTP or drive `yt-dlp` get them from a server of their
own, so a busy site fails none of them. The `yt-dlp` example reads one from
GitHub instead of a Bandcamp page, which answers CI runners with a bot
challenge.

## reqwest 0.13.5+1

MIT OR Apache-2.0. [Upstream](https://github.com/seanmonstar/reqwest).

- Added `ClientBuilder::http1_max_buf_size`, passing hyper's limit on the
  HTTP/1 read buffer through. The buffer grows to about 400 KiB while a fast
  server fills it, and body slices keep it alive, so each slowly read response
  could hold that much.
- Added `ReceiveBuffer`, found in the extensions of an HTTP/1 response. It limits
  what the system holds of a response that is read slowly, which grows to several
  MiB for each connection otherwise. It is set for one response and not for the
  client, because the buffer cannot grow again and a far server needs it.
- Clients that add no roots of their own and use the same crypto provider share
  one verifier. It keeps the system roots, so every client used to hold its own
  copy.
- On Linux that verifier starts with the file that holds all roots of the system
  and reads the directory with a file for each only when a certificate cannot be
  verified without. Both used to be read whenever a client was built.
- The type of an uploaded file comes from a short list of common extensions
  instead of `mime_guess`. Other files are sent as `application/octet-stream`.

## discortp 0.6.0

ISC. [Upstream](https://github.com/FelixMcFelix/discortp).

- The views of packets are written with a small macro instead of `pnet`, which
  brought four packages and `regex` into every build. The owned copies of
  packets and the conversions to them are gone.
- The payload of an RTP packet with contributing sources starts after all of
  them. Each was counted as one byte instead of four.
- A reply to IP discovery with a length that does not fit is read as empty.
  It used to panic.

## libopus_sys 0.3.3

MIT. [Upstream](https://github.com/cijiugechu/libopus_sys).

- On x86-64 Linux, a static build holds the library a second time, compiled for
  AVX2 and FMA and with its own `OPUS_FLOAT_APPROX` and `OPUS_FAST_MATH`.
  Processors that have both encode and decode with that one. Tests hold the two
  against each other: they sound the same, and one may go on with a state of the
  other.
- In that second encoder, what took the most time handles four or eight values at
  once: the search for the pulses of a band, the rotation around it, the
  transform, the pitch products, the search for transients and the analysis of
  the music. With these it needs two fifths less time than the usual one. What it
  chooses and how it sounds stay the same, and the usual build is unchanged but
  for one branch that was mispredicted half of the time.
- That second decoder needs a quarter less time than the usual one. Its transform
  handles four values at once, and what it gives is 80 dB or more above the
  difference to the usual one.
- Its build no longer asks for `log`, which it did not use, nor for `pkg-config`
  where there is none.

## opus2 0.4.0

MIT OR Apache-2.0. [Upstream](https://github.com/cijiugechu/opus2).

- Encoders and decoders pick the second build of `libopus_sys` where the processor can run it.

## serde-saphyr 3.1.0

MIT OR Apache-2.0. [Upstream](https://github.com/bourumir-wyngs/serde-saphyr).

- Reading other encodings than UTF-8 is behind the `encodings` feature, which is
  on by default. Without it, the tables of `encoding_rs` are not built.

## symphonia-bundle-flac 0.6.1+1

MPL-2.0. [Upstream](https://github.com/pdeljanov/Symphonia).

- Pictures are stepped over. They were read whole before the first packet, which
  over HTTP meant megabytes before the first sound.

## symphonia-format-isomp4 0.6.1+1

MPL-2.0. [Upstream](https://github.com/pdeljanov/Symphonia).

- Pictures are stepped over. They were read whole before the first packet, which
  over HTTP meant megabytes before the first sound.
- The `stsz`, `stco`, `co64`, `stsc` and `stts` tables reserve at most
  4096 entries before reading and grow as entries are read. Their counts come
  from the file, so a 16-byte atom claiming 2^32 entries asked for up to 64 GiB.
- `trun` no longer reads the flags of the first sample as flags of the
  atom. Certain values made it look up a size or duration that was never read,
  and panic.
- Samples of tracks without a known codec, such as the picture of a
  video, are not read. They alternate with the sound, so over HTTP every chunk
  of sound cost a seek backwards and a request of its own.
- A top-level atom that is read whole may have 96 MiB, and only the
  first `meta` is read. A `sidx` is read for up to 1024 tracks. An atom could
  claim any length, and was kept in memory as far as the stream went.

## symphonia-bundle-mp3 0.6.1+1

MPL-2.0. [Upstream](https://github.com/pdeljanov/Symphonia).

- Decoding takes less than half the time on processors with AVX2, and as long as
  before on others. What is decoded is the same to the last bit, and what is
  refused is refused for the same reason.
- Huffman codes are looked up in 57 bits that are read at once, two pairs or five
  quads for each read. The transform of eight sub-bands, and the synthesis of
  eight blocks, are done together.
- `src/lanes.rs` has the only unsafe code, for the instructions of AVX2. A test
  holds it against the code for every processor.
- It needs Rust 1.88, for functions with target features that are safe to define.

## rusty_aac 2.3.1+1

Apache-2.0. [Upstream](https://github.com/Remade-With-Rust/remade_ffmpeg_rs).

- `sbr::HighBand` is the stage that makes HE-AAC of AAC-LC, and stereo of
  HE-AAC v2, on its own, for a decoder that has its own core.
- What that stage works with exists once per thread, not once per stream: 80 KiB
  less for each.
- It builds without warnings at the usual level of the lints. Upstream asks for
  stricter ones and leaves out those it does not meet.
- Omitted: the examples, with the allocator only they need, and the plans in
  `docs`.

## symphonia-codec-aac 0.6.1+1

MPL-2.0. [Upstream](https://github.com/pdeljanov/Symphonia).

- HE-AAC and HE-AAC v2 are decoded in full, with `rusty_aac`. They were refused
  when the file announced them and played without the upper half of the spectrum
  when it did not, HE-AAC v2 in mono. AAC-LC costs what it did.

- The windows are made once, and what the synthesis works with once per thread.
  Each decoder had its own, which was more than half of its memory and most of
  the time it took to make one. What is decoded is the same to the last bit.

## symphonia-codec-alac 0.6.1+1

MPL-2.0. [Upstream](https://github.com/pdeljanov/Symphonia).

- The predictor is compiled for each of the orders that encoders use (4, 5, 6
  and 8). A second of music takes a fifth less time to decode.

## symphonia-core 0.6.1+1

MPL-2.0. [Upstream](https://github.com/pdeljanov/Symphonia).

- `MediaSourceStream` accepts rings from 2 KiB, not only above 32 KiB: each
  read from the source is at most half the ring, up to the usual 32 KiB, so a
  ring of 64 KiB or more behaves as upstream. A reader of a format that never
  reads back, such as Matroska, can keep 16 KiB per stream instead of 64 KiB.
  The probe does not grow such a ring either; it looks less far instead.
- A single read of more than 32 MiB is refused. The length comes from the file,
  and the memory was reserved before the first byte arrived.
- The probe no longer reports the first four bytes of every MP4 file as junk. They
  are the length of its first atom, which the reader goes back to.
- Test code drops the legacy `std::i16`-style imports.

## symphonia-format-mkv 0.6.1+1

MPL-2.0. [Upstream](https://github.com/pdeljanov/Symphonia).

- `CueTime` is read in Segment Ticks (RFC 9559, section 5.1.5.1.1) instead of
  nanoseconds. A seek in a file whose cues point at blocks, as those of FFmpeg
  do, took the start of the cluster for zero and went on to the next one, up to
  five seconds too far.
- What is kept in memory of cues, tags and the like is limited to 32 MiB per
  file, with at least 128 bytes counted for each element. Attachments of more
  than 8 MiB are skipped.

## serenity-voice-model 0.3.0

ISC. [Upstream](https://github.com/serenity-rs/serenity).

- Version 8 of the voice gateway instead of 4. Messages carry numbers, and after
  a resume the server sends again those that were missed. Before, a change of
  the DAVE group during a break was lost, and listeners could not decrypt what
  followed until the group changed again.
- A message is read whatever the order of its fields, and an unknown one still
  counts as received.

## tokio-tungstenite 0.30.0

MIT. [Upstream](https://github.com/snapview/tokio-tungstenite).

- Connections that bring no TLS configuration share one. Each used to build its
  own, with the root certificates and an empty session cache: 24 KB for as long
  as it was open, and a full handshake after every reconnect. With
  `rustls-tls-native-roots`, certificates added to the system are seen after a
  restart.
- `webpki-roots` 1, which 0.26 only points to.
- The TLS provider is the one installed for the process, or else aws-lc-rs.
  rustls no longer wants to guess it.

## tungstenite 0.30.0+1

MIT OR Apache-2.0. [Upstream](https://github.com/snapview/tungstenite-rs).

- After a frame larger than the configured read buffer, what follows it moves
  into a buffer of the configured size. The frame's allocation used to stay the
  read buffer for the life of the connection, and every later read zeroed all
  of it: one Discord `GUILD_CREATE` of a large server kept about 1 MiB per
  gateway connection.
- `usize::max_value()` is `usize::MAX`, for a clean build.
- The TLS provider is chosen as in tokio-tungstenite.
- Like reqwest, it is patched in rather than a workspace member, so its
  optional `native-tls` feature stays out of the checked graph. The workspace
  therefore does not run its tests.

## The mirror

`mirror/<name>-<version>/` is a published crate with its license, without its
tests, benchmarks, examples and documentation. `mirror/partial.json` lists what
is left out of a few more: of the Windows bindings only the files a build reads
are here. `mirror/upstream.lock` holds the SHA-256 of every package. CI compares
all files with crates.io and looks each package up in the RustSec database, which
Cargo's own tools do not do for a crate from Git.

Cryptography is here too, and unchanged. `aws-lc-rs` and `aws-lc-sys` are not:
65 MB of C and assembly, used only on processors that `graviola` does not support.
They come from crates.io.

```sh
python3 scripts/mirror.py add <Cargo.lock> <name@version>...   # copy packages of a lock file
python3 scripts/mirror.py verify
python3 scripts/mirror.py releases            # newer versions
python3 scripts/mirror.py patches <commit>    # the [patch.crates-io] table
```
