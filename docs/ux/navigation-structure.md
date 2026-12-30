# Navigation structure

Related: [information-architecture.md](information-architecture.md) · [platform-ux-considerations.md](platform-ux-considerations.md)

## Android (phone)

- Single-Activity + Compose; bottom navigation: Send · Receive · Transfers · More (Devices/History/Settings behind "More") — 4 slots to preserve reachability one-handed.
- "More" opens a list page (Devices, History, Settings).
- Session detail: full-screen with sticky progress header + bottom action bar (Pause/Cancel).
- Approval: bottom sheet, never dismissible by back-tap without an explicit choice.
- Predictive back enabled; state preserved across process death where OS allows.

## Windows (desktop)

- NavigationView left rail: Send · Receive · Transfers · Devices · History · Settings (footer).
- Content frame hosts views; session detail opens in-place with a back breadcrumb.
- Global receive-status pill in the title bar (available/offline) + tray icon 🔶 (M5).
- Keyboard: Ctrl+1…6 jump sections; F5 rescan devices; Esc closes approval only via explicit choice.

## Cross-platform consistency contract

Same section names, same icons' meanings, same ordering of actions within a screen; only containers/gestures differ. Enforced by review against [screen-specifications.md](screen-specifications.md).
