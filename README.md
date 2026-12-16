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

The prototype supports registration, one UDP socket with deferred
notification, and one TCP client stream with a 256-byte window. Both
use the configured LAN peer. Foreground calls support bounded waits.
INT 28h services idle work. The BIOS INT 1Ch hook only handles receive
delivery and leaves PIT programming unchanged. Game compatibility and
actual hardware memory usage still need measurement.
See [the contract](docs/api-contract.md) and [RC8 comparison](docs/reuse-audit.md).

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

The second invocation checks presence. /T runs the private exchange. INT 28h services an open UDP socket. Require
both TCP PASS and UDP PASS on the host and success in DOS. Save both logs,
image hash and memory captures. Reboot to unload. The fixture models RC8 HEALTH after login using synthetic counters. It uses TCP
8023 and UDP 8024. It cannot certify the FerricNet server. Do not advance
to the Option 2 bench until the guest test passes.

### Authenticated RC8 bench

Run the following from the repo root after building. The last three
commands require the external FerricNet RC8 source tree and rustc.

    python tests/emulate.py --launch --freecom --redirect
    python tests/emulate.py --probe ok
    python tests/rc8.py PATH_TO_FERRIC_NET_RC8
    python tests/emulate.py --rc8
    python tests/emulate.py --rc8 --denied

Other --probe modes are banner, key, denied, root and invalid. The
--rc8 harness links RC8 wire, TCP and Agent source into a host process.
It exchanges frames over pipes with the COMs in Unicorn. ARP and DOS
file I/O are emulated. The disk and DIAG numbers are synthetic.

For live qualification use two isolated DOS systems. Run stock RC8
FNWIFI with DIAG enabled on the server only. Allow the client's IP.
Use a disposable test profile. AUTH sends the key in clear text and
copies may remain in packet buffers. Never use a production key or
commit credentials, raw captures or private profiles.

    python configure.py LEASE.CFG SERVER_IP --probe

On the client copy the matching FNBENCH.COM and FNLOGIN.COM into a
private bench folder. Supply the disposable server test key there as
FNTEST.KEY (32 ASCII hex digits, no newline). Boot with the packet
driver only, without AGENTD or another IP stack. Run FNBENCH.COM to
install, then FNLOGIN.COM. This transient probe borrows registration
slot 2 on an otherwise idle stack. It checks the RC8 WiFi banner,
AUTH, PWD and all 13 HEALTH fields, then closes and unregisters.
Require exit 0 and a 200 H1 line. Record both configured hashes,
redacted server results and the client output. Reboot and retire the
test key. The separate /T exercise uses the scripted peer only.

See [Phase 0 bench instructions](docs/phase0-bench.md) for FNTIME.COM,
the game timing control and the two-machine Unicorn test using the RC8
DOS server binary.
