# FNSTACK — FerricNet Resident IP Stack

**Spec v0.4 — LOCKED 2026-12-16: all §8 items ruled by the owner. Build
authorization is per-phase and separate; this lock freezes the design.**
Revision history: v0.1 initial design (2026-12-16). v0.2 folds in a technical
review pass the same day: the IPXNET client topology made explicit (§5), the
asynchronous upcall delivery contract (§3), PIT-reprogramming tolerance (§4),
and the combined-footprint memory gate (§4, amending FNDRIVE §5.2). v0.3 is
tidy-up only: the §6 cross-reference updated to FNDRIVE v0.6, and LAN
broadcast removed from the §3 UDP surface to match §5 and the minimal-API
rule.
Companion to the FNDRIVE spec (SPEC.md in this folder), which it amends: FNDRIVE
no longer embeds a private TCP implementation. FNSTACK is the shared resident
network layer underneath FNDRIVE, the IPX gaming shim, and future resident
consumers.

## 1. Purpose

One resident IP stack for the DynaBook's standalone profiles, used by every
resident network consumer instead of each carrying its own:

- **Consumer 1 — the IPX shim (§5).** Period games see a real IPX interface;
  underneath, IPX frames tunnel over UDP, wire-compatible with **DOSBox's
  IPXNET**, so the DynaBook plays against DOSBox instances (the owner's stated
  use: gaming between real hardware and DOSBox).
- **Consumer 2 — FNDRIVE.** Its FerricNet drive session (TCP) and its CD-audio
  media channel (UDP) run over FNSTACK's API. FNDRIVE's own resident code
  shrinks to the redirector and MSCDEX personalities.
- **Explicitly not a platform.** No other consumers are designed for in v1.
  The API surface is exactly what these two consumers need (§3) — the
  boil-the-ocean failure mode is rejected by construction.

Layering precedent: Novell's ODI/LSL, where the redirector (NETX) sat on a
shared protocol stack. This is that shape, Ferric parts only.

## 2. What already exists

- **FerricNet's DOS session code is the starting core.** Its TCP is
  hardware-qualified on this machine (RC8 transfer suite), including the
  pure-ACK retry and the callback stack-restore fix from the RC7 crash work.
  FNSTACK is a resident-ization and generalization of that code, not a new
  stack written from zero.
- **ATHPKT** (the standalone ATH5K packet driver) is the link layer. FNSTACK
  sits on the packet-driver interface, as FerricNet's clients do today.
- **Address configuration** reuses the profile's existing DHCP leg; FNSTACK
  consumes the resulting lease (address, mask, gateway) rather than running
  its own DHCP client.

## 3. API contract (v1 surface — complete list)

Consumers reach FNSTACK through a multiplex interrupt (assignment: the AMIS
convention or a Ferric-allocated INT 2Fh multiplex ID — fixed in the Phase 0
contract note, shared with the FNDRIVE wire-contract process).

- **Presence/version query** and consumer registration (so the stack can
  refuse a second stack instance and report its consumers in STATUS).
- **UDP:** open/close socket, send to (address, port), receive with source.
  Datagram size up to the link MTU; fragmentation is the sender's problem
  in v1 (IPX frames fit). **No LAN broadcast send in v1**: neither consumer
  needs it — IPXNET is client-server (§5) and IPX broadcast is a
  virtual-network relay function there, not a LAN function; FNDRIVE is
  unicast; DHCP is the profile's existing leg, completed before FNSTACK
  loads (§2). The minimal-API rule (§1) cuts it.
- **TCP:** one or two concurrent client sessions: connect, send, receive,
  close. Single fixed receive window per session in v1 (the FNDRIVE session
  profile); retransmit behaviour inherits the qualified FerricNet semantics.
- **Delivery model — two modes, both first-class.** The stack serves a
  synchronous consumer (FNDRIVE calls in and blocks briefly inside its own
  rules) and an asynchronous one (the IPX shim, §5), and the API must serve
  both simultaneously:
  - *Synchronous:* send/receive calls that complete or time out in-line.
  - *Asynchronous upcalls:* each UDP socket owns a **ring buffer** in the
    stack. Arriving datagrams are copied into the ring from the receive
    path; the consumer's upcall is then invoked **on the stack's own
    stack, in a bounded deferred path — never on the packet driver's
    interrupt stack** (games run tiny interrupt stacks; blowing one is a
    crash the player sees). Upcalls do bounded work only: dequeue, hand
    off, return. For the IPX consumer this is the ECB/ESR contract: the
    stack completes ECBs and invokes ESRs under exactly these rules.
  The callback return path is part of the contract, specified and tested —
  the RC7 crash lesson, applied at the API level.
- **No DNS, no routing, no server sockets in v1.** Consumers are clients and
  peer endpoints on a LAN the owner controls.

