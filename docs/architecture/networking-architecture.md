# Networking architecture

Status: Accepted · Related: ADR-003, ADR-004 · [../protocol/connection-lifecycle.md](../protocol/connection-lifecycle.md)

## Network reality we design for

| Environment | Behavior | Design response |
| --- | --- | --- |
| Home/office Wi-Fi (normal) | mDNS + TCP work | Primary path |
| Phone hotspot (Android AP) | Usually works; multicast quality varies per OEM; subnet isolation rare but possible | Test matrix row; UDP-probe + QR fallback |
| Windows Mobile Hotspot | PC is the AP; clients reach PC reliably | Outbound-in from phone: normal path |
| AP/client isolation (hotel, campus) | Peer-to-peer blocked entirely | No software can fix; UX help + "use manual IP on hotspot" guidance; honest failure state |
| Wi-Fi ↔ Ethernet mixed LAN | Same L2 usually; mDNS may not cross routers | mDNS TTL/scoping per spec; manual IP fallback |
| IPv6-only / dual-stack | Link-local addresses common | Discovery advertises both A/AAAA; connection tries both (spec: address list in discovery record) |

## Connection topology

- Listener: every device runs a TLS listener whenever the app is "available"; the listener port varies per run and is advertised through discovery, whose own port is fixed at UDP 47823 (DECISIONS.md).
- Sender role: dials receiver; performs handshake; drives session.
- Symmetry: both devices can be sender and receiver simultaneously (independent sessions; no shared state between sessions).
- Concurrency: one TCP connection per session; intra-session pipeline = up to 4 in-flight chunk frames (flow-controlled by receiver PROGRESS_ACK window); a second parallel connection is a negotiated capability (multiConn) for throughput on fast links.

## Interface selection

- Enumerate via platform adapter (Android: ConnectivityManager/WifiManager; Windows: GetAdaptersAddresses via core-sys call).
- Bind listener to wildcard, but advertise per-interface addresses in discovery records (mDNS TXT addr4/addr6 optional hints).
- Sender picks the route whose subnet matches the receiver's advertised address first; else tries all in order (documented in discovery spec).

## What we deliberately do not do

- No NAT traversal, no STUN/TURN, no internet fallback (ADR-003).
- No Wi-Fi Direct/Wi-Fi Aware in v1 (Android↔Android routerless is future; Windows-side Wi-Fi Direct support is a spike — tracked in [../project/open-decisions.md](../project/open-decisions.md)).
- No plaintext mode, no opportunistic encryption (ADR-006).
