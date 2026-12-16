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

## Phase 0 bench prototype

Only presence and explicit test polling are implemented. The consumer API
and background delivery in [the contract](docs/api-contract.md) are pending.
The [audit](docs/reuse-audit.md) explains the RC6 baseline.

Use Python 3.12, Unicorn 2.1.4 and Rust nightly-2026-11-20 with rust-src
and llvm-tools-preview. From the repository root run

    python build.py
    python tests/emulate.py
    python tests/fixture.py

The checked-in COM uses test addresses 192.0.2.2 and 192.0.2.1. The
optional tests/fixture.py --loopback uses real local sockets. The default
test uses simulated sockets.

### FreeDOS/QEMU first

Use an isolated Ethernet test LAN with a packet driver at INT 60h and a
current lease. Keep AGENTD and transient FerricNet clients stopped.
Use the lease text containing PACKETINT, IPADDR, NETMASK and optionally
GATEWAY. On the host substitute the actual same-subnet addresses below.

    python configure.py LEASE.CFG 192.0.2.1
    python peer.py 192.0.2.1 192.0.2.2

Copy FNBENCH.COM to the guest. Regenerate for each new lease. In DOS run

    S6CHECK /M
    LH FNBENCH.COM
    FNBENCH.COM
    FNBENCH.COM /T
    S6CHECK /M

The second invocation checks presence. Only /T pumps the queue. Require
both TCP PASS and UDP PASS on the host and success in DOS. Save both logs,
image hash and memory captures. Reboot to unload. The fixture uses TCP
8023 and UDP 8024. It cannot certify the FerricNet server. Do not advance
to the Option 2 bench until the guest test passes.
