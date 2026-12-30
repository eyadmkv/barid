# Interaction patterns

Related: [screen-specifications.md](screen-specifications.md)

| Pattern | Spec |
| --- | --- |
| Approval sheets | Blocking, explicit accept/reject; no outside-tap dismiss; reason optional on reject |
| Drag & drop (Windows) | Drop zone overlay on Send; folder drops become folder sessions |
| System share sheet (Android) | Caring appears as share target for files/text; lands pre-filled on Send |
| Long-press / right-click menus | Device cards, history rows, file rows |
| Notifications | One per session (progress, cancellable); completion with "Open"; approval-required notification taps → approval sheet |
| Undo | Cancel is confirm-dialogged (destructive); deletes of history get undo snackbar 🔶 |
| Empty states | Illustration-lite, one sentence, one action button |
| Errors | Inline where contextual, banner for global (offline), modal only for security events |
| Live speed | EMA-smoothed; unit-aware (KB/s → MB/s → GB/s); hide when < 5 s samples |
| Pull-to-refresh (Android) / F5 (Windows) | Rescan devices |
