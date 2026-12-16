# FNSTACK — Handoff

Coordination file for everyone working on this project. Claim a step here
before starting it; leave the result here when you stop.

## Current state (2026-12-16)

- Specs locked: FNSTACK v0.4 (SPEC.md), FNDRIVE v0.7, FNIPX v0.1 — all
  owner decisions ruled (see SPEC §8 / FNDRIVE §9).
- Phase 0 prototype built and emulator-tested. Qualification pending.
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
| 2026-12-16 | Codex | 0.1 RC6 reuse audit | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.2 ABI contract | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.3a resident fixture and emulator tests | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.4a emulator size measurement | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.5a interim report | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.1b locate RC8 and verify HEALTH definition | agent/codex/phase0 | active |

## Open items

- Multiplex interrupt assignment — decided in the Phase 0 contract note.
- Phase 0 go/no-go after measurement — owner's call on the report.

## Phase 0 interim report, 2026-12-16

[Reuse audit](docs/reuse-audit.md) · [API contract](docs/api-contract.md)

The available FerricNet branch ended at RC6 afb9bd64. Reused the frame
codec, checksums and packet access pattern. The source TCP endpoint is
passive. The spike implements a limited active client against a fixture.
Compare with RC8 and confirm server framing before claiming interoperability.

- python build.py produced FNSTACK.COM, 10,997 bytes, SHA-256
  822ac5a27987a66065798ed34c8557cf5453e6ca2ee7d31b55fd9bc0bb3829fa.
- python tests/emulate.py under Unicorn 2.1.4 observed INT 21h/31h DX=960
  paragraphs (15,360 bytes including PSP and private stacks). Query agrees.
  PASS presence, far returns, ARP retry, ring full, corrupt UDP rejection,
  1472-byte echo, split TCP response, pure ACK retry, FIN, midnight rollover
  and retry exhaustion.
- python tests/fixture.py passed lease and mocked socket checks.
  Loopback attempt blocked by Windows error 10013.
- HOLD consumer work. Under the standalone target in emulation only.
  Remaining evidence includes FreeDOS/QEMU, actual server, Option 2 with
  ATHPKT, LOADHIGH and S6CHECK /M before and after. Combined FNIPX and
  FNDRIVE footprint unknown. If over budget relocate buffers, then split,
  then revise using measured evidence. No boot changes or hardware runs.
