# Cross-platform architecture

Status: Accepted · Related: ADR-002 · [../platforms/future-platforms.md](../platforms/future-platforms.md)

## Strategy: shared core, native shells, specified protocol

Three artifacts guarantee platform independence:

- CTP specification (language-neutral) — [../protocol/protocol-specification.md](../protocol/protocol-specification.md).
- Rust core — reference implementation of everything below the UI: UniFFI-generated Kotlin bindings on Android, and linked directly as a Rust crate by the Windows Tauri shell (ADR-001).
- Conformance vectors — byte-level tests any implementation must pass ([../quality/protocol-compatibility-testing.md](../quality/protocol-compatibility-testing.md)).

## The UniFFI contract (stability target)

| Surface | Shape |
| --- | --- |
| Lifecycle | core_init(config), core_shutdown() |
| Identity | device_identity(), set_device_name(), trust_store() CRUD |
| Discovery | discovery_start(mode), discovery_stop(), event DevicesChanged |
| Sessions | create_offer(items) -> manifest, connect_and_send(manifest, peer), accept_offer(), reject_offer(), pause/resume/cancel(session) |
| Events (single callback) | DiscoveryEvent · SessionEvent · TransferEvent · PairingEvent · ErrorEvent |
| Storage | set_download_dir(), history_query(), retention_policy() |

Rules: no UI types cross the boundary; events are data; platform adapters inject OS hooks (mDNS backend, paths, FGS controller) at init.

## Future platforms — fit check

| Platform | UI | Core reuse | New adapter work |
| --- | --- | --- | --- |
| Linux (GTK4 or Qt) | Native toolkit | Full | mDNS (Avahi via D-Bus or embedded), firewall docs, .desktop packaging |
| macOS (SwiftUI) | Native | Full | NWBrowser mDNS adapter, sandbox entitlements, notarization |
| iOS (SwiftUI) | Native | Full | Local-network privacy prompt, no true background: accept-while-foreground model (documented limitation) |

No redesign of protocol or core is required by any future platform — only a new shell + adapter (ADR-002).
