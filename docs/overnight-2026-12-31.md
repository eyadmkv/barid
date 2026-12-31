# Overnight note, 31 December 2026

Written while you were asleep. Covers what v6 changes, what it does not cover, and the decisions that are still yours. No recommendations here on purpose: those are being written separately.

## What v6 changes

**versionCode 6, versionName 0.6-spike.** It is the newest commit on the `spike` branch. The phone app and the Windows exe must be updated together, as with v5.

1. **The reply file can retry inside the same run.** Until now the 1 MiB file that goes laptop to phone had no acknowledgement: if it failed its hash, the phone threw it away and the next attempt started that file from zero, which also meant sending the 100 MiB again. The phone now sends a receipt for the reply file with the same frame the Windows side already sends for the phone's file. On a failed hash the laptop sends that file again once, immediately, in the same run.
2. **Both directions are now symmetric in what they can do:** resume from a partial, verify the whole file at the end, and retry once in-run if the hash does not match. The retry is one bounded loop around a whole file on each side, never inside the chunk loop, so it cannot repeat forever.
3. **Two small asymmetries closed.** The phone now rejects a zero-length data frame, which the Windows side already did: an empty frame would have let a peer hold the receive loop open without moving the file forward. The phone also now checks that the offset in an incoming manifest matches what it actually holds, which the Windows side already did, so the two sides cannot disagree about where a resume starts.
4. **A stale sentence fixed** in `spike/PROTOCOL-SPIKE.md`: it said the socket asks for 1 MiB buffers while the paragraph above it correctly said 4 MiB.
5. **Progress is recorded more often on the phone.** The partial's recorded length is now written when a transfer ends, however it ends, not only every tenth of the file, so a drop resumes from where it actually stopped rather than from the last tenth.

## How it was checked

- Ten Rust tests, including one that resumes a file from a partial and checks the whole-file hash, one where the resumed prefix is deliberately wrong and must be thrown away, and one that rejects a reply file and watches it arrive again in the same run.
- The CI cross-implementation job, where the Kotlin wire code talks to the real Rust receiver over a socket: a transfer dropped mid-file and resumed, and a reply file dropped after one chunk and resumed, both PASSED. The run URL is in the message that carried this build.
- A loopback run of the actual binary that rejects the reply file on purpose. The console shows the rejection, the resend marked `(retry)`, and then `the phone confirms the reply file`.

## What is still not covered

- **No authentication at all.** The transport is unauthenticated by design at this stage: no pairing, no device approval, no verify words, no encryption. Anything on the same network that answers to the advertised name can receive a file, and anything that advertises the name can send one.
- **Two implementations, not one core.** The product decision is one Rust core shared through UniFFI; the spike is a Rust binary and a Kotlin app side by side, kept in step by one golden-vectors file and a cross-implementation test. Nothing in the spike changes that decision, and the core does not exist yet.
- **The Windows side is a console program.** No Tauri UI, no installer, no updater, no signing. The `.exe` is a file you run from a terminal.
- **One file each way per connection.** No multi-file or folder transfer, no queue, no cancel button.
- **Partials are never cleaned up.** A transfer that is never finished leaves its partial on disk until it is deleted by hand. There is no size cap and no age policy yet.
- **The phone app was not run from here.** Everything on the Windows side was executed; the phone side was compiled and its wire code was run on the JVM against the real receiver, but the app itself has not been launched in this environment. The phone-restart case rests on the source file being deterministic, not on a run.
- **Throughput is the link, not the code.** About 9 Mbps on his 2.4 GHz network, with the protocol at 184 MiB/s over loopback. A 100 MiB file takes about 96 seconds there. Resume makes that survivable; nothing in the app raises it.

## Decisions still open

Each line is context only. No recommendation.

- **Licence.** None chosen; `LICENSE.md` records it as pending. It interacts with wanting other people to be able to implement the protocol, so it should be settled before the first public release.
- **Windows signing.** An unsigned `.exe` shows the SmartScreen unknown-publisher wall, which many people stop at. The choice is between accepting that, buying a code signing certificate, or shipping the desktop side as a single file with nothing to install.
- **Hotspot orchestration scope.** Whether the app offers to start an Android hotspot itself for the no-router case, or leaves networking to the user. It was waiting on an on-device spike and nothing has been built either way.
- **Verify-word visualisation.** How two devices show each other that they are pairing with the right one: emoji, words, or hex only. Not built, because there is no pairing step yet.
- **QUIC transport.** Whether to add QUIC as a future capability alongside the current TCP framing. It was parked on real-world throughput data, which now exists: the protocol is not the bottleneck on the target network.
- **Android developer verification.** Whether to register the app with Google, take a limited-distribution account, or rely on the power-user install flow. It depends on Google's current policy and on how self-distribution works out.
