# Windows architecture

Status: Accepted (planning) · Related: ADR-001 · [../platforms/windows.md](../platforms/windows.md)

## Structure

```text
Caring.App (WinUI 3, .NET 10, plain .exe installed per-user by an NSIS installer)
├─ Views (XAML) / ViewModels (MVVM, CommunityToolkit.Mvvm)
├─ Services: CoreHost (host of the UniFFI-generated C# bindings), ToastService, PickerService, FirewallGuide
└─ caring_core (Rust cdylib behind UniFFI; exports ~15 functions + one event callback interface)
```

## Key design points

| Concern | Decision |
| --- | --- |
| Eventing | Core emits a serialized event struct via single callback; CoreHost marshals onto the UI dispatcher; ViewModels subscribe to an IObservable queue |
| Networking | Core owns sockets (tokio) — Winsock used transparently; app does not use .NET networking for transfers |
| Discovery | Adapter wraps Windows.Networking.ServiceDiscovery.Dnssd; fallback shim Zeroconf (NuGet) if API gaps found in spike |
| Firewall | Install performs one optional elevated step that adds an inbound allow rule for the app, Private profile only; if elevation is declined the install still completes and the first transfer falls back to the normal Windows prompt; first-run page verifies the rule and guides the Public-profile choice ([../platforms/permissions-and-os-restrictions.md](../platforms/permissions-and-os-restrictions.md)) |
| Storage | %APPDATA%\Caring for state DB; receives default to Downloads\Caring, per-transfer picker available |
| Background | Desktop apps may run freely; still a visible UI/notification while a session runs; tray icon with quick receive toggle (Should-have, M5) |
| Packaging | One output: a plain .exe with an NSIS installer, installed per-user, downloaded from his own site; updates through tauri-plugin-updater ([../updater/README.md](../updater/README.md)) |

## Spike checklist (before ADR-001 exits "validation")

- UniFFI bindings → Rust cdylib with async callback events (no deadlock on UI thread).
- Dnssd register/browse from an unpackaged desktop app.
- Per-user NSIS install + loopback-free LAN sockets confirmed.
- Fluent theming: light/dark/Mica tokens map to design tokens.
