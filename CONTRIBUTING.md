Related: [README.md](README.md) · [SECURITY.md](SECURITY.md) · [docs/project/technical-debt-policy.md](docs/project/technical-debt-policy.md)

Thanks for helping build Barid. The project is currently in the planning/documentation phase — the highest-value contributions right now are reviews of the architecture, protocol, and UX documents, especially attempts to implement a minimal client from docs/protocol/protocol-specification.md and report ambiguities.

## Ground rules

- Offline-first is non-negotiable. No change may introduce a mandatory internet dependency, account, cloud call, ad, or telemetry. Proposals that add optional network features must document privacy impact ([docs/architecture/security-architecture.md](docs/architecture/security-architecture.md)).
- Protocol changes require an ADR. Any change to docs/protocol/ needs an Architecture Decision Record with version-compatibility analysis (ADR-011).
- No proprietary material. Do not copy code, branding, or assets from LocalSend or SHAREit. Independent implementations of documented behavior are fine.
- Decisions over discussions-of-record: record significant choices as ADRs, not in chat logs.

## Workflow

- Fork → feature branch (docs/..., feat/..., fix/...) → PR.
- PRs touching docs/protocol/ or docs/architecture/ must state which ADRs are affected.
- Every PR must keep documentation internally consistent: update the docs index, the compatibility matrix, and the glossary when terms or platforms change.
- Commit style: area: imperative summary (e.g., protocol: define CHUNK_ACK framing).

## Documentation conventions

- Markdown, sentence-case headings, tables for comparisons, Mermaid for flows.
- Every factual claim about platforms/APIs must cite a source URL and access date, or be labeled Assumption / Open question.
- Clearly mark future/proposed capabilities as Proposed or Future — never describe unimplemented features as existing.

## Reporting bugs (documentation phase)

Open an issue with: the doc file + section, the inconsistency, and the proposed correction. Security issues: see [SECURITY.md](SECURITY.md) — do not open public issues for them.

## License

No license is selected yet ([LICENSE.md](LICENSE.md)); contributions are accepted on the understanding that the final license will be a permissive/open-source license compatible with the project principles. This notice is not a license grant; a formal license decision is tracked in open-decisions.md.
