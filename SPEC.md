# FNSTACK — FerricNet Resident IP Stack

**Spec v2.0 — 2026-12-22 (Default FreeDOS Network Stack).**
Supersedes Spec v0.4 (locked 2026-12-16) for the default stack roadmap while
preserving 100% binary compatibility with v1 consumers (`FNIPX`, `FNDRIVE`,
`FNPROBE`).

Revision history:
- v0.1–v0.4 (2026-12-16): Phase 0 locked design — 1 UDP socket, 1 TCP stream,
  fixed peer, no DHCP/DNS/ICMP/routing/server sockets. Hardware-qualified
  `FNUPPER` (`LOADHIGH`), `FNIPX` relay registration, `FNDRIVE` 0.4d
  (`outer_sti` IF-preservation latch).
- v2.0 (2026-12-22): Expanded into the default FreeDOS network stack at the
  owner's request: live DHCP/DNS/ICMP/FTP companion tools, multi-entry ARP +
  gateway routing, 4-socket UDP with broadcast/multicast, 4-stream pipelined
  TCP (client + passive server for AGENTD and cross-platform apps), C SDK header
  (`include/fnstack.h`), and a 60 KiB (`0xF000`) resident ceiling
  (raised from the original 40 KiB `0xA000` figure — see §5).

## 1. Purpose

One lightweight, stable, high-throughput resident IPv4 stack for FreeDOS on the
DynaBook SS2000M (and compatible packet-driver DOS hosts), shared across all
network consumers instead of bundling per-app stacks (`mTCP`, private TCP):

- **Gaming (`FNIPX`):** DOSBox IPXNET relay client over UDP (`CX=1`), plus
  general multi-socket UDP with broadcast/multicast for Windows/Linux LAN and
  cross-platform games.
- **Network storage (`FNDRIVE`):** Drive redirector TCP session and UDP media
  channel (`CX=2`).
- **Remote control (`AGENTD`):** Passive TCP server (`D724`/`D725`) so AGENTD
  can run foreground over FNSTACK without embedding mTCP.
- **Everyday DOS networking (v2 companion transient tools):** `FNDHCP.COM`,
  `FNPING.COM`, `FNDNS.COM`, and `FNFTP.COM` — all transient `.COM` clients
  that talk only to `INT 2Fh AH=D7h` and add zero resident bytes.
- **Third-party / C clients:** `include/fnstack.h` for browsers (e.g.
  `dillo-dos`), IRC, HTTP/FTP clients, and custom DOS tools (`CX=3..8` or `0`).

## 2. Layering and compatibility

- **Link layer:** `ATHPKT` (`INT 60h`, ARP `0x0806` + IPv4 `0x0800`).
  `FNUPPER.COM` retains its 191-paragraph (`3,056 B`) conventional I/O
  trampoline block below `A000:0000` so DMA/pointer exclusions in `ATHPKT` are
  respected when loaded into UMBs.
- **v1 ABI preserved:** `D700` continues returning `AX=D7FFh, BX=4E46h,
  CX=5453h, DX=0100h, SI=paras`. `D701` returns `BX=03FFh` (bits 0–3 match v1;
  bits 4–9 advertise v2 features). `FNCONFIG` retains its 16-byte v1 prefix
  (`local, peer, mask, gateway`) with `dns1, dns2` appended immediately after.
- **Proven stability invariants preserved:** `0.4d` `outer_sti` boundary latch
  (`mux` + `INT 28h`), single combined `global_asm!` prelude for
  `UPPER`/`TELEMETRY`, RC8 `CANT_SEND` pure-ACK retry (expanded to 3 tries),
  tiny-window suppression + `+3/+9/+18` tick re-advertisement, and
  `0x1800B0` midnight-safe BIOS tick deltas.

## 3. Protocol surface (v2.0)

Full wire/register specification: [`docs/api-contract.md`](docs/api-contract.md).

- **ARP & routing:** 8-entry ARP cache, 540-tick lazy expiry, traffic-based
  freshness refresh, subnet mask comparison, default gateway routing,
  gratuitous ARP on `D706 SET_CONFIG` (`flags & 1`).
