# System architecture

Status: Accepted (planning) · Related: ADR-002 · [cross-platform-architecture.md](cross-platform-architecture.md) · [../protocol/protocol-overview.md](../protocol/protocol-overview.md)

## System context (C4 level 1)

```mermaid
flowchart LR
user([User])
subgraph Caring["Barid app (per device)"]
    ui[Native UI]
end
lan[(Local Wi-Fi / LAN)]
other([Other Barid devices])
user -->|share / approve| ui
ui -->|CTP over TLS 1.3| lan
lan <--> other
```

No cloud, no account services, no telemetry: apart from the signed update manifest on his own site (DECISIONS.md), the system boundary is the LAN.

## Container view (C4 level 2)

```mermaid
flowchart TB
subgraph Android["Android device"]
    composeUI["UI — Kotlin + Jetpack Compose"]
    aCore["Barid Core (Rust) via UniFFI/JNI"]
    aOS["OS: NsdManager · Wi-Fi · MediaStore/SAF · FGS"]
end
subgraph Windows["Windows PC"]
    tauri["UI — Tauri 2: Rust shell + WebView2 web UI"]
    wCore["Barid Core (Rust) via UniFFI"]
    wOS["OS: Dnssd/Winsock · Firewall rules"]
end
composeUI --> aCore --> aOS
tauri --> wCore --> wOS
aOS <-->|CTP / TLS 1.3 (listener port)| wOS
```

## Layers & ownership

| Layer | Owner | Contents | Must not |
| --- | --- | --- | --- |
| UI shell | Per-platform (Compose / Tauri 2) | Screens, flows, native theming, system pickers/permissions | Implement wire protocol, own trust decisions |
| Core API | Rust | Async engine API: discovery, sessions, transfers, trust, history | Block UI threads; assume OS specifics |
| Engine | Rust | Transfer engine: queues, workers, resume state, hashing ([transfer-engine.md](transfer-engine.md)) | Touch UI state |
| Transport | Rust | TLS 1.3 (rustls) over TCP; framing; mDNS client implementation via platform adapters ([networking-architecture.md](networking-architecture.md)) | Hardcode platform quirks |
| Platform adapter | Per-platform thin shim | Expose OS facilities to core: interface enumeration, mDNS via NsdManager/Dnssd, storage paths, foreground service | Contain business logic |
| Persistence | Rust (SQLite + FS) | Device trust store, session state, history ([data-and-storage.md](data-and-storage.md)) | Store secrets unencrypted |

## Key data paths

- Send: UI → core createOffer(items) → engine builds manifest → TLS session → OFFER → approval → chunk stream → verify → history write.
- Receive: listener accepts → TLS + fingerprint check → OFFER → UI approval sheet → accept → engine persists receiver state → chunks → verify → save via OS storage API.

## Design consequences

- Native UIs mean UX consistency is a specification problem, not a code-reuse problem ([../ux/design-principles.md](../ux/design-principles.md)).
- One Rust core = one security surface to audit and fuzz ([security-architecture.md](security-architecture.md)).
- OS quirks (Android FGS, Windows firewall) are contained in adapters (platforms docs).
