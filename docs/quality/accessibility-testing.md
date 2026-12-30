# Accessibility testing

Related: [../ux/accessibility.md](../ux/accessibility.md)

## Planned passes per release

| Check | Method |
| --- | --- |
| Contrast tokens | automated CI check on token sets (light+dark) |
| Android TalkBack | scripted walk of all flows S1–S7; live-region rate on progress |
| Windows UIA | Accessibility Insights scan + Narrator walkthrough; keyboard-only full path |
| Focus/targets | 44 dp targets (Android), focus visuals (Windows) |
| Reflow | 200% text scaling both platforms; no clipped progress rows |
| Reduce motion | toggled OS setting honored |
| Fingerprint UX | word code announced as words; hex copyable |

Gate: no release ships with an open critical a11y defect on any core flow (send, receive, approve, resume).
