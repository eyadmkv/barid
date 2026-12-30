# ADR-001: Windows desktop technology

Status: Accepted (planning) — validation spike required before M1 exit · Date: January 2026 · Revised 30 December 2026: .NET 10, UniFFI bindings and the NSIS per-user installer (DECISIONS.md)

## Context

Windows is a first-release platform. The choice determines UI nativeness, packaging, and how easily the Rust core integrates. The brief requires evaluating technologies objectively rather than defaulting to a cross-platform UI framework.

## Requirements

- Native Windows 11 look/feel, light+dark, accessibility (UIA).
- Consumes the Rust core through UniFFI-generated bindings; no managed-server dependency.
- Signed installer; background networking without app-store restrictions.
- Long-term viability (Microsoft-backed or thriving OSS).

## Options

| Option | Nativeness | Core interop | Packaging | Risk |
| --- | --- | --- | --- | --- |
| WinUI 3 / .NET 10 | ★★★ (Mica, native controls, Fluent) | UniFFI bindings (P/Invoke underneath) — simple | NSIS .exe, per-user | WinUI 3 packaging quirks (documented by MS); Windows-only (acceptable: other platforms get native UIs) |
| WPF + .NET 10 | ★★ (mature, dated default look) | Same as above | Mature | Off-fluent look on Win11 |
| Avalonia | ★★ | Same | Good | Third-party stack; own Fluent theme approximations |
| Flutter Desktop | ★★ (own rendering) | FFI | Good | Draws entire UI (not native controls); LocalSend's choice — we deliberately differ to stay native-first |
| Tauri 2 | ★★ (web UI) | Rust-native (synergy!) | NSIS/MSI | Web-UI accessibility/perf overhead; two UI paradigms |
| Electron | ★ | node FFI | Heavy | Memory/binary size; rejected on principle of leanness |
| Qt/C++ | ★★★ | Native | Good | Dual-language C++/Rust engineering cost; licensing care |

## Decision

WinUI 3 on .NET 10 for the Windows shell, consuming the Rust core through UniFFI-generated bindings. .NET 10 is the current LTS; .NET 8 left support on 10 November 2026. Windows is the only XAML platform in scope, so WinUI 3's platform exclusivity costs nothing today; future platforms were already decided to be native (ADR-002).

## Consequences

- ✅ Most native result for the primary desktop audience; UIA accessibility; a plain .exe with an NSIS installer, installed per-user and distributed from his own site.
- ✅ .NET desktop app can call Rust through the UniFFI-generated bindings without a runtime bridge.
- ⚠️ Spike M1 must validate: the per-user NSIS install (no MSIX, installed files writable by the user so the updater can replace them), FFI marshaling of async events into the UI thread, and WebView2-free UI (no web content anywhere).
- ⚠️ If the spike fails (e.g., FFI eventing friction), fallback is Avalonia — decision would be superseded by a new ADR.

## Sources

- Microsoft, "Windows App SDK / WinUI 3" docs — developer.microsoft.com/windows/apps (accessed Jan 2026)
- Microsoft, ".NET desktop with WinUI" guidance (accessed Jan 2026)