## 4. Budgets and rules

- **Memory:** the binding gate is the **combined footprint**: FNSTACK +
  IPX shim + FNDRIVE resident together, measured under the profile's
  S6CHECK /M with LOADHIGH, in the worst configuration (gaming over IPX
  with a game loaded from a mapped FNDRIVE letter — all three TSRs live at
  once, each carrying its own PSP/MCB and interrupt-wrapper overhead).
  Per-piece targets (stack ≤ 24 KB incl. buffers) remain design guidance,
  but no piece passes or fails alone; the combined measurement, reported
  firsthand in Phase 0/1, is the gate. If it misses, the fallback ladder
  applies (relocate buffers, split, revise on the S6CHECK /M evidence).
- **Timer discipline:** the stack needs a clock (TCP retransmit, ARP
  expiry) but **must not assume the 18.2 Hz timer**: DOS games — above all
  the IPX titles — routinely reprogram the PIT or hook INT 08h/1Ch. Rules:
  read time from the BIOS tick counter (0040:006C) or the PIT counter
  defensively; never install a private high-rate timer chain; treat all
  derived timers as approximate and degrade gracefully when the tick rate
  changes under it (retransmit slop is tolerable; ARP expiry is lazy and
  revalidated on use, so a distorted clock costs nothing correctness-wise).
- **Reentrancy:** the stack never calls DOS. Consumer callbacks observe the
  same discipline as FNDRIVE's core rules (own stack, bounded work, no DOS
  services from interrupt context).
- **Coexistence:** FNSTACK owns the packet driver while loaded. FerricNet's
  transient clients (which embed their own stack today) do **not** run
  concurrently with FNSTACK in v1; profiles choose one network shape per
  boot, as they already choose their stack today. AGENTD likewise keeps its
  own boot profiles. This is a stated v1 limit, not an oversight.

## 5. Consumer 1 — the IPX shim

- **DOS-facing interface:** the INT 7Ah IPX API subset period games exercise —
  ECB-based socket open/close, send packet, listen for packet, cancel, get
  local target — implemented against real game behaviour, with DOOM as the
  reference title and Transport Tycoon Deluxe as the second.
- **Wire format: DOSBox IPXNET, UDP port 213 — as a client.** IPXNET is a
  client-server relay protocol, **not** raw IPX frames blasted onto LAN UDP
  broadcast. The shim registers with an IPXNET server (a DOSBox instance in
  STARTSERVER mode) through its registration handshake; the server assigns
  the shim's virtual IPX node address and relays frames between registered
  clients. Blasting raw frames at the LAN would reach no DOSBox instance at
  all without a separate bridge, and no bridge is in this design. The
  server role is just a DOSBox instance — on LAZYDOG it can be the gaming
  peer itself, or a lightweight third instance when that suits the session.
  **The normative reference is the DOSBox source and a live DOSBox
  instance, not this paragraph**: exact framing is verified against both
  during the build's first step, and any divergence found is written back
  into this spec.
- **Broadcast semantics:** IPX broadcast (peer discovery — the load-bearing
  behaviour for games) is carried by the IPXNET server's relay semantics
  for broadcast frames, as DOSBox defines them. No LAN-level UDP broadcast
  is used or required.
- **Acceptance test:** DOOM deathmatch, DynaBook (hardware, Option 6 profile)
  ↔ DOSBox on LAZYDOG, both directions of game hosting, ≥ 20 minutes,
  no desync attributable to the tunnel. Second title: Transport Tycoon
  Deluxe, same shape.

## 6. Consumer 2 — FNDRIVE

Per the FNDRIVE spec as amended (v0.6): its drive session is one FNSTACK TCP
session; its Phase 3 media channel is FNSTACK UDP. Nothing else in FNDRIVE
changes — the redirector contract, session semantics, and security model are
unchanged; FNSTACK is below the FerricNet protocol, not a replacement for it.

## 7. Sequencing

1. **Phase 0 — stack spike:** resident-ize the FerricNet session core behind
   the §3 API; measure; report. Gate for everything below.
2. **IPX shim** (simplest consumer; proves UDP, broadcast, callback model).
3. **FNDRIVE Phase 1** (proves TCP + redirector), then its later phases.

## 8. Open items

- Multiplex interrupt assignment and the exact callback discipline (Phase 0
  contract note).
- **IPX shim packaging. RULED (2026-12-16):** a **separate TSR** (FNIPX) on
  the FNSTACK API, in its own repository — games-only boots don't pay
  FNDRIVE's cost, and vice versa.
- **Second acceptance title for §5. RULED (2026-12-16):** **Transport
  Tycoon Deluxe** (DOS), alongside DOOM as the reference title.

---

*End of FNSTACK spec v0.4 (locked).*
