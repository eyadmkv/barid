# ADR-002: Cross-platform core strategy — shared Rust core, native UIs

Status: Accepted · Date: January 2026 · Revised 30 December 2026: Windows links the core directly as a Rust crate behind a Tauri shell, so UniFFI serves Android (ADR-001, DECISIONS.md)

## Context

Platforms: Android (Kotlin) + Windows now; Linux/macOS/iOS later. The protocol must be platform-independent and independently implementable; the UI must feel native. Sharing a UI framework for code-reuse was explicitly not a goal; sharing logic without shipping web tech was the constraint at the time. ADR-001 relaxed the web-tech part for Windows only, on 30 December 2026, where the shell is a Tauri web UI over the same core; the no-shared-UI-framework goal stands.

## Requirements

- One implementation of protocol/crypto/transfer logic (single audit + fuzz surface).
- Deterministic behavior across platforms; no GC pressure in transfer hot path.
- Swappable UIs; thin platform shells; memory-safe networking.

## Options

| Option | Logic sharing | Nativeness | Team skill fit | Risks |
| --- | --- | --- | --- | --- |
| Rust core + native UIs (UniFFI) | Full | Full | Needs Rust skills | FFI complexity, async bridging |
| Kotlin Multiplatform core | Full (JVM/native) | Full | High for Android | Windows/.NET interop awkward; Kotlin/Native TLS/sockets less mature than Rust ecosystem |
| Per-platform duplicates (Kotlin + C#), shared spec only | Spec only | Full | Highest | Divergence risk; double security audits; protocol bugs fixed twice |
| Compose Multiplatform UI | Full | Medium (non-native on Windows) | High | Shares one UI framework across platforms, which is not the goal (ADR-001) |
| Flutter everywhere (LocalSend's approach) | Full | Medium | — | Same violation; we differentiate deliberately |
| C++ core + bindings | Full | Full | Moderate | Memory-safety risk in security-critical code |

## Decision

Rust core (tokio async runtime, rustls TLS, SQLite via rusqlite) exposed through UniFFI to Kotlin, and linked directly as a Rust crate by the Windows Tauri shell (ADR-001). UIs stay per platform with no UI framework shared between them: Compose on Android, a Tauri web UI on Windows (ADR-001). The wire protocol is also specified independently so third parties can implement clients in any language (../protocol/protocol-specification.md) — the core is an implementation of the spec, not the definition of it.

## Consequences

- ✅ One place for TLS, hashing, resume state; fuzz once (security-architecture.md).
- ✅ Memory-safe async networking; excellent crypto crates (rustls, ed25519).
- ✅ Future platforms (Swift/Kotlin) all bind the same core.
- ⚠️ Costs: build tooling (cargo-ndk, MSVC), FFI event pump design (callback interface with UI-thread dispatch), team must learn Rust.
- ⚠️ Mitigations: keep FFI surface small (~15 calls + 1 event interface); protocol conformance suite doubles as FFI regression tests (../quality/protocol-compatibility-testing.md).

## Sources

rustls docs (rustls.dev, accessed Jan 2026); UniFFI (mozilla.github.io/uniffi-rs, accessed Jan 2026); tokio docs (accessed Jan 2026)
