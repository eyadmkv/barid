# Glossary

| Term | Definition |
| --- | --- |
| CTP | Caring Transfer Protocol — the TLS 1.3/TCP wire protocol defined in ../protocol/ |
| Fingerprint | SHA-256 of a device certificate DER; the device's stable identity |
| TOFU | Trust On First Use — first-contact fingerprint confirmation fallback (ADR-005) |
| Pairing | Mutual exchange + pinning of fingerprints, ideally via QR |
| Trust store | Local DB of pinned peers and their trust state |
| Manifest | Immutable offer content: files (names, sizes, hashes); identity = its hash |
| Chunk | Fixed-size piece of a file (default 512 KiB) with its own SHA-256 |
| .cpart | Receiver-side partial file holding verified bytes until completion |
| Resume | Continuing a session at receiver-authoritative offsets (ADR-009) |
| Session | One offer→transfer interaction between two devices |
| Discovery | Finding nearby devices (mDNS _caring._tcp, UDP probe, QR/manual) |
| AP isolation | Network mode blocking client-to-client traffic; defeats all P2P discovery |
| MulticastLock | Android handle enabling multicast reception for raw sockets |
| FGS | Android Foreground Service (dataSync type used here) |
| TOFU gate | UI + protocol state requiring explicit confirm before unverified sessions proceed |
| multiConn | Negotiated capability allowing a second data-only connection per session |
| UniFFI | Rust tooling generating Kotlin bindings for Android (Swift for future platforms); the Windows Tauri shell links the core as a Rust crate instead |
| Conformance vectors | Version-pinned byte-level tests defining CTP compliance |
| Egress | Any network traffic leaving the LAN; Barid must produce none other than the update-manifest fetch (NFR-1) |
| Word code | Human-readable fingerprint confirmation derived from paired fingerprints |
