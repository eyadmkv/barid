# Release validation checklist

Run per release candidate, per platform. Sources: every quality doc above.

## Protocol & security

- Conformance vectors CTP/1.x pass on both platforms ([protocol-compatibility-testing.md](protocol-compatibility-testing.md))
- 24 h fuzz clean on parsers ([security-testing.md](security-testing.md))
- TLS audit clean; TLS 1.3-only verified
- Egress audit: zero non-LAN traffic (AC-S4)
- Approval-before-bybes trace assertions pass (AC-T7) (typo fixed in review: approval-before-bytes)
- MITM/replay/traversal sims pass (AC-S1..S3)
- Dependency audit clean

## Network & recovery

- N-1…N-10 matrix executed for the release ([network-condition-testing.md](network-condition-testing.md))
- Resume works across process death, sleep, network switch on both platforms

## Performance

Budgets met or regressions triaged ([performance-testing.md](performance-testing.md))

## UX & accessibility

- All screens pass state-coverage checklist ([../ux/screen-specifications.md](../ux/screen-specifications.md))
- A11y passes green on core flows ([accessibility-testing.md](accessibility-testing.md))

## Platform

- Android: device matrix rows pass incl. OEM + hotspot ([../platforms/android.md](../platforms/android.md))
- Windows: firewall paths, Win10+Win11, store/package smoke ([../platforms/windows.md](../platforms/windows.md))
- Artifacts signed; checksums published; install/uninstall clean
- Docs updated: compatibility matrix, changelog, protocol tags if changed
  docs/project/
