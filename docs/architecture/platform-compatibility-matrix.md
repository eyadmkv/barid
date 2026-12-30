# Platform compatibility matrix

Status: living document · Legend: ✅ planned v1.0 · 🔶 planned v1.x · 🧩 candidate · ⛔ non-goal · ❔ needs on-device validation

| Capability | Android | Windows | Linux (future) | macOS (future) | iOS (future) |
| --- | --- | --- | --- | --- | --- |
| TLS session + CTP transfer | ✅ | ✅ | ✅ (core) | ✅ (core) | ✅ (core) |
| mDNS discovery | ✅ NsdManager ❔ hotspot OEM variance | ✅ Dnssd | 🔶 Avahi adapter | 🔶 NWBrowser | 🔶 NWBrowser + local-network prompt |
| UDP-probe discovery | ✅ (+MulticastLock) | ✅ | 🔶 | 🔶 | ❔ (broadcast restrictions) |
| QR pairing | ✅ | ✅ (camera via phone? no — QR scan on phone, QR display on PC) | 🔶 | 🔶 | ✅ |
| Manual IP connect | ✅ | ✅ | ✅ | ✅ | ✅ |
| Files/folders/text/links | ✅ | ✅ | ✅ | ✅ | ✅ (Files app export) |
| Approval flow | ✅ | ✅ | ✅ | ✅ | ✅ |
| Pause/resume/retry | ✅ | ✅ | ✅ | ✅ | ⚠️ limited by iOS backgrounding (documented) |
| APK sharing | 🔶 v1.x (queries policy caveat) | ⛔ n/a | — | — | — |
| Clipboard share | 🧩 | 🧩 | 🧩 | 🧩 | ❔ |
| Foreground/background | FGS dataSync (ADR-010) | unrestricted | unrestricted | unrestricted | Foreground-only |
| Hotspot orchestration | 🧩 (spike) | 🧩 (Mobile Hotspot API spike) | — | — | — |
| Store distribution | Play (after policy review) | MSIX + winget + Inno | Flathub | App Store ⚠️ GPL check | App Store ⚠️ |

Notes: iOS "✅ core" means protocol participation while app foregrounded; iOS cannot host apersistent listener — receive model must be redesigned (accept-while-open), captured infuture-platforms.md. This matrix is the single source oftruth for "what works where"; update it in every PR that changes a cell.
