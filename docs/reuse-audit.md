# Phase 0 reuse audit

Source pinned to [dynabook-agentd afb9bd64](https://github.com/kevsthabest/dynabook-agentd/tree/afb9bd64beb29145c8117d7c20adcf9456322017/ferric-net)
on ferricnet/0.2.0-dos-ping. This snapshot identifies itself as RC6.
The local RC8 comparison below supersedes the initial fixture.

| FerricNet path and lines | Treatment |
| --- | --- |
| src/lib.rs 10–20, src/wire.rs 18–53, 57–90, 94–130 | Carry over the checksum, fixed-header receive checks, pseudo-header and frame writer. Pass the current peer route explicitly. |
| src/lib.rs 25–50 | Adapt ARP validation and padding to one allowed peer. Resolve afresh on each test. No forwarding. |
| src/wifi.rs 45–72 | The existing lease fields and subnet checks inform configure.py. A host prepares the image per lease. No DHCP or file I/O in the TSR. |
| dos/entry.S 90–120, 355–369 | Reuse INT 60h EtherType registration and MAC retrieval. Release handles on partial install failure. Retain storage if release fails. |
| dos/entry.S 399–531 | Adapt reserve/complete and private SS:ESP restoration. Two slots, one unfinished offer at a time. No Rust or upcall in the driver callback. See RC8 comparison below. |
| src/tcp.rs 120–173, 201–260, 337–405 | The existing endpoint waits for a SYN on 8023. It cannot initiate a drive session unchanged. Adapt sequence arithmetic, fixed flight, five retries and backoff to one active open. No general stream buffering, negotiated MSS handling, fast retransmit or full close state machine yet. |
| dos/transfer.rs 1–30, dos/entry.S 144–353 | Leave DOS calls, console loop, disk buffers, exit and reboot paths outside the resident service. No management operations. |

## Local RC8 comparison

The 2026-12-13/new-chat-3/rc8/ferric-net kit identifies itself as
1.0.0-rc.8. dos/entry.S 572�576 restores the SS:ESP pair using LSS.
Lines 729�756 restrict the single retry to CANT_SEND on a 60-byte
zero-payload IPv4 TCP ACK. Both paths are exercised by tests/emulate.py.

dos/transfer.rs 107�130 and 163�170 format the DIAG response. The fixture
models the post-login exchange only. It sends 200 H1, thirteen uppercase
hex counters with a leading space each and CRLF. The DOS client validates
length, syntax and the limits in wifi/dashboard.py 14�23. The local
dashboard.health parser accepted all thirteen synthetic values.

The real RC8 DOS listener requires a banner, authentication and DIAG.
This probe has no login and cannot be used as a full RC8 client. Run the
fixture on a separate host. Do not load the RC8 listener on the same boot.
