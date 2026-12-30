# Installation & distribution

Status: planned · Related: [windows.md](windows.md) · [android.md](android.md)

## Windows

| Channel | Artifact | Notes |
| --- | --- | --- |
| Direct download | Inno Setup EXE (x64) | Registers firewall rule; per-user + per-machine modes |
| Microsoft Store | MSIX | Store identity; auto-updates |
| winget | Manifest PR to winget-pkgs | Points to GitHub releases |
| Portable zip | Unpacked build | No firewall rule — first-run card guides manual allow |

Signing: decision pending (EV cert vs Azure Trusted Signing) — tracked in [../project/open-decisions.md](../project/open-decisions.md); required before v1.0 stable.

## Android

| Channel | Artifact | Notes |
| --- | --- | --- |
| Play Store | AAB | Internal → closed → production; permissions declarations + review notes (APK-sharing scope) |
| Direct APK | Signed APK | "Install unknown apps" flow documented; same signing key as Play |

## Common

- Auto-update: Windows via Store/winget only (no self-update service — egress principle, NFR-1); Android via Play; direct channels show manual update notice.
- Release artifacts are reproducible from CI; checksums published per release.
- No telemetry-gated installers, no bundled offers, no download-redirect chains (product principles).
- docs/quality/
