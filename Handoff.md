# FNSTACK — Handoff

Coordination file for everyone working on this project. Claim a step here
before starting it; leave the result here when you stop.

## Current state (2026-12-16)

- Specs locked: FNSTACK v0.4 (SPEC.md), FNDRIVE v0.7, FNIPX v0.1 — all
  owner decisions ruled (see SPEC §8 / FNDRIVE §9).
- No code yet. Next step is **Phase 0** (PLAN.md): reuse audit → API
  contract note → resident prototype → measurement → report.
- Sibling repos: `kevsthabest/fndrive`, `kevsthabest/fnipx`. FerricNet
  itself lives in `kevsthabest/dynabook-agentd`; the drivers lineage is
  `kevsthabest/ferric-drivers`.

## Do not redo / do not re-derive

- IPXNET is a client-server relay protocol (DOSBox STARTSERVER, UDP 213),
  not LAN broadcast. Settled in FNSTACK-SPEC §5; do not re-open.
- TCP does not get embedded in FNDRIVE. The stack is the shared layer;
  settled in FNDRIVE v0.4+.
- FNSTACK and AGENTD/transient FerricNet clients are not concurrent in v1.
- The RC7 crash lesson is contractual: callback return paths are specified
  and tested, never implementation details.

## Claim log

| Date | Who | Step claimed | Branch | State |
|---|---|---|---|---|
| 2026-12-16 | Codex | Phase 0 audit, ABI, prototype, measurement and report | agent/codex/phase0 | active |

## Open items

- Multiplex interrupt assignment — decided in the Phase 0 contract note.
- Phase 0 go/no-go after measurement — owner's call on the report.
