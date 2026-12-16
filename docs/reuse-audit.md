# Phase 0 reuse audit

Source pinned to [dynabook-agentd afb9bd64](https://github.com/kevsthabest/dynabook-agentd/tree/afb9bd64beb29145c8117d7c20adcf9456322017/ferric-net)
on ferricnet/0.2.0-dos-ping. This snapshot identifies itself as RC6.
The RC8 fixes cited by SPEC need a separate comparison before qualification.

| FerricNet path and lines | Treatment |
| --- | --- |
| src/lib.rs 10–20, src/wire.rs 18–53, 57–90, 94–130 | Carry over the checksum, fixed-header receive checks, pseudo-header and frame writer. Pass the current peer route explicitly. |
| src/lib.rs 25–50 | Adapt ARP validation and padding to one allowed peer. Resolve afresh on each test. No forwarding. |
| src/wifi.rs 45–72 | The existing lease fields and subnet checks inform configure.py. A host prepares the image per lease. No DHCP or file I/O in the TSR. |
| dos/entry.S 90–120, 355–369 | Reuse INT 60h EtherType registration and MAC retrieval. Release handles on partial install failure. Retain storage if release fails. |
| dos/entry.S 399–531 | Adapt reserve/complete and private SS:ESP restoration. Two slots, one unfinished offer at a time. No Rust or upcall in the driver callback. Compare with RC8 before hardware. |
| src/tcp.rs 120–173, 201–260, 337–405 | The existing endpoint waits for a SYN on 8023. It cannot initiate a drive session unchanged. Adapt sequence arithmetic, fixed flight, five retries and backoff to one active open. No general stream buffering, negotiated MSS handling, fast retransmit or full close state machine yet. |
| dos/transfer.rs 1–30, dos/entry.S 144–353 | Leave DOS calls, console loop, disk buffers, exit and reboot paths outside the resident service. No management operations. |

The fixture defines HEALTH CRLF and OK CRLF locally. Neither the RC8 server
wire format nor the actual server round trip has been verified. The emulator
fault-injects one failed pure ACK and checks a byte-identical retry. This
covers one regression case without claiming equivalence to RC8.
