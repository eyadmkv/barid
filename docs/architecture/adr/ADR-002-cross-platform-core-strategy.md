# ADR-002: Cross-platform core strategy — shared Rust core, native UIs

Status: Accepted · Date: January 2026

## Context

Platforms: Android (Kotlin) + Windows now; Linux/macOS/iOS later. The protocol must beplatform-independent and independently implementable; the UI must feel native. Sharing a UIframework for code-reuse was explicitly not a goal; sharing logic without shipping web techwas.

## Requirements

- One implementation of protocol/crypto/transfer logic (single audit + fuzz surface).
- Deterministic behavior across platforms; no GC pressure in transfer hot path.
- Swappable UIs; thin platform shells; memory-safe networking.

## Options

| Option | Logic sharing | Nativeness | Team skill fit | Risks |
| --- | --- | --- | --- | --- |
| Rust core + native UIs (UniFFI/C-ABI) | Full | Full | Needs Rust skills | FFI complexity, async bridging |
| Kotlin Multiplatform core | Full (JVM/native) | Full | High for Android | Windows/.NET interop awkward; Kotlin/Native TLS/sockets less mature than Rust ecosystem |
| Per-platform duplicates (Kotlin + C#), shared spec only | Spec only | Full | Highest | Divergence risk; double security audits; protocol bugs fixed twice |
| Compose Multiplatform UI | Full | Medium (non-native on Windows) | High | Violates native-feel goal on Windows |
| Flutter everywhere (LocalSend's approach) | Full | Medium | — | Same violation; we differentiate deliberately |
| C++ core + bindings | Full | Full | Moderate | Memory-safety risk in security-critical code |

## Decision

Rust core (tokio async runtime, rustls TLS, SQLite via rusqlite) exposed throughUniFFI to Kotlin and a C ABI to .NET. UIs are native per platform(ADR-001). The wire protocol is also specified independently sothird parties can implement clients in any language(../protocol/protocol-specification.md) — the core isan implementation of the spec, not the definition of it.

## Consequences

- ✅ One place for TLS, hashing, resume state; fuzz once (security-architecture.md).
- ✅ Memory-safe async networking; excellent crypto crates (rustls, ed25519).
- ✅ Future platforms (Swift/Kotlin/.NET) all bind the same core.
- ⚠️ Costs: build tooling (cargo-ndk, MSVC), FFI event pump design (callback interface with UI-thread dispatch), team must learn Rust.
- ⚠️ Mitigations: keep FFI surface small (~15 calls + 1 event interface); protocol conformance suite doubles as FFI regression tests (../quality/protocol-compatibility-testing.md).

## Sources

rustls docs (rustls.dev, accessed Jan 2026); UniFFI (mozilla.github.io/uniffi-rs, accessed Jan 2026); tokio docs (accessed Jan 2026)
