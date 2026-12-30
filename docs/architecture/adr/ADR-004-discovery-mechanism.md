# ADR-004: Discovery mechanism — mDNS/DNS-SD with layered fallbacks

Status: Accepted · Date: January 2026

## Context

Devices must find each other with zero configuration on: normal Wi-Fi LANs, phone-hotspot networks, and networks with client isolation (AP isolation) that block peer-to-peer multicast. Verified platform facts: Android exposes NsdManager (system mDNS; on API 33+ requires NEARBY_WIFI_DEVICES, not location); Windows offers Windows.Networking.ServiceDiscovery.Dnssd (WinRT) usable from desktop apps; raw multicast sockets on Android need MulticastLock.

## Options

| Option | Pros | Cons |
| --- | --- | --- |
| mDNS/DNS-SD (RFC 6762/6763) via platform APIs | Zero-config standard; mature OS support; name+metadata in one record | Blocked by AP isolation; OEM battery-killer variance; hotspot multicast quality varies by device (to be tested on-device — open test item) |
| UDP broadcast probe (custom, same port) | Works where multicast is filtered but broadcast passes; trivial to implement | Noisy; some APs filter broadcast too; needs its own mini-protocol |
| QR / manual IP:port | Always works; doubles as pairing | Manual effort; no ambient discovery |
| NSD via proprietary SDKs (Nearby Connections etc.) | Powerful | Google-Play-services dependency (conflicts with offline/no-vendor principle); closed source |

## Decision

Layered discovery, tried in order — each layer independently switchable:

- mDNS/DNS-SD, service _caring._tcp.local., TXT: v, fingerprint, name, dev, port (discovery-specification.md). Android: NsdManager; Windows: Dnssd API from the Rust backend (fallback mDNS shim chosen in the spike, ADR-001).
- UDP broadcast probe (port 47823/UDP, the fixed discovery port; same payload schema as mDNS TXT) for networks where mDNS is filtered — opt-in toggle, default on.
- QR direct-connect + manual IP entry — never fails; QR payload also bootstraps pairing (ADR-005).

## Consequences

- ✅ Standards-based primary path; graceful degradation; no vendor SDK dependency.
- ⚠️ Two extra mini-protocols to test; AP isolation defeats layers 1–2 by design (isolation means no peer-to-peer traffic at all — manual/hotspot guidance needed in UX help).
- ⚠️ On-device hotspot multicast verification is a required test matrix row before M2 exit (network-condition-testing.md).

## Sources

RFC 6762/6763 (accessed Jan 2026); Android NsdManager + NEARBY_WIFI_DEVICES docs (developer.android.com, accessed Jan 2026); Microsoft Dnssd API docs (learn.microsoft.com, accessed Jan 2026)
