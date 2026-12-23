# FNSTACK v2 multiplex contract

Reserve INT 2Fh AH=D7h for this project. Probe before loading. A nonzero
installation response with a different signature is a collision. Fail
installation. Other multiplex IDs chain to the prior handler. Verify D7h on
the target boot before approving the allocation.

FNSTACK v2 keeps **100% binary compatibility with v1** (`D700` reports
`DX=0100h`, `FNIPX` and `FNDRIVE` register as `CX=1`/`2` with unchanged bitmap
positions, and `FNPROBE` passes unchanged), while expanding the shared resident
stack into the default FreeDOS IPv4 stack:

- Up to **8 registered consumers** (`CX=1..8`, or `CX=0` dynamic slot 3..8).
- **8-entry ARP cache** with subnet/gateway routing, lazy 540-tick expiry,
  traffic-based freshness refresh, and live configuration (`D705`/`D706`).
- **4 UDP sockets** with arbitrary IPv4 destinations (LAN, routed,
  `255.255.255.255`, subnet broadcast, multicast `224.0.0.0/4`, and `0.0.0.0`
  DHCP source IP), ephemeral ports (`49152..65534`), true sender IP/port on
  receive, and optional deferred far callbacks. Local port `8024` remains
  reserved for the `/T` self-test.
- **4 concurrent TCP streams** (client `D720` and server `D724`/`D725`),
  MSS=1460, tiered circular RX/TX rings, pipelined sends (accepting data while
  segments are in flight), up to 4 segments emitted per pass, and 3-dup-ACK fast
  retransmit.
- **ICMP Echo Reply** responder and client Ping API (`D730`/`D731`).
- **Counters and control** (`D707` stats, `D726` RST abort, `D727` TCP info).
- **`/D` startup switch** to install unconfigured (`0.0.0.0`) ready for
  `FNDHCP.COM`.

All unspecified functions return `FF01h`. Preserve registers except outputs,
including `SS:ESP` and segment registers. Caller flags survive `IRET`. No DOS
calls in the resident path. Call with interrupts enabled outside hardware
interrupts; the `0.4d` `outer_sti` latch preserves the external caller's `IF`
for `DPMI` callers such as DOOM's NetISR. No pointers are retained except
registered callback addresses.

| AL (hex) | Operation | Input and result |
| --- | --- | --- |
| 00 | query | `AX=D7FFh`, `BX=4E46h`, `CX=5453h`, `DX=0100h` (v1 compat), `SI=paras` including PSP (`FNUPPER` excludes its separate 191-paragraph conventional block). Callable while busy. |
| 01 | capabilities | `BX=03FFh` on success (see bitmap below). `FF01h` means none. |
| 02 | register | `CX=1` FNIPX, `2` FNDRIVE, `3..8` fixed, or `0` dynamic slot `3..8`. Return `BX` token (`1..8`). Reject duplicates (`FF0Bh`). |
| 03 | unregister | `BX` token. All owned UDP sockets, TCP streams, and listeners must be closed (`FF02h` otherwise). |
| 04 | status | `BX` registered bitmap, bit `token-1` set (bit 0 FNIPX, bit 1 FNDRIVE, bits 2..7 consumers 3..8). |
| 05 | get config | No token required. `DS:SI` 36-byte `ConfigBlock`. |
| 06 | set config | No token required. `DS:SI` 36-byte `ConfigBlock`; updates IP/mask/gateway/DNS1/DNS2/peer, invalidates ARP cache; `flags & 1` emits gratuitous ARP when `local_ip != 0.0.0.0`. |
| 07 | get stats | No token required. `DS:SI` 32-byte `StatsBlock`. |
| 10 | UDP open | `BX` token, 24-byte request (`+4` local port, `0` = ephemeral; `+20..24` optional far callback). Return `CX` handle. Up to 4 sockets. |
| 11 | UDP close | `BX` token, `CX` handle. Cancel queued datagrams and callback before returning. |
| 12 | UDP send | `BX` token, `CX` handle, request destination (`+6` port, `+8..12` IPv4) and payload (`<= 1472 B`). Return accepted bytes at `+18`. |
| 13 | UDP receive | `BX` token, `CX` handle, request buffer. Return true source IP (`+8..12`), port (`+6`), and actual length (`+18`). Short buffer returns `FF08h` and leaves datagram queued. |
| 20 | TCP connect | `BX` token, request peer (`+4` local port or `0`, `+6` dst port, `+8..12` dst IPv4). Return `CX` stream handle. Up to 4 concurrent streams. |
| 21 / 22 | TCP send / receive | `BX` token, `CX` handle, request buffer. Pipelined TX append up to `min(len, tx_free, peer_win - flight)`. Circular RX read. Byte count at `+18`. |
| 23 | TCP close | `BX` token, `CX` stream or listen handle, request timeout. Graceful FIN close for streams (retires handle on completion, timeout, or `FF09h`); immediate close for listeners. |
| 24 | TCP listen | `BX` token, request `+4` local port (`!= 0`). Up to 2 listeners. Allocates no stream slot until an inbound SYN arrives. Returns `CX` listen handle (bit 15 set). |
| 25 | TCP accept | `BX` token, `CX` listen handle, request timeout. Transfers ownership of a connected/EOF inbound stream into caller token; writes `+6` peer port, `+8..12` peer IP, returns `CX` stream handle. `FF06h` if none pending. |
| 26 | TCP abort | `BX` token, `CX` stream or listen handle (no request block required). Emits immediate RST if active/SYN and releases handle/slot immediately. |
| 27 | TCP info | `BX` token, `CX` stream handle, 24-byte request (`size=24`). Writes `+4` state, `+6` peer port, `+8..12` peer IP, `+16` RX available, `+18` TX free. |
| 30 | ICMP ping send | `BX` token, request (`+4` id, `+6` seq, `+8..12` dst IPv4, `+12..16` far payload, `+16` len `<= 64`, `+2` timeout). Sends Echo Request via routing+ARP. |
| 31 | ICMP ping receive | `BX` token, request (`+2` timeout, `+12..16` buffer, `+16` cap). Pops queued Echo Reply (2-entry queue): `+4` id, `+6` seq, `+8..12` src IPv4, `+18` actual/required len. |
| F0 / F1 | private test start / poll | `AX=0` pending, `1` complete, `2` failed. `F0` refuses (`FF02h`) while any public TCP stream is active. `F1` services one queued frame. |

