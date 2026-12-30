# barid-core

The protocol core of Barid: the part of the transfer protocol that is pure logic
and can be tested without a network, a phone or a window.

This crate is where a wrong byte is cheapest to find. It owns the wire layout,
the chunking arithmetic, the hashes, the session state machine, the resume record
and version negotiation. The Android app and the Windows app are meant to call
this same code (Windows links it as a crate, Android reaches it through UniFFI),
so the two cannot drift apart on the wire.

## What it does

| Module | What it decides |
| --- | --- |
| `frame` | The 8-byte frame header (type, reserved, length) and the two payload kinds: JSON control messages and binary chunk data. Also the message-type names. |
| `decoder` | Turns a byte stream into frames, including frames split across reads, and skips frame types this version does not know. |
| `chunk` | The 68-byte chunk header that starts every data payload. |
| `chunking` | Cutting a file into 512 KiB chunks, chunk offsets and lengths, and reassembling. |
| `integrity` | SHA-256 per chunk and per file, and hex forms. |
| `manifest` | The offer manifest and its canonical hash, which is the session's identity. |
| `session` | The sender and receiver state machines, with every illegal move rejected. |
| `resume` | Which chunks a receiver holds, where a sender continues, and what happens when a resume is repeated. |
| `version` | The version and minimum version in `HELLO`, and what two peers do when they disagree. |

## What it deliberately does not do

These are separate pieces with their own problems, and mixing them in here would
make the tests slow and the crate unportable:

* **Networking.** No TCP, no sockets, no async runtime. The crate does not depend
  on `tokio` or on any OS API.
* **mDNS discovery.** The `_barid._tcp` advertisement and the UDP probe on 47823
  live in the discovery layer.
* **TLS and certificates.** The transport hands this crate bytes that are already
  inside an authenticated channel; fingerprint pinning is checked there.
* **Pairing.** `PAIR_REQUEST`, `PAIR_CHALLENGE`, `PAIR_RESPONSE` and `PAIR_CONFIRM`
  are recognised as message types but no pairing logic is here.
* **The file system.** No files are opened. Chunks are borrowed slices and
  buffers; writing them to a `.cpart` file, renaming on completion and cleaning
  up partials belong to the transfer engine.
* **Platform specifics.** No Android, Windows, Tauri or UI code, and no path
  sanitisation rules that depend on a platform's idea of a path.
* **Path sanitisation.** `security-requirements.md` requires it, and
  `protocol-specification.md` §6.2 admits version 1 does not specify a complete
  algorithm. It is a real gap, not an oversight here; see the last section.

## Building and testing

```
cargo test          # unit tests, integration tests and the doc example
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
```

The tests need nothing but Rust: no network, no device, no fixture files. The
suite finishes in well under a second, which is the point.

Continuous integration runs the same three commands on Linux and Windows
(`.github/workflows/core.yml` at the repository root). The workflow fails if the
test run reports fewer than the expected number of passing tests, so a green run
means the tests ran, not just that the build succeeded.

### What the tests are meant to prove

* A frame written by this crate reads back as the same frame, and the header is
  the 8 bytes the code writes, asserted rather than assumed.
* A chunk header is 68 bytes: the constant is the sum of the field widths, the
  sum is checked at compile time, and a test compares it with what `encode`
  produces.
* A file split into 512 KiB chunks and reassembled is byte-for-byte the original,
  including sizes that are exact multiples, one byte over, and zero.
* A single flipped bit in the middle of a file is caught by the whole-file digest
  and by the digest of the chunk that holds it, and by no other chunk.
* Every state/event pair in both state machines is checked against a table written
  out independently of the implementation, so a changed transition fails, and
  every pair not in the table is asserted to be rejected.
* Data is refused before `OFFER_ACK`, and refused again between `OFFER_ACK` and
  `BEGIN`.
* A resume continues from the first missing chunk, holes are reported as ranges,
  and resuming twice changes nothing: a duplicate chunk is not counted twice and
  produces the same plan.
* Version negotiation agrees in both directions, and two ranges that do not
  intersect are refused with error 5001.
