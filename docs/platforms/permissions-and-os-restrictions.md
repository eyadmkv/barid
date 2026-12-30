# Permissions & OS restrictions (cross-platform inventory)

Status: Accepted (planning) · Principle: every permission has a written justification; nothing requested "just in case".

## Android (API 33–15 behaviors verified vs developer.android.com, Jan 2026)

| Permission | Why | Request moment | If denied |
| --- | --- | --- | --- |
| INTERNET, ACCESS_NETWORK_STATE | LAN sockets + state | Install-time | n/a |
| NEARBY_WIFI_DEVICES (33+, neverForLocation) | NSD discovery | First discovery use | Manual IP / QR only |
| ACCESS_FINE_LOCATION (≤32 only) | Legacy discovery path | First discovery use (32-) | Manual IP / QR only |
| CHANGE_WIFI_MULTICAST_STATE | UDP-probe reception | First probe use | mDNS/QR only |
| POST_NOTIFICATIONS (33+) | FGS progress + approvals | First transfer | App must be foreground to progress; approvals in-app |
| FOREGROUND_SERVICE + FOREGROUND_SERVICE_DATA_SYNC (34+) | Active-session FGS | Manifest | Transfers limited to foreground |
| CAMERA | QR pairing | Pairing | Code entry fallback |
| Media/SAF (no broad storage) | Save receives; share APKs | Per-save | Save to app dir only |

## Windows

| Item | Handling |
| --- | --- |
| Firewall inbound rule | Installer registers (Private profile); first-run verification card; Public profile = manual opt-in |
| Local network isolation flags (corporate policies) | Discovery may fail → QR/IP guidance (honest failure UX) |
| SmartScreen/AV on unsigned binaries | Signing planned M5; docs interim |
| Background execution | Unrestricted; still visible UI/notification during sessions |

## Cross-cutting restrictions register

| Restriction | Affected platforms | Design response |
| --- | --- | --- |
| AP/client isolation | all | Unfixable; QR/IP + hotspot advice; honest empty states |
| Multicast filtering | all mobile | mDNS via system APIs + UDP probe fallback (ADR-004) |
| Background limits | Android, iOS (future) | FGS / foreground-only models respectively |
| Scoped storage | Android | MediaStore/SAF mapping (data-and-storage.md) |