- **DHCP lease renewal (amendment, owner's decision 2026-12-22):** `FNDHCP`
  arms the granted lease in the resident stack (`D728`: lease seconds +
  server id, parsed from the ACK's options 51/54). A resident renewal
  engine then owns the lease lifetime per RFC 2131 §4.4.5 — unicast
  `REQUEST` at T1 (lease/2), broadcast rebind at T2 (7/8 lease), driven
  from the normal pass machinery with the raw BIOS tick unwrapped into
  a monotonic clock (the tick wraps daily at `0x1800B0`, inside a long
  lease's horizon). Expiry is fail-open: the address is kept and the
  rebind retries every ~300 s; an explicit `DHCPNAK` is the only hard
  stop (address cleared, state `LOST`). `D706 SET_CONFIG` disarms the
  engine. All lease UX lives in the one tool: `FNDHCP` prints the lease
  it armed, `FNDHCP STATUS` reads the engine back (`D729`: state,
  countdowns), `FNDHCP RENEW` forces an immediate attempt (`D72A`).
- **ICMP:** Automatic Echo Reply responder when `local_ip != 0.0.0.0`, plus
  client Echo Request/Reply API (`D730`/`D731`, 2-entry queue, payload ≤ 64 B).
- **UDP:** 4 concurrent sockets, ephemeral ports (`49152..65534`), arbitrary
  IPv4 dst (unicast, routed, `255.255.255.255`, subnet broadcast, multicast
  `224.0.0.0/4`, `0.0.0.0` source for DHCP), true sender IP/port on receive,
  optional deferred far callbacks, shared datagram pool capped at 2 per socket.
- **TCP:** 4 concurrent streams (client `D720` + server `D724`/`D725`),
  MSS = `1460`, symmetric slot 0/1 circular RX/TX rings (`4380`/`4096` B each;
  `256`/`256` B on slots 2–3), round-robin `drive_tx` scheduling, pipelined TX
  append while segments are in flight, up to 4 segments emitted per pass,
  3-dup-ACK fast retransmit, `D726` immediate RST abort, `D727` info query.
  Listeners hold no stream slot until an inbound SYN arrives.
- **Foreground demand-poll hook (amendment, 2026-12-23):** At install time
  (`.init`), FNSTACK probes `INT 2Fh AX=1684h / BX=0FD0Ah` and verifies
  `ATH5K.JLM` demand-poll verb `0x30` (`CF=0, BX=575Ah`). When present,
  foreground blocking waits (`wait.S`) issue a busy-guarded, 1-in-64 throttled
  demand-poll on stationary-clock attempts (never inside ISRs), breaking the
  `18.2 Hz` polling floor without re-enabling card IRQs. Absent verb leaves
  waits unchanged.
- **Diagnostics:** `D707` 32-byte stats counters; `/D` DHCP-ready startup flag;
  `/T` legacy self-test against `peer_ip` (`8023`/`8024`).

## 4. Companion transient tools (zero resident cost)

| Binary | Role |
| --- | --- |
| `FNSTACK.COM` / `FNUPPER.COM` | Resident IPv4 stack (low / LOADHIGH UMB + 3,056 B conventional trampoline) |
| `FNDHCP.COM` | DHCPv4 client (`DISCOVER`/`OFFER`/`REQUEST`/`ACK`), configures FNSTACK via `D706`, arms the lease for resident renewal via `D728`, writes `MTCP.CFG`-compatible lease file if requested; `STATUS`/`RENEW` verbs inspect and nudge the renewal engine |
| `FNPING.COM` | ICMP Echo client using `D730`/`D731` with tick RTT output |
| `FNDNS.COM` | RFC 1035 DNS A-record resolver (pointer compression supported) via UDP/53 and `dns1`/`dns2` from `D705` |
| `FNFTP.COM` | FTP client (USER/PASS/PWD/CWD/LIST/RETR/STOR/QUIT over dual TCP control + PASV data streams) |
| `FNAGENTD.COM` | Foreground remote test daemon speaking the `AGENTD` protocol over `D724`/`D725` with zero mTCP dependency |
| `FNSTATS.COM` | Diagnostics readout: prints the resident `D707` counters (frames, ring drops, UDP drops, TCP retransmits, ARP hits/misses) |
| `FNPROBE.COM` | Existing RC8 health probe (unchanged) |
| `FNTIME.COM` | Existing callback-timing probe (unchanged) |
| `include/fnstack.h` | C header wrapping `INT 2Fh AH=D7h` for DJGPP/Watcom/C clients |

## 5. Budgets and rules

- **Memory ceiling:** `link.ld` enforces `top <= 0xF000` (60 KiB, including
  PSP and private stacks) for both `FNSTACK.COM` and `FNUPPER.COM`.
  **Standing ceiling** (owner's decisions, 2026-12-22 and 2026-12-23): the
  original 40 KiB (`0xA000`) figure aligned with the hardware-proven Option 6
  UMB budget, but the measured Option 6 map offers a ~64 KiB contiguous upper
  block, and the throughput work (larger TCP windows, deeper RX ring, TX
  ring) needed room the 40 KiB figure no longer left. That work has landed
  and is hardware-proven; the re-baseline the temporary raise promised is
  this: `0xF000` is the standing budget, with the shipped `FNUPPER` resident
  measured at 64,272 B total (61,200 B upper, `top = 0xEF00`, 256 B of
  slack) on 2026-12-23. The `link.ld` ASSERT is the enforcement — growth
  fails the build loudly. Any change that raises the resident top must
  state its reason and its `MEM /C` evidence in the Handoff before merge,
  and the ceiling itself changes only on the owner's word.
  `FNUPPER`'s conventional I/O trampoline remains fixed at 191 paragraphs
  (`3,056 B`).
- **Timer discipline:** Read `0040:006C` defensively with `0x1800B0` midnight
  wrapping. Never reprogram the PIT or hook `INT 08h`. `INT 1Ch` remains
  RX-only and only enters service when at least one UDP callback is registered.
- **Reentrancy:** Zero DOS calls in resident code. Packet ISR writes only to
  the raw RX ring (2 slots originally; 8 since the 2026-12-22 throughput
  amendment — FNSTATS showed the 2-slot ring refusing ~7.8% of offered
  frames at an 8192 B window). Deferred callbacks run on FNSTACK's private stack
  with `IF=1`, `DF=0`, and allow at most one nonblocking `D713` on that socket.
- **Hardware qualification rule:** Offline host tests and Unicorn emulation
  verify logic and binary ABI only. Physical DynaBook qualification (Option 6
  combined `MEM /C`, `S6CHECK /M`, real Wi-Fi DHCP/ping/DNS/FTP/IPX/AGENTD)
  remains separate and requires owner go-ahead through the coordinator.

## 6. Out of scope for v2.0

- IPv6, IPv4 fragment reassembly, TLS/HTTPS (handled externally if needed),
  TCP SACK/timestamps, and resident HTTP/FTP servers.
- Unifying `FNIPXD` (direct-to-ATHPKT) with `FNSTACK`; both remain supported.

---

*End of FNSTACK spec v2.0.*
