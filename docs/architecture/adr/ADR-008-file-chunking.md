# ADR-008: File chunking — fixed 512 KiB chunks, dual-layer hashing

Status: Accepted · Date: January 2026

## Context

Chunk size determines memory use, resume granularity, pipeline efficiency, and hash cost. Whole-file hashing alone cannot verify partial progress; per-byte hashes add overhead.

## Options

| Option | Assessment |
| --- | --- |
| Fixed 64 KiB | More ACK overhead on gigabit links (thousands of frames/s) |
| Fixed 4 MiB | Chunkier resume granularity after interruption; higher memory per pipeline slot |
| Variable/content-defined (CDC) | Useful for dedupe across similar files — out of scope; adds complexity |
| Fixed 512 KiB, negotiated 64 KiB–4 MiB | ✅ ~0.5 MB memory per in-flight chunk; good pipeline depth; coarse-enough resume; SHA-256 cost negligible on modern CPUs |

## Decision

Files are transferred as an ordered sequence of fixed-size chunks (last chunk variable), default 512 KiB, negotiated at session start (bounds 64 KiB–4 MiB) via the OFFER/HELLO capability exchange. Integrity is layered:

- Chunk hash: each DATA frame carries SHA-256 of its chunk → corruption is detected and isolated immediately (chunking-and-resumption.md).
- File hash: manifest carries whole-file SHA-256 → completion requires end-to-end match before verified.
- Manifest hash: session identity = SHA-256 of canonical manifest JSON → resume lookup key.

## Consequences

- ✅ Byte-precise resume, precise corruption localization, bounded memory (transfer-engine.md).
- ⚠️ Dual hashing costs ~2 CPU passes; accepted as negligible vs. Wi-Fi throughput; mitigation if needed: hardware SHA extensions (validated in performance tests, not assumed).
- ⚠️ No dedupe benefit (accepted non-goal).
