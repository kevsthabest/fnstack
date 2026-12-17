# FNSTACK v1 multiplex contract

Reserve INT 2Fh AH=D7h for this project. Probe before loading. A nonzero
installation response with a different signature is a collision. Fail
installation. Other multiplex IDs chain to the prior handler. Verify D7h on
the target boot before approving the allocation.

The spike supports query, registration, status and one UDP socket with a two-entry FIFO and optional callback. One TCP stream can coexist with UDP. Capabilities are 000Fh. A nonblocking UDP send with no current neighbor requests ARP and returns FF06h. Retry after servicing DOS idle. FNSTACK retains no UDP send buffer on return. ARP expires after 540 approximate BIOS ticks. No IP broadcast or off-peer send is accepted. The configured peer is fixed. Local port 8024 is reserved. A matching
query establishes presence. Consumers must check capabilities before use.
All unspecified functions return FF01h. Preserve registers except outputs,
including SS:ESP and segment registers. Caller flags survive IRET. No DOS
calls in the resident path. Call with interrupts enabled outside hardware
interrupts. No pointers retained except registered callback addresses.

| AL (hex) | Operation | Input and result |
| --- | --- | --- |
| 00 | query | AX=D7FFh, BX=4E46h, CX=5453h, DX=0100h (major/minor), SI=resident paragraphs including PSP (FNUPPER excludes its separate 191-paragraph conventional block) |
| 01 | capabilities | BX bitmap on success, bits 0â€“3 registration, UDP, deferred callbacks, TCP. FF01h means none. |
| 02 | register | CX=1 FNIPX or 2 FNDRIVE. Return BX nonzero consumer token. Reject duplicates. |
| 03 | unregister | BX token. All handles must be closed. |
| 04 | status | BX returns registered bitmap, bit 0 FNIPX, bit 1 FNDRIVE. |
| 10 | UDP open | BX token, request local port and optional far callback. Return CX handle. |
| 11 | UDP close | BX token, CX handle. Cancel queued notifications before returning. |
| 12 | UDP send | BX token, CX handle, request destination and payload. One unicast datagram, at most 1472 bytes. |
| 13 | UDP receive | BX token, CX handle, request buffer. Return source, port and actual length. Short buffer leaves datagram queued. |
| 20 | TCP connect | BX token, request peer. Return CX handle. One active client session required. |
| 21 / 22 | TCP send / receive | BX token, CX handle, request buffer. Return byte count. Short transfers allowed. |
| 23 | TCP close | BX token, CX handle, request timeout. Release on completion or timeout. |
| F0 / F1 | private test start / poll | AX=0 pending, 1 complete, 2 failed. F0 resets the test. F1 services at most one queued frame. |

### UDP endpoint lifetime

D710 binds the requested local port until D711 closes that handle.
D712 uses the bound source port on every send, including after ARP
refresh. Changing the destination port does not rebind the socket.
For IPXNET, keep the same handle open throughout registration and play.
The observed local port 8025 and relay port 213 are distinct.

### TCP progress

The registered owner repeats connect with the same peer and port after
FF06h until CX returns a handle on success. Only that owner may poll the
pending open. A second stream is refused. Send copies up to 256 bytes
and honors the peer window. Offset 18 reports bytes accepted, even if
delivery still needs an ACK. Receive drains a fixed 256-byte window.
Retry close on FF06h. A successful close or terminal close error retires
the handle. Drain received bytes before closing. The private /T test
cannot start while the public stream is allocated.

### Request layout and errors

DS:SI points to a packed 24-byte writable block for calls requiring a
request. All offsets in bytes. Words are little endian, IPv4 is four
network-order octets. Far pointers are offset then segment. No segment
wrap or overlapping request and data buffers.

| Offset | Field |
| --- | --- |
| 0 | u16 structure size, 24 |
| 2 | u16 approximate BIOS tick timeout, 0 for nonblocking, max 32767 |
| 4 | u16 local port |
| 6 | u16 peer port |
| 8 | IPv4 peer |
| 12 | far data pointer |
| 16 | u16 capacity or input length |
| 18 | u16 actual or required length |
| 20 | far UDP callback, 0000:0000 for synchronous use |

Except query and private calls, AX=0 succeeds. FF01 unsupported, FF02 busy,
FF03 invalid argument, FF04 invalid token or handle, FF05 exhausted,
FF06 would block, FF07 timeout, FF08 short buffer, FF09 peer closed,
FF0A link failure, FF0B duplicate. Synchronous waits service queued work
and use a bounded poll count even if BIOS ticks stop. TCP send counts
accepted bytes. A timeout never implicitly resubmits accepted data.

### Bounded foreground calls

AL=12h, 13h and 20h–23h use the timeout word. Zero makes one attempt.
Values 1–32767 wait inline until progress, an error, expiry, or 262,144
consecutive polls without a BIOS tick change. Each tick resets the frozen-clock
watchdog without extending the original deadline. Tick deltas account for BIOS midnight. The block is private to the
caller during the call. The wrapper temporarily zeroes and restores the
timeout. A timed-out connect or close releases the stream. A data timeout
leaves the session open. Check offset 18 for short I/O on success.
Callbacks must always pass zero and never enter a foreground wait.

### Deferred callbacks

The packet callback reserves and publishes frames only. Deferred service
validates and copies UDP into per-socket FIFO storage. Drop newest on full,
count the drop. Notify once per ready socket per pass on FNSTACK's private
stack with IF set and DF clear. Use a 16-bit far CALL with BX token, CX
handle, DS=ES=SS=FNSTACK. The consumer selects its own data segment,
performs at most one nonblocking receive on that socket and bounded
ECB/ESR work, restores registers, segments, flags and stack, then RETF
without arguments. No DOS, blocking, registration, close or recursion.
All other nested calls except query return busy. The dispatcher restores
the interrupted SS:ESP and flags. Remaining work waits for another pass.
INT 28h and foreground service handle packet transmission. INT 1Ch
chains to the previous handler and dispatches at most one UDP notification
per observed BIOS tick on a callback socket. It never transmits frames,
programs the PIT or replaces INT 08h. A queued foreground frame can be
skipped to service UDP in the second raw slot. Two occupied foreground
slots still need a foreground or DOS idle pass. If a game suppresses
BIOS ticks or breaks the chain, timer delivery stalls until another
service opportunity. Emulator tests do not establish real game latency.
