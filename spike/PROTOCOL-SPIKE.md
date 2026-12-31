# Barid transport spike

Status: throwaway proof of the wire, not the product. Two programs: a Rust binary for Windows and a Kotlin app for Android. The only thing they prove is that discovery, a framed transfer and a verified round trip work between the two platforms with code we control. Nothing here is a candidate for the real implementation as-is.

**This build is unauthenticated.** There is no TLS, no pairing, no key exchange and no identity check. Anything on the local network can find the Windows side, connect to it and send it a file. It is a transport proof, not a security proof. The real protocol must not ship without authentication ([ADR-005](../docs/architecture/adr/ADR-005-pairing-model.md), [ADR-006](../docs/architecture/adr/ADR-006-encryption-and-key-exchange.md)).

## What it does

1. The Windows binary advertises `_barid._tcp` over mDNS and listens on a TCP port it picked itself.
2. The Android app finds that service with Android's NSD API, resolves it, and reads the transfer port from the service's TXT record.
3. The app generates a 100 MiB file in its cache directory, hashes it, and sends it over one TCP connection.
4. The Windows side verifies every chunk, writes the file, hashes what it wrote, and sends a receipt carrying that hash.
5. The Windows side then sends a 1 MiB file back over the same connection.
6. The app verifies the returned file against its manifest, and prints one line saying what was found, what was sent, what was received and whether the hashes match.

## Discovery

| Field | Value |
| --- | --- |
| Service type | `_barid._tcp.local.` |
| SRV port | the listener port for this run, which is what a DNS-SD client connects to |
| TXT `v` | Protocol major version, `1` |
| TXT `name` | Device name, ASCII, at most 64 bytes |
| TXT `dev` | `desktop` for the Windows side |
| TXT `port` | **The TCP port the transfer listener is actually bound to** |
| TXT `caps` | `spike` |

The listener port is not fixed: it is chosen at run time and advertised in the SRV record, which is the field a DNS-SD client connects to, and repeated in the TXT record for anything reading only that. An earlier build put the fixed 47823 in the SRV record instead, which meant a peer had to know to look in TXT; with both phones using NsdManager that would have failed outright, because NsdManager reports the SRV port as the service's port. The fixed 47823 from [DECISIONS.md](../DECISIONS.md) no longer appears on the wire, and that decision now only describes the mDNS multicast port, which is 5353 and belongs to mDNS rather than to this protocol.

Android uses `NsdManager` (`_barid._tcp`, `PROTOCOL_DNS_SD`). That is the platform NSD API, which speaks mDNS underneath; the app does not implement mDNS itself and should not.

### The mDNS crate, chosen here

