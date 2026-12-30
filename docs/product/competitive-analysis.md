# Competitive analysis

Access date for all sources: January 2026. Claims about third-party products summarize their public documentation and widely reported public criticisms; no proprietary material is used.

## Landscape

| Product | Model | Transport/discovery | Strengths | Weaknesses relevant to us |
| --- | --- | --- | --- | --- |
| LocalSend (OSS, Apache-2.0) | Free, no accounts | HTTPS+REST on :53317, self-signed cert, mDNS _localsend._tcp (v2 protocol docs) | Privacy, offline, cross-platform, open protocol | REST-over-HTTP framing limits resume granularity; UX is functional but utilitarian; single shared codebase UI (Flutter) compromises per-platform nativeness |
| SHAREit (proprietary) | Freemium, ad-funded | Proprietary LAN protocol + hotspot orchestration | Very convenient pairing; broad content types; huge install base | Ads/trackers, promotional content, historically criticized security/privacy record; closed protocol |
| Google Quick Share | Proprietary, ecosystem | BT/BLE + Wi-Fi, Google ecosystem | Seamless on Android/ChromeOS/Windows | Ecosystem/account gravity; closed; weak for Windows↔Android privacy posture; no Linux/iOS |
| KDE Connect | OSS | Encrypted TCP, pairing-based | Deep desktop integration, plugins | Pairing/UX complexity; transfer reliability secondary to its plugin breadth |
| Snapdrop/PairDrop | OSS web | WebRTC via server signaling | Zero install in browser | Requires reaching a server (Snapdrop public server = internet); browser limits (no folder structure fidelity) |
| Cloud drives / email | Freemium | Internet | Ubiquitous | Privacy, cost, size caps, requires internet — the anti-pattern we replace |

## Positioning summary

Barid = LocalSend's principles (offline, private, open, cross-platform) × SHAREit's convenience (fast pairing, breadth) + our own additions: recovery-first transfers, trust-first pairing, and a core + native-UI architecture that keeps each platform feeling native while the protocol stays single-sourced.

## Differentiation checks (must remain true)

- We do not copy LocalSend/SHAREit branding, assets, UI, or proprietary code.
- We are protocol-compatible with neither (deliberately — independent design; interop with LocalSend is a non-goal, see [scope-and-non-goals.md](scope-and-non-goals.md)).
- Our protocol is a new, independently specified binary protocol with published conformance vectors ([../protocol/protocol-specification.md](../protocol/protocol-specification.md)) — not a fork of LocalSend's REST API (which we studied as prior art and credit where ideas overlap: fingerprint pinning, approve-before-receive are established patterns in the space).