### Capability bitmap (`D701` `BX = 03FFh`)

| Bit | Value | Feature |
| --- | --- | --- |
| 0 | `0001h` | Consumer registration (`D702`–`D704`) |
| 1 | `0002h` | UDP send/receive (`D710`–`D713`) |
| 2 | `0004h` | Deferred UDP far callbacks |
| 3 | `0008h` | TCP client (`D720`–`D723`) |
| 4 | `0010h` | 8-entry ARP cache, subnet/gateway routing, `D705`/`D706` live config |
| 5 | `0020h` | 4-socket UDP, broadcast/multicast, DHCP `0.0.0.0` source, ephemeral ports |
| 6 | `0040h` | TCP server (`D724` listen / `D725` accept) |
| 7 | `0080h` | ICMP Echo Reply responder + Ping API (`D730`/`D731`) |
| 8 | `0100h` | Pipelined 4-stream TCP, MSS=1460, circular rings, fast retransmit |
| 9 | `0200h` | Stats (`D707`), TCP abort (`D726`), TCP info (`D727`) |

### UDP endpoint lifetime and delivery

`D710` binds the requested local port (or assigns an ephemeral port in
`49152..65534` when `local_port == 0`) until `D711` closes that handle. `D712`
uses the bound source port on every send, including after ARP refresh.
Changing destination IP or port does not rebind the socket. Broadcast
(`255.255.255.255` or directed subnet broadcast) and IPv4 multicast
(`224.0.0.0/4`) transmit directly with broadcast/multicast Ethernet MACs without
ARP. Unicast destinations outside the local subnet route through `gateway`.
If `local_ip == 0.0.0.0`, only UDP broadcast sends are permitted (for DHCP).

UDP receive storage uses a shared pool with a per-socket cap of **2 queued
datagrams**, matching v1 overflow semantics while isolating the 4 sockets.

### TCP progress and buffering

The registered owner repeats `D720` with the same peer IP and port after
`FF06h` until `CX` returns a handle on success. Up to 4 concurrent streams
exist across client and accepted server connections; each stream uses a tiered
circular buffer pool (`RX`/`TX` bytes sized so the TSR stays within `top <= 0xF000`,
60 KiB, including PSP and private stacks — see `link.ld` and build output).

`D721` accepts up to `min(len, tx_free, peer_win - flight)` bytes even while
unacknowledged bytes are already in flight (pipelining). One foreground send
pass emits up to four MSS-1460 segments when window and data allow. Three
duplicate ACKs trigger immediate fast retransmit of the oldest unacked segment
without waiting for exponential RTO.

Tiny-window suppression holds back window increases under 128 bytes while data
remains queued; reopening ACKs are re-advertised at `+3/+9/+18` ticks until
receive progress cancels the schedule.

Stream handles encode `((gen << 3) | slot)` with bit 15 clear. Listen handles
encode `0x8000 | (gen << 2) | slot` with bit 15 set.

### Request layout (24 bytes) and errors

`DS:SI` points to a packed 24-byte writable block for calls requiring a
request. Words are little endian; IPv4 is four network-order octets; far
pointers are offset then segment. No segment wrap or overlapping buffers.

| Offset | Field |
| --- | --- |
| 0 | `u16` structure size, `24` |
| 2 | `u16` approximate BIOS tick timeout, `0` nonblocking, max `32767` |
| 4 | `u16` local port (or ICMP id on `D730`/`D731`; TCP state on `D727`) |
| 6 | `u16` peer/source port (or ICMP seq on `D730`/`D731`) |
| 8 | IPv4 peer / destination / source |
| 12 | far data pointer |
| 16 | `u16` capacity or input length (or RX available on `D727`) |
| 18 | `u16` actual or required length (or TX free on `D727`) |
| 20 | far UDP callback, `0000:0000` for synchronous use |

