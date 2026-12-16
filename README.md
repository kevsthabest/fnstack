# FNSTACK

A shared resident IP stack for the DynaBook's standalone DOS profiles: one
TSR on the packet driver (ATHPKT) providing UDP and TCP to resident
consumers, instead of every TSR carrying its own stack.

- **SPEC.md** — the locked design (v0.4): API surface, delivery model,
  timer discipline, memory gates.
- **PLAN.md** — the work order. Current phase: **Phase 0, the stack spike**
  (reuse audit, API contract, prototype, measurement).
- **Handoff.md** — claim log and current state. Read it before starting;
  update it when you stop.

Consumers: **FNIPX** (`kevsthabest/fnipx`, IPX-over-UDP gaming shim,
DOSBox IPXNET-compatible) first, then **FNDRIVE** (`kevsthabest/fndrive`,
FerricNet network drives). Built on FerricNet's hardware-qualified DOS
session code (`kevsthabest/dynabook-agentd`).
