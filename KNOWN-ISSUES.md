# Known issues in this documentation set

This file was added by us after the fact. It is not part of the GLM-5.3 Flash answer; everything else in this repository is that answer, reformatted from a rendered capture. The four defects below came from a separate review, and each one has to be fixed before any of this is treated as a specification.

Status, 30 December 2026: items 1, 3 and 4 are now fixed in the documents (68-byte chunk header, Apache-2.0, .NET 10, and then the Windows stack itself moved to Tauri, see item 4). Item 2, the Android 16/17 gap, is still open.

## 1. The chunk header's stated size does not match its own field list

`docs/protocol/protocol-specification.md` section 3.3 calls the binary data header `ChunkHeader(40 B)` and then lists its fields: sessionId (16), fileIndex (4), chunkIndex (8), chunkLen (4), reserved (4) and chunkSha256 (32). Those fields add up to 68 bytes, not 40. Either the size or the field list is wrong. `docs/protocol/message-formats.md` sends DATA frames to the same section, so the error carries over to any implementation written from these documents.

## 2. The Android guidance predates Android 16 and 17

`docs/platforms/android.md`, `docs/architecture/android-architecture.md`, `docs/architecture/adr/ADR-010-android-background-strategy.md` and `docs/platforms/permissions-and-os-restrictions.md` stop at Android 15 behaviour. Two things are missing as a result: any targetSdk guidance, and the local-network runtime permission that Android enforces at target SDK 37. Both are needed before an Android build plan can be followed.

## 3. LocalSend's licence is stated wrongly

`docs/product/competitive-analysis.md` and `LICENSE.md` both describe LocalSend as GPL-3.0. LocalSend is Apache-2.0: the project changed its licence from MIT to Apache-2.0 in August 2024 (localsend/localsend issue #1634). Any reasoning in those files that leans on LocalSend's copyleft, including the licence-compatibility row in `LICENSE.md`, has to be re-checked against that.

## 4. .NET 8 is treated as the settled Windows stack

`README.md`, `docs/architecture/adr/ADR-001-windows-technology.md`, `docs/architecture/windows-architecture.md`, `docs/architecture/system-architecture.md` and `docs/architecture/adr/README.md` all record WinUI 3 on .NET 8 as the accepted choice. .NET 8 leaves support on 10 November 2026, and .NET 10 is the current LTS. The Windows decision needs re-basing on a supported runtime, and ADR-001's status revisited, before code is written against it.

Fixed differently on 30 December 2026: the .NET question disappeared with the stack. ADR-001 now decides Tauri 2 over the Rust core, so no .NET runtime is pinned at all, and the documents no longer name WinUI 3 or .NET as the Windows stack.