### `ConfigBlock` (`D705`/`D706`, 36 bytes)

| Offset | Field |
| --- | --- |
| 0 | `u16` size, `36` |
| 2 | `u16` flags (`SET`: bit 0 = gratuitous ARP; `GET`: bit 0 = configured, bit 1 = `/D` DHCP mode) |
| 4 | IPv4 `local_ip` |
| 8 | IPv4 `netmask` |
| 12 | IPv4 `gateway` |
| 16 | IPv4 `dns1` |
| 20 | IPv4 `dns2` |
| 24 | IPv4 `peer_ip` |
| 28 | `[u8; 6]` station MAC (read-only) |
| 34 | `u16` link MTU, `1500` (read-only) |

### `StatsBlock` (`D707`, 32 bytes)

| Offset | Field |
| --- | --- |
| 0 | `u16` size, `32` |
| 2 | `u16` active mask (bits 0..3 UDP sockets, 4..7 TCP streams, 8..9 listeners, 10 ICMP reply queued) |
| 4 | `u32` `rx_frames` |
| 8 | `u32` `tx_frames` |
| 12 | `u32` `rx_drops` |
| 16 | `u32` `udp_drops` |
| 20 | `u32` `tcp_retrans` |
| 24 | `u32` `arp_hits` |
| 28 | `u32` `arp_misses` |

### `LeaseBlock` (`D728` set / `D729` get, 20 bytes)

Arms and inspects the resident DHCP renewal engine. `D728` consumes
the set form (fields marked W); `D729` returns the get form (R).
`D72A` (no block) forces an immediate renewal attempt.

| Offset | Field |
| --- | --- |
| 0 | `u16` size, `20` |
| 2 | `u8` state (R): 0 none, 1 bound, 2 renewing, 3 rebinding, 4 expired, 5 lost |
| 3 | `u8` pending (R): a renewal `REQUEST` is outstanding |
| 4 | `u32` lease seconds (W on set, R on get) |
| 8 | IPv4 granting server id (W on set, R on get) |
| 12 | `u32` seconds to the next scheduled attempt (R) |
| 16 | `u32` seconds of lease remaining, zero once expired (R) |

Set requires a configured non-zero `local_ip` and a non-zero lease,
else `FF03h`. Any `D706 SET_CONFIG` disarms the engine; `FNDHCP`
re-arms immediately after its own set. Renewal semantics (T1/T2,
fail-open expiry, NAK stop) are specified in SPEC §3.

### Error codes

Except query and private calls, `AX=0` succeeds. `FF01h` unsupported, `FF02h`
busy, `FF03h` invalid argument, `FF04h` invalid token or handle, `FF05h`
exhausted, `FF06h` would block, `FF07h` timeout, `FF08h` short buffer, `FF09h`
peer closed/reset, `FF0Ah` link failure, `FF0Bh` duplicate.

### Bounded foreground calls

`AL=12h`, `13h`, `20h`–`23h`, `25h`, `30h`, and `31h` honor the timeout word.
Zero makes one attempt. Values `1..32767` wait inline until progress, error,
expiry, or `262,144` consecutive polls without a BIOS tick change. Each tick
resets the frozen-clock watchdog without extending the deadline. Tick deltas
handle BIOS midnight rollover (`0x1800B0`). The wrapper temporarily zeroes and
restores `+2`. Timed-out `D720` or `D723` releases the stream; data timeouts
leave the session open. Callbacks must always pass zero and never wait.

### Deferred callbacks

The packet callback reserves and publishes frames into a 2-slot raw RX ring.
Deferred service validates and copies UDP datagrams into the pool. Notify once
per ready socket per pass on FNSTACK's private stack with `IF` set and `DF`
clear using a 16-bit far `CALL` (`BX` token, `CX` handle, `DS=ES=SS=FNSTACK`).
The consumer selects its own data segment, performs at most one nonblocking
`D713` receive on that socket and bounded ECB/ESR work, restores registers,
segments, flags, and stack, then `RETF` without arguments. No DOS, blocking,
registration, close, or recursion. All other nested calls except query return
busy (`FF02h`). `INT 28h` and foreground service handle transmission. `INT 1Ch`
chains to the previous handler and dispatches at most one notification per
observed BIOS tick when at least one callback socket is open; it never
transmits frames, programs the PIT, or replaces `INT 08h`.

### `FNCONFIG` binary patch layout

Immediately after the 8-byte ASCII marker `FNCONFIG`, 24 bytes are stored:
`local_ip (4) + peer_ip (4) + netmask (4) + gateway (4) + dns1 (4) + dns2 (4)`.
The first 16 bytes match v1 so `configure.py` remains unchanged.