* Random bytes fed to the frame decoder, the chunk-header decoder, the control
  message parser and the hex parser produce errors, never panics or huge
  allocations.

## Where the protocol documents are thin

Implementing the documents turned up places where they do not decide something.
Each choice below is made in code, documented at the item, and listed here so it
can be settled properly rather than inherited by accident. Numbers refer to
`docs/protocol/`.

1. **The receiver has no state between `OFFER_ACK` and `BEGIN`.** §6.3 and §6.4
   require the acknowledgement and then the begin, but `connection-lifecycle.md`
   goes straight from offer-pending to receiving. `Accepted` is added, and data
   is refused in it.
2. **The receiver has no cancelled state**, although §7.4 lets either side send
   `CANCEL` at any point. `Cancelled` is added.
3. **No state owns the handshake.** Both machines begin at drafting/idle, but
   `HELLO`, the fingerprint check and version negotiation happen before them, and
   a version failure (5001) has no session state to land in.
4. **`completing` is the sender's state but verification is the receiver's job**
   (§7.3). The sender's `completing` really means "waiting for the last
   `FILE_RESULT` and `SESSION_ACK`".
5. **`REJECT` has no resulting state.** An empty `OFFER_ACK` and a `REJECT` both
   end the offer, and the history outcome `rejected` is not a state. Both are
   treated as `Cancelled`.
6. **`fileIndex` is never defined.** The chunk header has a 4-byte `fileIndex`,
   JSON messages refer to `fileIndex`, and manifest entries have `id`. This crate
   defines `fileIndex` as the index into the manifest, with `BEGIN.order` giving
   the order of file ids to send.
7. **`RESUME_INFO` cannot describe holes.** `chunking-and-resumption.md` says a
   partial file may be sparse if a bitmap tracks it, and that the sender streams
   from `nextChunk` "and bitmap holes after nextChunk" — but the bitmap is never
   sent, and `RESUME_INFO` carries only `{id, bytesOk, nextChunk, chunkSize}`.
   With holes, the sender cannot know what to resend and the file never completes.
   This crate computes the ranges; the wire format has nowhere to put them.
8. **Resume says `chunkSize` is checked against the manifest, but the manifest has
   no chunk size.** It is negotiated in `OFFER_ACK`. The same document then says a
   changed chunk size means "a new manifest hash", which cannot be true: the
   manifest hashes file names, sizes and contents, not chunk size.
9. **Version model conflict.** §5.1 negotiates one integer (`version`,
   `minVersion`); `versioning-and-compatibility.md` writes `CTP/1.0` and says apps
   ship "N and N−1 minor support", which an integer comparison cannot express.
   This crate follows the normative spec: one integer, with `CTP/1.0` read as wire
   version 1. Version 0 is rejected.
10. **Reserved fields are unspecified on read.** §3.1 says the frame's reserved
    bytes are zero; nothing says whether a receiver must reject non-zero. They are
    written as zero and ignored on read, so a later version can use them.
11. **"Unknown control type values" is ambiguous** (§3.5): the frame type byte or
    the JSON `type` string. A new message kind is not a new frame type, and
    `versioning-and-compatibility.md` only calls new *frame* types additive. This
    crate treats an unknown JSON message type as ignorable.
12. **Zero-byte files and directory entries have no chunk**, so the rule that the
    last chunk triggers whole-file verification never fires for them. This crate
    verifies the empty file's digest directly.
13. **Chunk size is both fixed and negotiated.** DECISIONS.md says 512 KiB;
    `chunking-and-resumption.md` negotiates 64 KiB to 4 MiB with a 512 KiB default.
    This crate keeps 512 KiB as the default and still enforces the bounds, which
    satisfies both readings; one of them should be retired.
14. **Flow control is described twice, differently.** §6.4 allows at most four
    in-flight data frames; §7.2 asks for an acknowledgement every 1 MiB or four
    chunks. With 512 KiB chunks the byte rule always fires first, and there is no
    credit message, so a receiver cannot actually bound in-flight frames except by
    withholding acknowledgement.