The Windows side uses **[`mdns-sd`](https://crates.io/crates/mdns-sd) 0.23.1** (Apache-2.0 OR MIT, [repository](https://github.com/keepsimple1/mdns-sd), accessed 30 December 2026).

Why: it is pure Rust with no async runtime requirement, so it adds no tokio or executor to the core; it registers a service with TXT properties and can fill in the host's addresses itself (`enable_addr_auto`), which is what a desktop that changes networks needs; it is maintained, with releases through 2026; and its MSRV (1.71) is below what Tauri 2 and the Android build already require. The alternative, the `dnssd` crate, binds Apple's Bonjour DNS-SD library and pulls in a native dependency on Windows, which is the thing we are trying to avoid.

This is the crate ADR-004 and `windows-architecture.md` should name when they say "a Rust mDNS shim chosen in the spike". It is a spike result, not yet an architecture decision.

## Wire format

One TCP connection per transfer. The initiator (Android) opens it and sends first; the responder (Windows) replies on the same socket when the initiator's file is complete. Nothing is interleaved.

### Frame

Every frame is a **60-byte header followed by `chunk_len` bytes of payload**.

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 16 | `session_id` |
| 16 | 4 | `file_index` (u32, big-endian) |
| 20 | 4 | `chunk_index` (u32, big-endian) |
| 24 | 4 | `chunk_len` (u32, big-endian) |
| 28 | 32 | `chunk_sha256` |

The header is exactly 60 bytes: `16 + 4 + 4 + 4 + 32`. The document states that number because the code writes it, and both implementations build the header from these five fields in this order. Any earlier figure in the planning documents (a 40-byte header) describes a protocol that was never built.

- `chunk_sha256` is the SHA-256 of the payload only. The header is not hashed.
- `chunk_len` is the payload length in bytes. The receiver reads exactly that many bytes next.
- All integers are unsigned 32-bit, big-endian.
- Maximum payload is **524288 bytes (512 KiB)**, the chunk size from [DECISIONS.md](../DECISIONS.md). A frame larger than that is a protocol error, not a big chunk.

`spike/windows` carries three unit tests that run in CI before the build: the header is 60 bytes and round-trips through the encoder and decoder, a chunk with one flipped bit is rejected, and a hostile file name cannot escape the receive directory.

### Frame kinds

`file_index` selects what the frame is.

| `file_index` | Kind | `chunk_index` | Payload |
| --- | --- | --- | --- |
| `0xFFFFFFFF` | Manifest | the file it describes (`0` or `1`) | UTF-8 JSON `{"name":…,"size":…,"sha256":…,"offset":…,"socket":{…}}` |
| `0xFFFFFFFE` | Receipt | `0` | UTF-8 JSON `{"ok":…,"size":…,"sha256":…,"resumed_from":…,"restart":…}` |
| `0xFFFFFFFD` | Resume | `0` | UTF-8 JSON, both directions: the sender asks `{"sha256":…,"size":…,"name":…}`, the receiver answers `{"identity":…,"offset":…,"size":…,"name":…}` |
| `0` | Data of the initiator's file | `0, 1, 2, …` | file bytes |
| `1` | Data of the responder's file | `0, 1, 2, …` | file bytes |

Rules:

- A file starts with its manifest frame. `size` is the whole file in bytes and `sha256` is the whole file's SHA-256 in lowercase hex.
- A manifest may also carry an optional `socket` object with the sender's own numbers, `{"send_buffer":…,"receive_buffer":…,"nodelay":…}`: the buffer sizes the operating system granted it and whether Nagle is off. The spike build from versionCode 4 sends it so that one screen shows both ends of the link. It is measurement metadata and not part of the transport: a receiver that ignores it, and a sender that omits it, both work, which is what the interop test covers.
- Data frames follow, `chunk_index` starting at 0 and increasing by one, 512 KiB each except the last, which may be shorter and must not be empty.
- The receiver knows the file ended because it has written `size` bytes; there is no end-of-file frame. A file of zero bytes is not supported by the spike.
- The receiver verifies each chunk's hash before writing it and verifies the whole file's hash before reporting success. A mismatch is a hard error that closes the connection.
- The receipt tells the sender what the receiver actually hashed on disk, so the sender can compare it with what it sent. `ok` is `true` only when the receiver's checks passed.
- The responder sends its own file (manifest with `file_index` 1, then data frames) after the receipt.
- The file name in a manifest is untrusted input: the receiver keeps only the last path component and rejects empty names, `.` and `..`.

### Session id

The initiator picks 16 bytes at random. Every frame in both directions carries it, and the responder echoes it rather than choosing its own, so one connection is one session in both directions. The receiver does not currently reject a frame whose session id differs from the manifest's; the real protocol must.

## Golden vectors, and the cross-implementation test

## Phone to phone

Both phones run the same app, so both advertise and both browse. Each registers `_barid._tcp` with its own instance name (`Barid-<model>`) and its listener port in the SRV record, and each browses the same type and resolves what it finds, filtering out its own registration by name. Android's `NsdManager` delivers discovery on the main thread, resolves one service at a time, and expects a separate listener object per request; the app follows all three.

One connection carries one file in one direction. The receiver keeps the partial, verifies the whole file, moves it into place, and answers with the receipt. There is no reply file between phones: that existed only to prove the direction was open against the desktop harness, which still sends one.

Files land in the app's own storage while unfinished, then are published to `Downloads/Barid` through MediaStore once the hash matches, so the user finds them in the Files app. A network that isolates its clients, as most guest networks do, blocks both the multicast that carries discovery and the connection that would carry the file; nothing in the app can work around that, and the screen says so.

## Resuming an interrupted transfer

A transfer that dies at 60 percent must continue from 60 percent on the next attempt, including after either side restarts. Nothing about the framing changes to do this: the sender asks one question first.

1. Before it sends anything, the sender writes a resume frame (file index `0xFFFFFFFD`) carrying the identity it is about to send: content SHA-256, size, name. A sender that never asks still works, which is how a peer from before this build is handled.
2. The receiver answers on the same connection with the byte offset it can resume from. That offset is always a whole number of chunks, because a chunk is the unit both sides write.
3. The sender then sends its manifest with an `offset` field and starts its data frames at chunk `offset / 512 KiB`. Chunk indices stay absolute, so the receiver's ordering check still catches a missing or repeated chunk.
4. The receiver's own partial store is the authority on how much it holds. If the manifest's `offset` disagrees with it, the receiver refuses the transfer rather than guessing, and the sender's next attempt asks again.

The identity is the content hash plus the size, so a renamed file is still the same file. When the sender does not know its hash yet, the identity falls back to the name plus the size; the phone always knows its hash before it sends, because it computes it while it reads the file.

Unfinished transfers live in a known place on each side: `<receive directory>/.barid-partial/` on Windows, the app's `filesDir/.barid-partial/` on the phone. Each is two files, `<identity>.part` holding the bytes and `<identity>.json` recording how many of them are real. A crash between the two is safe: the receiver trusts whichever number is smaller, so it can never claim bytes that are not on disk. On success the partial is renamed to the final name and its metadata is deleted. On a drop it is kept, and the next attempt finds it.

The hash is computed over the whole file on disk at the end of the attempt, prefix included, not over the chunks that happened to arrive. A resumed file that does not match is deleted and the receiver answers `ok: false, restart: true`; the sender then starts again from zero, once.

Both directions now end with a receipt, so either file can be retried inside the same run rather than only at the next one. The phone sends a receipt for the reply file with the same frame the Windows side sends for the phone's file: `{"ok":…,"size":…,"sha256":…,"resumed_from":…,"restart":…}`. On `ok: false` the sender re-sends that file once, immediately, and a second failure ends the run with the file left for the next attempt. The retry is one bounded loop around the whole file on each side, never inside the chunk loop, and each chunk loop only advances by writing at least one byte, because a zero-length data frame is a protocol error on both sides. Nothing can spin.

A peer that predates the reply receipt simply says nothing; the Windows side prints that it did not get one and finishes normally, because the bytes went either way.

There is no fixed deadline anywhere. The Windows side sets no read timeout at all, and the phone's read timeout is per read rather than per transfer, so any byte that arrives resets it: a link that keeps moving is never cut, and a link that has stopped is noticed within ten minutes. At 9 Mbps a 100 MiB file takes about 96 seconds, which is well inside that.

`spike/wire/golden-vectors.json` holds a small set of fixed frames in hex: a data chunk, a manifest, a receipt, an empty payload, and a corrupt case. Both test suites read that one file. The Rust tests (`cargo test` in `spike/windows`) assert that the encoder produces exactly those bytes and that the decoder returns exactly those fields. The Kotlin tests (`gradle test` in `spike/android`) assert the same through the code the phone runs, on the JVM, with no device.

The vectors pin the header and the payload bytes, not the JSON field order inside a manifest: both sides parse JSON, and key order is not significant.

`spike/android/app/src/test/java/com/barid/spike/WireInteropTest.kt` goes further: it starts the real Rust receiver, connects to it using the phone's own wire code, sends 2 MiB and checks the receipt and the reply. CI runs it in the `Cross-implementation check` job, which builds the Rust binary and points the JVM test at it through `BARID_RECEIVER`. Locally it is skipped when that variable is unset. Two implementations that disagree now fail in CI instead of on someone's network.

## What the first hardware run showed

The first run on real hardware found the device and opened the TCP connection, then failed at the first exchange on both sides. The two encoders were then compared directly: the Kotlin wire code, run on a JVM, completes a 100 MiB transfer against the Rust receiver, and both sides produce the same bytes for every frame in the vector file. So the frame format was not what failed there.

What changed as a result: every phase of the transfer now prints, on both sides, with bytes, percentage and rate, and a failure names the phase it happened in ("failed while sending the 87th chunk"), so the next run on hardware says where it stops rather than only that it stopped. The transfer is also single-flight, so a duplicate NSD resolution cannot start a second transfer over the same file.

The second run got to 20% and then the socket died when the phone's screen went off. Android freezes a background app, and a frozen app's socket dies with it. The transfer now runs under a foreground service with an ongoing notification carrying the same percentage as the screen, holds a partial wake lock for its duration, and holds a Wi-Fi lock; the service starts when the button is pressed and stops when the transfer ends. The activity also no longer shuts its worker down when it is destroyed, so a rotation or a screen-off does not end the transfer. This is what [android-architecture.md](../docs/architecture/android-architecture.md) asks for anyway.

## Throughput, measured

- 100 MiB from the Kotlin wire code to the Rust receiver over loopback, including generating the file: **0.54 s wall, about 184 MiB/s end to end**.
- Hashing and framing all 200 chunks: **0.06 s for the whole 100 MiB**, about 1.7 GB/s on a JVM.
- The Rust receiver on loopback: about 450 MiB/s.

On the phone and laptop over Wi-Fi the same transfer ran at about 0.8 MiB/s: 100 MiB in roughly two minutes, with the first tenth of the file taking about 25 seconds. That is three orders of magnitude away from what the code costs, so the code is not the ceiling.

To find out where the time actually goes, both sides now time the parts they cannot control from here:

- the receiver prints how many seconds it spent waiting on the network versus writing to disk;
- the phone prints, in its one line and in logcat, how long the send spent blocked inside socket writes.

If the phone is blocked in writes for almost the whole transfer, the socket or the link is the limit and the protocol is not. If the receiver is spending its time on disk, the laptop is. Neither number can be argued with, which is the point: guessing at Nagle, buffer sizes or per-chunk cost produced nothing useful.

Both ends now also ask for a large window instead of trusting a default: 4 MiB of receive buffer on the listener, set before the handshake so window scaling is negotiated for it, and 4 MiB of send buffer on the phone. At a 279 ms round trip, which is what a bad 2.4 GHz link produces, throughput is window divided by round trip: a default-sized window caps the transfer at well under 1 MiB/s, 1 MiB gives about 3.6 MiB/s, and a 130 Mbps link needs about 4.5 MB in flight to be bandwidth-bound at all. Windows auto-tuning only grows a window on a connection clean enough to grow into, which a link with 887 ms spikes never is, so the buffer is set explicitly. What the kernel actually granted is printed by both sides, because both platforms clamp and double these requests.

Per-chunk hashing, framing and socket buffers therefore account for well under a tenth of a percent of a transfer that took minutes on the phone. The 0.5 to 0.9 MiB/s seen on hardware was the Wi-Fi link or the phone's power state, not the protocol. Three things were still worth changing and are in: the frame is written without copying the 512 KiB payload into a second buffer, the SHA-256 digest is reused instead of created per chunk, and the socket asks for 4 MiB send and receive buffers instead of the platform default.

## What the spike deliberately does not have

No TLS, no pairing, no authentication, no encryption, no resume, no multiple files, no folders, no text or link transfer, no progress UI, no retries, no cancellation, no compression, no versioning beyond the `v` TXT record. Every one of those is in the planning documents and none of them is proven by this code.

## Build and run

Both halves build in CI, because neither can be built in the development sandbox:

- Windows binary: `.github/workflows/spike.yml`, `windows-latest` runner, `cargo test --release` then `cargo build --release`, artifact `barid-spike-windows`.
- Android APK: same workflow, `ubuntu-latest` runner with the preinstalled Android SDK, `gradle test` then `gradle assembleRelease`, artifact `barid-spike-android`. Signed with the one long-lived Barid release key (see below), so a new build installs over the previous one.
- Cross-implementation check: `ubuntu-latest`, the Rust binary built and then driven by the Kotlin wire code over loopback.

To try it with two phones: install the APK on both, open it on both, wait for each phone to appear in the other's list, tap the phone you are sending to, and send a file or the 100 MB test file. The receiving phone shows waiting, receiving with a percentage, verifying, and then where the file landed, which is Downloads/Barid in the Files app on Android 10 and later. To try it against the Windows console program instead, run `barid-spike.exe` from a terminal on the Windows machine; it is kept as a test harness and a CI target now, not as a product.

## The Android signing identity

The APK is signed with a single release key, not the debug key, because the debug key is generated fresh on every runner and every build would then need an uninstall before it would install.

- Alias `barid`, RSA 4096, PKCS#12, valid until 17 May 2054.
- Certificate SHA-256: `44:22:A7:5A:AD:40:D0:CD:7B:25:3C:48:D4:56:6A:B8:74:3C:3E:23:17:1A:B6:A7:61:2F:04:5F:20:0C:6E`
- The keystore and its password are repository secrets (`BARID_KEYSTORE_BASE64`, `BARID_KEYSTORE_PASSWORD`, `BARID_KEY_ALIAS`), decoded into the runner's temp directory and deleted with it. They are not in the repository, which is public.
- The workflow checks the built APK's signing certificate against that fingerprint, so a build signed with anything else fails the job instead of being handed over.

Losing the keystore means no further update of an installed copy is possible, ever: Android only replaces an app with one signed by the same key. It is backed up in the vault, and the password with it. Treat both as permanent.

## Constraint for the real installer

The spike has no installer. When the real one exists it must not fetch WebView2: the NSIS installer produced by Tauri downloads the WebView2 bootstrapper by default when the runtime is missing, and the product requirement allows no internet egress other than the signed update manifest. The installer therefore has to either bundle the WebView2 runtime or require it to be present, and the decision has to be made before the first release. Not solved here.
