# FNSTACK — Plan

Status: specs locked 2026-12-16 (FNSTACK v0.4, FNDRIVE v0.7, FNIPX v0.1).
This plan is the work order. Phase 0 is the only phase authorized to start on
the owner's word; later phases gate on its report.

## Phase 0 — the stack spike (deliverable: a measurement + a contract)

1. **Reuse audit.** Read the FerricNet DOS client source (repo
   `kevsthabest/dynabook-agentd`) and draw the resident-safe boundary: which
   of its session/TCP code can live in a TSR unchanged, what needs
   adaptation (own stack, no exit paths, reentrancy), what is left behind.
   Output: a short audit note in this repo (`docs/reuse-audit.md`) with
   file/line pointers.
2. **API contract note.** Fix the cross-project contract before consumers
   code against it (`docs/api-contract.md`): multiplex interrupt assignment,
   the §3 function list with calling conventions, the async upcall
   discipline (ring buffer, stack-owned deferred path, never the packet
   driver's ISR stack), the synchronous call rules, and the error model.
   FNDRIVE's wire-contract process (§5.3 of its spec) references this note.
3. **Resident prototype.** A minimal FNSTACK TSR on ATHPKT: presence query,
   one UDP socket echoing with a test peer, one TCP client session against
   the FerricNet server (HEALTH round-trip is enough). FreeDOS/QEMU first,
   then a bench boot on the DynaBook (Option 2 profile; no profile edits).
4. **Measurement.** Resident size of the prototype (target ≤ 24 KB incl.
   buffers), and the combined-footprint projection for stack + FNIPX +
   FNDRIVE under S6CHECK /M with LOADHIGH, per SPEC §4. Reported from the
   tool's own output, not estimated.
5. **Phase 0 report.** In Handoff.md: audit result, contract note link,
   measured numbers, and a go/no-go recommendation against the §4 budgets
   with the fallback ladder if the numbers miss.

Gate: no consumer (FNIPX, FNDRIVE) implementation starts before the Phase 0
report is in Handoff.md and the owner has seen it.

## After Phase 0 (sequenced, separately authorized)

- **FNIPX** (repo `kevsthabest/fnipx`) — first consumer; proves UDP,
  broadcast-relay semantics, and the upcall model.
- **FNDRIVE Phase 1** (repo `kevsthabest/fndrive`) — proves TCP + the
  redirector. Its own plan governs its phases 2–4.

## Standing constraints

- One network shape per boot in v1: FNSTACK does not run concurrently with
  AGENTD or FerricNet's transient clients (SPEC §4).
- Timer discipline (SPEC §4): no private high-rate timer chain, ever.
- Hardware claims require collected evidence (logs, S6CHECK output, hashes).
  Never claim a physical pass without it.
