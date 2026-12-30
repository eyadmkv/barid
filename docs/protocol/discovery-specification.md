# Discovery specification

Status: normative · Related: ADR-004 · discovery-architecture.md

## 1. mDNS/DNS-SD (primary)

| Field | Value |
| --- | --- |
| Service | _caring._tcp.local. |
| Port | The listener port — varies per run and is advertised here (not fixed; DECISIONS.md) |
| TXT v | Protocol major version (1) |
| TXT fingerprint | Full 64-hex fingerprint (SHA-256 of cert DER) |
| TXT name | UTF-8 device name ≤ 64 B |
| TXT dev | phone \| tablet \| desktop \| laptop |
| TXT caps | Comma-separated capability flags (resume, folders, multiConn) |
| Optional addr4/addr6 | Hints for multi-homed hosts |

Rules: re-announce on network change; goodbye packets on graceful exit where the platform API allows. Android uses NsdManager; Windows uses Dnssd; implementations MAY use embedded mDNS stacks if platform APIs lack TXT support — conformance is the wire format, not the library.

## 2. UDP probe (fallback; same semantics)

- Packet to 255.255.255.255 and each interface's subnet broadcast, UDP 47823 (the fixed discovery port), ≤ 300 B:{"proto":"caring-probe","v":1,"fingerprint":"…","name":"…","dev":"desktop","port":<listener port>,"caps":"resume"} (UTF-8, no padding).
- Announce every 1 s while send-screen active; listener replies unicast to source port with the same object. Deduped by fingerprint (discovery-architecture.md).
- MUST be disableable in settings (privacy on hostile LANs: silent mode = mDNS only? No — mDNS announces too; "invisible mode" 🔶 v1.x disables both announce paths, receive-by-IP still works).

## 3. QR payload (pairing + direct connect)

```text
caring://pair?v=1&fp=<64hex>&name=<urlencoded>&ip=<addr>&port=<listener port>&tok=<8hex one-time>&exp=<unix>
```

- fp is the identity fingerprint (pins TLS). tok is a one-time pairing token, valid 5 min, single use — bound into the PAIR handshake ([pairing-and-authentication.md](pairing-and-authentication.md)).
- ip MAY be empty (pure pairing, discovery resolves); exp ≤ now+300s.

## 4. Manual entry

ip[:port] or hostname; the port is the receiver's advertised listener port (it is not fixed). "Connection code" = the QR tok typed manually — same 5-min validity (a low-tech pairing substitute for camera-less PCs).

## 5. Multi-address behavior

Devices MAY advertise several addresses (Wi-Fi + Ethernet + IPv6). Senders try in advertised order, first TLS success wins; fingerprint check applies per attempt. Stale-entry rules: discovery-architecture.md.
