# FNSTACK — Handoff

Coordination file for everyone working on this project. Claim a step here
before starting it; leave the result here when you stop.

## Current state (2026-12-16)

- Specs locked: FNSTACK v0.4 (SPEC.md), FNDRIVE v0.7, FNIPX v0.1 — all
  owner decisions ruled (see SPEC §8 / FNDRIVE §9).
- Phase 0 through 0.3q. Authenticated RC8 HEALTH passed in independent FreeDOS guests. Game timing, Option 2 and combined memory qualification remain open.
- Sibling repos: `kevsthabest/fndrive`, `kevsthabest/fnipx`. FerricNet
  itself lives in `kevsthabest/dynabook-agentd`; the drivers lineage is
  `kevsthabest/ferric-drivers`.

## Do not redo / do not re-derive

- IPXNET is a client-server relay protocol (DOSBox STARTSERVER, UDP 213),
  not LAN broadcast. Settled in FNSTACK-SPEC §5; do not re-open.
- TCP does not get embedded in FNDRIVE. The stack is the shared layer;
  settled in FNDRIVE v0.4+.
- FNSTACK and AGENTD/transient FerricNet clients are not concurrent in v1.
- The RC7 crash lesson is contractual: callback return paths are specified
  and tested, never implementation details.

## Claim log

| Date | Who | Step claimed | Branch | State |
|---|---|---|---|---|
| 2026-12-16 | Codex | 0.1 RC6 reuse audit | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.2 ABI contract | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.3a resident fixture and emulator tests | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.4a emulator size measurement | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.5a interim report | agent/codex/phase0 | released · 35b1589 |
| 2026-12-16 | Codex | 0.1b locate RC8 and verify HEALTH definition | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3b RC8 callback and ACK retry parity | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3c RC8 HEALTH framing and parser checks | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3d FreeDOS and QEMU availability check | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3e registration and deferred UDP receive | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3f nonblocking UDP send and peer resolution | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3g public TCP client API | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3h bounded waits and game-time delivery | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3i COM launch regression in Unicorn | agent/codex/phase0 | released · 90ab133 |
| 2026-12-16 | Luna | 0.3j FreeDOS guest via EXEC shim | agent/fnstack/qemu-guest-run | released · bf0a304 |
| 2026-12-16 | Codex | 0.3k FreeCOM tail regression | agent/codex/phase0 | released |
| 2026-12-16 | Luna | 0.3l direct FreeCOM | agent/fnstack/qemu-guest-run | released · 3a8cb96 |
| 2026-12-16 | Codex | 0.3m redirected tail and RC8 HEALTH bench | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3n game callback measurement and RC8 COM pair | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3o independent FreeDOS pair runner | agent/codex/phase0 | released |
| 2026-12-16 | Luna | 0.3p independent FreeDOS pair | agent/fnstack/qemu-guest-run | released · d00c3c5 |
| 2026-12-16 | Codex | 0.3q RC8 startup and guest evidence | agent/codex/phase0 | released |
| 2026-12-16 | Luna | 0.3r FNTIME harness QEMU dry run (prep only, not timing evidence) | agent/fnstack/qemu-guest-run | released |
| 2026-12-16 | Luna | 0.3s DynaBook hardware timing runs (owner at the machine, this seat sending and recording) | agent/fnstack/qemu-guest-run | released |
| 2026-12-16 | Luna | 0.3t S6CHECK /M combined footprint measurement + FNIPX install findings | agent/fnstack/qemu-guest-run | released |
| 2026-12-16 | Luna | 0.3v FNUPPER (0.3u) DynaBook hardware trial per docs/loadhigh.md | agent/fnstack/qemu-guest-run | released |
| 2026-12-17 | Luna | 0.3w FF07 evidence for FNDRIVE run 3 (source-level) | agent/fnstack/qemu-guest-run | released |
| 2026-12-17 | Luna | 0.3x FF07 counters: instrumented FNSTACK build (FNDRIVE seat ask, owner's direction) | agent/fnstack/ff07-counters | claimed |
| 2026-12-18 | Luna | 0.4c Proposal 2C tick-STI surgical test build (owner's commission via FNDRIVE seat) | agent/fnstack/tick-sti-test | released |
| 2026-12-18 | Luna | 0.4b ARP starvation fix: traffic refresh (fix 1) + ARP on timer passes (option 2), owner's go | agent/fnstack/arp-traffic-refresh | released |
| 2026-12-18 | Luna | 0.4a FNIPX stall: ARP lifecycle diagnosis (FNDRIVE seat ask) | agent/fnstack/qemu-guest-run | released |
| 2026-12-18 | Luna | 0.3y Option 1: window re-advertisement + tiny-window suppression (owner's fix spec via FNDRIVE seat) | agent/fnstack/window-readvertise | released |
| 2026-12-18 | Luna | 0.3z Option 2: inbox 256 -> 576 B as built (layered after 0.3y) | agent/fnstack/window-readvertise | released |

## Open items

- D7h reserved per contract. Verify on the target profile.
- FreeDOS/QEMU guest evidence complete: shim run (0.3j), direct no-shim retest (0.3l), dual-guest authenticated RC8 pair (0.3p) all PASS. Open for claim: idle and active game timing, Option 2 hardware and combined memory measurements.
- Phase 0 go/no-go after measurement — owner's call on the report.

## Historical baseline at 35b1589, 2026-12-16

[Reuse audit](docs/reuse-audit.md) · [API contract](docs/api-contract.md)

The available FerricNet branch ended at RC6 afb9bd64. Reused the frame
codec, checksums and packet access pattern. The source TCP endpoint is
passive. The spike implements a limited active client against a fixture.
Compare with RC8 and confirm server framing before claiming interoperability.

- python build.py produced FNSTACK.COM, 10,997 bytes, SHA-256
  822ac5a27987a66065798ed34c8557cf5453e6ca2ee7d31b55fd9bc0bb3829fa.
- python tests/emulate.py under Unicorn 2.1.4 observed INT 21h/31h DX=960
  paragraphs (15,360 bytes including PSP and private stacks). Query agrees.
  PASS presence, far returns, ARP retry, ring full, corrupt UDP rejection,
  1472-byte echo, split TCP response, pure ACK retry, FIN, midnight rollover
  and retry exhaustion.
- python tests/fixture.py passed lease and mocked socket checks.
  Loopback attempt blocked by Windows error 10013.
- HOLD consumer work. Under the standalone target in emulation only.
  Remaining evidence includes FreeDOS/QEMU, actual server, Option 2 with
  ATHPKT, LOADHIGH and S6CHECK /M before and after. Combined FNIPX and
  FNDRIVE footprint unknown. If over budget relocate buffers, then split,
  then revise using measured evidence. No boot changes or hardware runs.

### 0.1b locate RC8 and verify HEALTH definition

Found the local 2026-12-13/new-chat-3/rc8/ferric-net kit (Cargo.toml 1.0.0-rc.8).
dos/entry.S SHA-256 61227acd0e13588075d3a2b4b8ad9b8a6d138a4ae97906e986f0429af4680569.
Lines 572–576 use LSS. Lines 729–756 only retry DH=12 on a pure ACK.
dos/transfer.rs 107–130, 163–170 and wifi/dashboard.py 14–23 define
200 H1 plus 13 uppercase hex words and CRLF. HEALTH requires DIAG.
wifi/fnet.py 112–125 expects a server banner and authentication first.
The source is a DOS listener. Do not run that listener alongside FNSTACK.

### 0.3b RC8 callback and ACK retry parity

Unicorn passed high ESP restoration, byte-identical retry on DH=12 and no retry on DH=5. 962 paragraphs. SHA-256 af0b5d331d8c559c06a3b4bb7a90c5b838312d23f04d357faea591b4c6e33994. Hardware pending.

### 0.3c RC8 HEALTH framing and parser checks

Real RC8 dashboard.health accepted 13/13 fixture counters. Unicorn passed a split 125-byte reply and refused denial, malformed, extra and out-of-range data. 1,009 paragraphs. SHA-256 003aecda37964d6b8c80fa84070458c294c4ad7d6f2ca27e52091fc633f73185. This tests post-login framing only. Authentication and a live independent server remain pending.

### 0.3d FreeDOS and QEMU availability check

Blocked for execution. No qemu-system-i386 or x86_64 executable found in the local tool and workspace search. WSL returned E_ACCESSDENIED. The RC8 runner expects Linux QEMU, mtools and jemm.img. No guest or hardware pass claimed. Reclaim guest execution when available.

### 0.3e registration and deferred UDP receive

Unicorn passed registration, two-slot receive FIFO with drop-newest, short-buffer preservation, stale handles, actual INT 28h chaining, RETF and one nested dequeue. ISR delivery stayed deferred. 1,283 paragraphs. SHA-256 2cfcc0b8846d349bbed17e22368103d15b6369b8358002cd5c72f7c26b9ccda7. One socket, fixed peer, no game scheduling claim.

### 0.3f nonblocking UDP send and peer resolution

cargo fmt --check, python build.py, python tests/emulate.py and python tests/fixture.py passed. Simulated sockets only. UDP checks covered empty, odd and 1472-byte packets, invalid peer, oversize, ARP miss and expiry, checksum and link errors.

FNSTACK.COM 16,765 bytes. SHA-256 ccf2f9d0e966fff428e0e0dc79122a21c96a2b1985b7512bb6753eb0dfc0234d.
INT 21h/31h requested 1,320 paragraphs (21,120 bytes). Standalone target
margin 3,456 bytes. Combined footprint unknown. HOLD for consumers until
FreeDOS/QEMU, live server, Option 2 and S6CHECK /M evidence. No staging,
profile edits or hardware tests.

### 0.3g public TCP client API

Unicorn executed INT 2Fh D720–D723 against a scripted peer on port 8022. PASS short send, partial ACK and suffix retransmission, duplicate data, sequence wrap, partial receive, UDP in parallel, FIN, stale handle and reset. Bench HEALTH still passed. One 256-byte window each way. 1,440 paragraphs. SHA-256 3aa4f600c80f49815bca596788e23ddfca8b3026579c57316c1947d92b31ddbd. Zero-timeout calls at this checkpoint.

### 0.3h bounded waits and game-time delivery

cargo fmt --check, python build.py, python tests/emulate.py and python tests/fixture.py passed. Simulated sockets. Covered send and receive waits, connect and close cleanup, midnight, frozen clock fallback, unchanged tick suppression, chained INT 1Ch return, UDP behind queued ARP, zero timer TX and normal idle ARP reply. No private PIT programming. Delivery requires the BIOS chain to advance or another service opportunity. No actual game pass claimed.

FNSTACK.COM 19,177 bytes, SHA-256 d631328591f9ac913e183f685e78a96fc04ac395c2056cd79d880a8ae16a6ba9.
Unicorn observed 1,471 paragraphs (23,536 bytes), leaving 1,040 bytes against the 24 KiB standalone target. Combined gate remains HOLD. Hardware, boot profiles and consumers unchanged.

### 0.3i transient COM launch test

Run `python tests/emulate.py --launch`. PASS on the unchanged 0.3h COM
(23,536 resident bytes requested). A separate PSP executed the presence
check, invalid switch and /T via the installed multiplex handler. The
scripted peer sent its UDP challenge after TCP HEALTH and FIN. The COM
echoed the payload and exited with status 0. Standard emulator and
simulated fixture tests also passed. Windows denied real loopback
(10013). FreeDOS/QEMU, live server and hardware measurements remain
pending. Use the 0.3h base image hash above and record the configured
FNBENCH.COM hash separately. Keep consumers on hold.

### 0.3j QEMU/FreeDOS guest run (Luna seat)

Guest PASS on real DOS semantics, 2026-12-16. QEMU 8.2.2
(qemu-system-i386, -cpu pentium3, -m 256, TCG), FreeDOS kernel + FreeCOM
from the FerricDOS boot image (profile 0, plain real mode, no JEMM),
Crynwr NE2000 packet driver 11.4.3 at INT 60h on an ISA NE2000
(iobase 0x300, IRQ 9). The link was QEMU's socket netdev to a frame-level
peer (tests/guest/vpeer.py) playing 192.0.2.1 — ARP, the TCP HEALTH
exchange on 8023 and the UDP echo on 8024 — because this sandbox has no
tap privileges; peer.py's socket-level checks are mirrored at frame
level. Guest console captured over COM1.

- FNBENCH.COM is byte-identical to the 0.3h FNSTACK.COM (configure.py
  with the 192.0.2.2 / 255.255.255.0 lease reproduced the checked-in
  configuration exactly): SHA-256
  d631328591f9ac913e183f685e78a96fc04ac395c2056cd79d880a8ae16a6ba9.
  Guest image SHA-256
  1ae85963c84c3c47e6afd80ace63cebadc8ff54cc13b3ee191fcf6a9f211232b.
  NE2000.COM SHA-256
  f8b4cb8d1b93210045c591e23d21f8043a5397a5769e52ca68ffdadc7a85a5cd.
- Guest log (tests/guest/evidence/guest-0.3j.log): "FNSTACK spike
  installed." / "FNSTACK spike resident (poll mode)." / "TCP OK and UDP
  echo sent. Check peer log."
- Peer log (tests/guest/evidence/vpeer-0.3j.log): TCP PASS + UDP PASS.
  The guest's TCP source port is ephemeral (49152 | n+1, src/main.rs);
  the frame peer answers to the SYN's source port.
- Finding (real, for the prototype — propose fix, do not silently
  diverge): install and status dispatch require PSP command-tail length
  exactly 0 (entry.S `cmpb $0,0x80`), but FreeCOM passes a bare
  invocation a tail of one space (length 1, verified by probe), so
  FNBENCH.COM run directly from a real shell prompt or batch file fails
  with "FNSTACK failed. Check INT60, D7, lease and peer." The Unicorn
  harness zeroes the tail, so emulation never saw this. The /T path by
  contrast expects the leading space (tail " /T", length 3). The guest
  run therefore EXEC'd FNBENCH through a shim (tests/guest/launch.asm)
  that supplies exact tails; every other step ran unmodified. Suggested
  fix: accept length 0 or a single-space tail (or trim leading spaces)
  before dispatch in _start.
- Environment note: E100PKT 0.3 on QEMU's i82550 fails its PORT
  self-test (CROM signature stays 0) in this setup; the ISA NE2000 +
  Crynwr route is the one that works here.
- Still pending after 0.3j: authenticated independent server, actual
  game timing, Option 2 hardware, S6CHECK /M combined footprint.
  Consumers remain on hold.
### 0.3j guest evidence and 0.3k FreeCOM correction

[Luna's guest logs and harness](https://github.com/kevsthabest/fnstack/tree/bf0a304/tests/guest)
show install, status, TCP and UDP PASS on the 0.3h image via EXEC shim.
The original COM exited 1 with FreeCOM's one-space tail in Unicorn.
Install and status now accept empty and single-space tails. /T and /t
require the leading space. Invalid arguments including X/T fail.

Build, tests/emulate.py, --launch, --launch --freecom and simulated
tests/fixture.py passed. FNSTACK.COM 19,189 bytes, SHA-256
a4916b227bfad9dccee90a05c9ce6bd20277de5de9b9f0ec8e78c112c457611d.
Unicorn observed 1,472 paragraphs (23,552 bytes), 1,024 bytes spare.

Repeat the NE2000 run with this COM as FNBENCH.COM directly in FreeCOM,
without launch.asm. Run FNBENCH.COM twice then FNBENCH.COM /T. Capture
the image hash, console and both peer passes. Keep consumers on hold.

### 0.3l direct FreeDOS guest retest of the 0.3k COM (Luna seat)

Direct retest PASS, no EXEC shim, 2026-12-16. Same guest setup as 0.3j
(QEMU 8.2.2, FreeDOS profile 0, Crynwr NE2000 at INT 60h, frame-level
peer on 192.0.2.1). FNBENCH.COM was invoked directly from AUTOEXEC.BAT:
twice bare, then /T. The 0.3k COM (19,189 bytes, SHA-256
a4916b227bfad9dccee90a05c9ce6bd20277de5de9b9f0ec8e78c112c457611d;
configure.py reproduced it byte-identically as FNBENCH.COM). Guest
image SHA-256
49103a6c905fe888622ac949549d6011a82c8358e6cfb05320a6549c8c6e5157.

- Guest log (tests/guest/evidence/guest-0.3l.log): "FNSTACK spike
  installed." / "FNSTACK spike resident (poll mode)." / "T-PASS"
  (the /T verdict reported via ERRORLEVEL, deliberately unredirected —
  see the note below).
- Peer log (tests/guest/evidence/vpeer-0.3l.log): TCP PASS + UDP PASS.
- The FreeCOM bare-tail failure from 0.3j is confirmed fixed in a real
  guest: install and status now succeed on the one-space tail.
- Observation (hardening note, not a blocker): the dispatch still keys
  on exact tail length. A redirected `/T` (`FNBENCH.COM /T > COM1`)
  receives the tail " /T " (length 4 — FreeCOM keeps the space before
  the redirection operator) and fails; an interactive `/T` receives
  " /T" (length 3) and passes, as here. Trimming trailing spaces in
  _start dispatch would make scripted bench logging work as written.
- Next priority per the owner: the authenticated FerricNet server
  exchange. Game timing, Option 2 hardware and the combined memory
  measurement remain outstanding. Consumers remain on hold.
### 0.3l guest retest and 0.3m authenticated bench

[Direct guest evidence](https://github.com/kevsthabest/fnstack/tree/3a8cb96/tests/guest/evidence)
confirms install, status, T-PASS and both peer passes without the shim
on 0.3k. The new 0.3m COM trims trailing ASCII spaces within the PSP
before dispatch. Redirected /T passed Unicorn. Guest retest pending.

FNSTACK.COM SHA-256 011be68eed0ae279210d612c27261eb7f0464dea5207b8c8516e54cb708175fd
(1,473 paragraphs requested, 23,568 bytes, standalone margin 1,008).
FNPROBE.COM SHA-256 6d40b45c626258c871808b024ec670ab58ee55db8b709f8cecad50ec0341bdc1
is transient. See README for configuration and test commands.

Standard emulator, both launch paths, simulated fixture and six scripted
probe cases passed. A separate host process built with RC8 TCP and Agent
accepted AUTH, PWD and HEALTH with synthetic disk counters. Wrong key
returned 530. In the denial trace the server stopped replying after
its FIN was acknowledged. The client's bounded close released the slot.
No live DOS DIAG, game, hardware or combined memory pass claimed.
Keep consumers on hold.

### 0.3n timing monitor and RC8 binary pair

[Bench instructions and interpretation](docs/phase0-bench.md).
Unchanged 0.3m stack and probe. FNTIME.COM SHA-256
dacab7ee2764dfed1ad8d71aee26ead47607c47dd663407149471aa2ec61264d.
Unicorn measured 2,256 bytes requested for the separate test monitor.
Simulated train FNT1 00000258 00000001 00000258 00000000 00000000
00000000 00000064 000004A6 00000002 00000000. Midnight, same-tick,
gap, late, invalid and idle cases passed. No real game timing claim.

Two separate Unicorn machines executed FNSTACK + FNPROBE against the
unmodified RC8 FNWIFI.COM. AUTH, PWD and HEALTH passed. Server counters
[12,12,5,1,0,0,1,0,0,0,0,3208,0] came from the running COM.
Wrong test key returned 530 and DIAG disabled returned 550. Both clients
exited with failure and released their registration as expected.
Standard emulator, launch and redirected launch, six scripted probe
cases, simulated fixture, host RC8 and build/format checks passed.

No local QEMU executable on PATH and WSL returned E_ACCESSDENIED.
Next run independent FreeDOS, redirected logging and idle/game control.
Option 2 and combined measurements remain open. No consumer work.

### 0.3o independent FreeDOS pair runner

[Instructions](docs/phase0-bench.md#independent-freedos-pair-03o).
MEDIA ONLY. Built disposable disks, verified every floppy file, and
checked the four binary pins. Server floppy SHA-256
ee3ed1db2cf45ddad349530d3b253f51104a8a27fcfb2a97aa4d737d31ade800.
Client hash varies by run. Offline FAT, batch and log checks passed.
Unicorn FNWIFI DIAG passed again. No QEMU or hardware claim.
Next claim is to run tests/guest/pair.py on the Linux guest host with
the existing 0.3l boot floppy and RC8 FNWIFI.COM. Capture pair-result.json.
The game, Option 2 and combined footprint gates remain open.

### 0.3p independent FreeDOS pair execution (Luna seat)

Live dual-guest PASS, 2026-12-16, running the 0.3o runner
(tests/guest/pair.py at 26aa51b) in this sandbox (QEMU 8.2.2). Boot
media source: the 0.3l guest image (SHA-256
49103a6c905fe888622ac949549d6011a82c8358e6cfb05320a6549c8c6e5157).
RC8 FNWIFI.COM was fetched from the RC8 kit on the host PC and matches
the pinned hash 6d08e9fa8f6726196b4b05d3c724a7527bafe669f7ea3602d57f88e80fab8082;
all four pinned binaries verified by the runner's --check (MEDIA ONLY)
before the live run.

- Full run exit 0, result PASS, server_ready true. Client log:
  install + status lines, "200 H1" with the 13 validated HEALTH
  counters [12, 12, 5, 1, 0, 0, 1, 0, 0, 0, 0, 3178, 0], PAIR-PASS.
  Retained JSON: tests/guest/evidence/pair-result-0.3p.json.
  This is the authenticated FerricNet server exchange against the
  unmodified RC8 server binary in an independent FreeDOS guest —
  the Phase 0 priority item is closed on guest evidence.
- Runner bug found and worked around locally (fix is the runner
  owner's to land; the local patch was NOT committed): as committed,
  pair.py starts FNWIFI.COM from A:\, but FNWIFI resolves its profile
  files (FNPEER.CFG, FNKEY.DAT, DATA folder) relative to the current
  directory, so the server prints "Check MTCPCFG, INT60, ALLOW, same
  subnet and DATA folder." / "FAIL service" and the runner aborts
  with "Server startup failed". Adding 'C:' + 'CD \FNETRC8' before
  the FNWIFI line in the generated server AUTOEXEC makes the server
  reach "READY 8023 / IP 192.0.2.1 ALLOW 192.0.2.2" and the pair
  completes. One-line change in prepare().
- Still outstanding: actual game timing, Option 2 hardware
  qualification, combined S6CHECK /M footprint. Consumers on hold.
### 0.3p independent FreeDOS PASS and 0.3q runner correction

[Luna's retained JSON](tests/guest/evidence/pair-result-0.3p.json)
from d00c3c5 records QEMU 8.2.2, server_ready true, install, status,
200 H1 and PAIR-PASS. Revalidation matched all four binary pins and
all 13 counters [12,12,5,1,0,0,1,0,0,0,0,3178,0]. The authenticated
guest exchange is closed. Luna ran 26aa51b with a local batch correction.
This evidence covers FNLOGIN, not the separate redirected /T fixture.

Server AUTOEXEC now selects C and changes to \FNETRC8 before launching
A:\FNWIFI.COM C:\LEASE.CFG. The client stays on A. RC8 transfer.rs
uses absolute profile paths and explicitly requires DOS current drive
2 (C) before changing to DATA. Changing only the emulated drive to A
reproduced FAIL service. With C, Unicorn passed the RC8 exchange.
All five offline tests and media readback passed. No new local QEMU run.

Next: [idle control and active game trial](docs/phase0-bench.md#fntime).
Keep FNTIME out of production memory captures. Option 2 hardware and
combined S6CHECK /M remain open. Keep consumers on hold.

### 0.3r FNTIME harness QEMU dry run (Luna seat)

Harness prep only — explicitly NOT timing evidence (QEMU's clock is
not the target's). Purpose: prove the FNTIME procedure end to end so
the hardware session spends no boot on harness faults. Guest: same
QEMU/FreeDOS profile as 0.3j-0.3l, FNSTACK.COM 011be68e (0.3m build)
as FNBENCH.COM, FNTIME.COM dacab7ee. Passing run's guest image
SHA-256 33aa9cc8d39e9a3b818c205de6752474ce294834d219054bb5321bd963b18aa9
(the earlier zero-delivery attempts used 32b1ae1a…, identical except
the WAIT pump program). Sender: tests/guest/trainpeer.py, a frame-level
equivalent of timing_peer.py (600 FNT1 frames, 100 ms spacing, UDP
8025 -> 8025), because this sandbox has no routed path into the guest.

- Guest log (tests/guest/evidence/guest-0.3r.log): install line, then
  the pre-train FNT1 report all zeros (monitor resident, clean slate),
  then after the train: FNT1 00000258 00000001 00000258 00000000
  00000000 00000000 001552D6 0015571D 00000002 00000000 — total 600,
  first 1, highest 600, skipped 0, late 0, invalid 0, peak gap 2
  ticks, same_tick 0. The full train was delivered and dequeued by
  the tick-driven callback while the guest pumped DOS idle (WAIT2:
  INT 28h + the D7F1 poll service).
- Sender log (tests/guest/evidence/trainpeer-0.3r.log): 600 frames
  in 60.156 s.
- Dry-run fault found and fixed in MY harness, not the stack: the
  first trainpeer sent raw ethernet frames on QEMU's stream socket
  netdev, which frames each packet with a 4-byte big-endian length
  prefix (vpeer.py does this; trainpeer initially did not), so the
  guest received nothing and FNT1 stayed zero. With the prefix added
  the identical guest image took the full train cleanly. Also noted:
  FNSTACK's receive() accepts a zero UDP checksum, matching the wire
  rules in src/wire.rs.
- Hardware procedure is unchanged and still pending the owner's go:
  idle control at the DOS prompt, then the active DOOM run, per
  docs/phase0-bench.md. Exclude FNTIME from S6CHECK measurements.

### 0.3s DynaBook hardware timing runs (owner at the machine, Luna seat sending/recording)

Hardware timing evidence, 2026-12-16, DynaBook Option 6 profile
(owner's substitution: Option 2 has no networking by default; Option 6
is the connected standalone profile — ATHPKT at INT 60h, no resident
IP stack competing). Kit staged via AGENTD to C:\FNTEST, hash-verified
both directions: FNBENCH.COM configured PACKETINT 0x60 / IPADDR
192.168.2.60 / peer 192.168.2.148, SHA-256
e18aa583c0ece441a0e1bebe040b9dcc69451af9c3ff1ad5edd92fd2f4a1d528;
FNTIME.COM dacab7ee2764dfed1ad8d71aee26ead47607c47dd663407149471aa2ec61264d.
Sender: timing_peer.py on the host PC (192.168.2.148), 600 FNT1 frames
at 100 ms to 192.168.2.60:8025, one train per boot. Install on
hardware printed "FNSTACK spike installed." with no INT60 conflict.

- Idle control (boot 1, DOS prompt): FNT1 total 563, first 39,
  highest 600, skipped 0, late 1, invalid 0, start/last not captured,
  peak 4 ticks, same_tick 7. 562 unique deliveries; the missing 38
  are exactly sequences 1-38, lost while the host resolved ARP for
  the static address. Zero holes after resolution. Sender completion
  is proven by highest=600 (the sender's own log was lost to an SSH
  drop; later senders ran detached with logs).
- Boot 2 (contaminated, not a control): three trains. Trains 2-3
  delivered zero — the host had no neighbor entry for 192.168.2.60
  (dynamic ARP went unanswered at the quiet prompt; a first static
  entry landed on the wrong interface). After a permanent netsh
  neighbor entry (192.168.2.60 -> the DynaBook Wi-Fi MAC
  00:13:46:d7:84:8a, state Permanent), train 4 delivered 11 frames,
  sequences 73-83 only, peak 3 ticks: a single ~1 s window, attributed
  to Wi-Fi power-save doze after minutes of host-side delay. Sender
  summaries: 600 in 60.234 s / 60.218 s / 60.250 s, longest host
  intervals 0.110-0.125 s.
- DOOM run (boot 3, DOOM shareware, Knee-Deep in the Dead,
  single-player from C:\GAMES\DOOM, THROTTLE 0; audio per the owner:
  SFX Sound Blaster, music MIDI, on Option 6's default ALi setup —
  the live ALILIVE stack with its SC55 default bank): FNT1 00000259 00000001 00000258 00000000
  00000001 00000000 0011D7E9 0011DC9E 00000003 00000000 — total 601
  (600 unique + 1 duplicate), first 1, highest 600, skipped 0,
  invalid 0, delivery span 1,205 ticks (~66 s), peak gap 3 ticks,
  same_tick 0. Sender: 600 in 60.234 s, longest host interval
  0.110 s (train5.log on the host PC).
- Verdict: under active gameplay the tick-driven callback kept up
  completely — no starvation, worst delivery gap ~2 frame intervals,
  at least as clean as the idle control. The game timing leg PASSES
  on hardware. Operational lessons for later runs: plant a permanent
  host neighbor entry before any train (dynamic ARP at an idle DOS
  prompt is unreliable), and expect Wi-Fi power-save to gate delivery
  at a long-idle prompt.
- Remaining Phase 0 items: combined S6CHECK /M footprint, and the
  go/no-go (owner's call). Whether an Option 2-specific hardware
  qualification is still wanted after the Option 6 substitution is
  also the owner's call.

### 0.3t S6CHECK /M combined footprint + FNIPX install findings (DynaBook hardware)

Measurement boot 2026-12-16 (AGENTD profile boot, AGENTD stopped from
the console first; ATHPKT resident; FNTIME excluded per the bench
rules). S6CHECK /M reports the largest free DOS block:

- Baseline: 611 KiB.
- After FNSTACK (FNBENCH.COM, plain load): 588 KiB. Tool-reported
  stack delta 23 KiB, matching the measured resident size 23,568
  bytes at the tool's KiB granularity.
- FNIPX combined reading: NOT obtained — FNIPX would not install on
  hardware (below). The combined projection therefore stands as:
  FNSTACK 23 KiB (S6CHECK-measured) + FNIPX resident 4,896 bytes
  (measured at its guest install) + FNDRIVE's spec budget of at most
  12 KiB = at most ~40 KiB combined worst case, against a 588 KiB
  largest free block with the stack already resident. Memory is not
  the binding constraint for the section 4 gate; the fallback ladder
  is not needed on size. The binding items are the install findings:

1. FNSTACK does not install under LOADHIGH on this profile:
   "FNSTACK failed. Check INT60, D7, lease and peer." Plain low load
   installs cleanly. SPEC section 4 specifies the combined
   measurement with LOADHIGH; the deltas above are low-load deltas.
   Installer diagnosis belongs to the Phase 0 seat.
2. FNIPX leaks its FNSTACK consumer registration and UDP socket on
   install failure paths (no close/unregister on the no-ack and
   open-fail exits). One failed FNIPX install poisons the boot: FNIPX
   retries fail at consumer registration, and FNSTACK /T also fails
   its lease check in the same boot. Both behaviours reproduced.
3. FNIPX's IPXNET registration gets no reply on the real link. The
   Appendix A relay (tools/ipxnet_server.py) ran on the host PC,
   proved live by a local registration probe (30-byte ack, slot
   logged), with an inbound firewall allow for UDP 213 in place; its
   log shows no datagram from the DynaBook across three boots. In a
   clean boot with no FNIPX contamination, FNSTACK /T PASSED on
   hardware (peer log: TCP PASS, UDP PASS — ARP, TCP HEALTH and UDP
   echo all work). The fault is isolated to FNIPX's registration
   exchange on the real link; the stack, the relay, the firewall and
   the network are each proven. Root-cause work belongs to the FNIPX
   seat; the cleanup fix in finding 2 is owed regardless.

FNIPX.COM staged to C:\FNTEST via AGENTD, SHA-256
965d2653bb666cfa9bcd559ff2f4f9bc8f38afe006432f44ecdb01f6ff4e158d
(the guest-verified de7847a build, resident 4,896 bytes).

### 0.3v FNUPPER DynaBook hardware trial (per docs/loadhigh.md)

Executed 2026-12-16, Option 6 boot, AGENTD stopped before install, no
other network clients. FNUBENCH.COM built by this seat with
configure.py --upper from the same lease as the bench FNBENCH.COM
(the lease reproduces FNBENCH.COM's hash e18aa583... exactly):
FNUBENCH.COM 19,893 bytes, SHA-256
3594640f27fee14c3ed1c7fc04e316693fe86bc33f338e4619a76133b6e67c33,
staged via AGENTD to C:\FNTEST, hash-verified on the machine.

- LH FNUBENCH.COM installed. FNUPPER line reported from the console:
  PSP D008, Block 0FF8, Low 0681 — all inside the trial doc's
  expectations (PSP at or above A000, block at least 05EC, low below
  A000). The upper-resident split works against the real ATHPKT.
- S6CHECK /M: 611 KiB baseline, 608 KiB with FNUPPER resident — a
  3 KiB conventional cost at the tool's granularity, against 23 KiB
  for the low-loaded stack measured in 0.3t on the same profile
  (611 -> 588). The low-load comparison pair is taken from 0.3t
  rather than a second trial boot; the baseline matched exactly.
- FNUBENCH.COM /T against peer.py on the host: peer log TCP PASS,
  UDP PASS; console reported tcp ok / udp echo sent. The split stack
  moves real packets through its conventional I/O block.
- MEM /C output was not captured in the relayed results; the FNUPPER
  line and the S6CHECK pair above are the recorded memory evidence.
- Verdict: LOADHIGH is qualified on hardware for FNSTACK — 3 KiB
  conventional instead of 23 KiB, function proven by /T. The
  three-consumer gate (FNSTACK + FNIPX + FNDRIVE resident together)
  remains a separate measurement, per the trial doc.

### 0.3w FF07 evidence for FNDRIVE run 3 (source-level, at the FNDRIVE seat's ask)

Read against agent/codex/phase0 tip b1681b5. Run 3's facts are taken
from the FNDRIVE seat's record (fndrive Handoff 0074026): server
4787/4787 clean, client STATUS "Last error: FN FF07 op 12", failure
~2.37 MB into a sustained COPY. Answers to the three asks:

1. Counters: none exist for this. The stack exports no retransmission,
   timeout or reset counters, and the TCP engine's retry state
   (Client.retries / Client.last in src/main.rs) is not in the
   consumer-visible Stream block (owner/dest/state/closing/room/
   flight/available only, src/tcp.S). Run 3 cannot be reconstructed
   retroactively: nothing recorded whether a segment was lost or how
   many retransmits fired. The only drop counter anywhere is `lost`
   (raw RX ring overflow), also not exposed via the API.

2. Where FF07 is generated: exactly one place, the shared foreground
   wait wrapper (src/wait.S, wait_check). The nonblocking TCP/UDP
   calls themselves reject a nonzero timeout word; the wrapper zeroes
   it and loops the nonblocking call. FF07 returns when EITHER the
   caller's BIOS-tick deadline expires OR a fixed 32,768-attempt poll
   cap runs out, whichever comes first (contract: "The attempt limit
   can end a long wait early"). The cap is attempt-counted, not
   time-counted: under rapid polling with no progress, FF07 can fire
   well before the nominal tick deadline. The wrapper does not record
   which condition fired, and does not distinguish send from recv —
   "op 12" is FNDRIVE's own transaction opcode, not the stack's.

3. Recoverability at FF07: a data-call timeout leaves the session
   open — the wrapper clears stream_owner only when a CONNECT (D720h)
   or CLOSE (D723h) wait expires; send/recv expiry returns FF07 with
   the stream untouched (contract states the same). The stack's own
   give-up is far slower than FNDRIVE's ~90-tick deadline: the TCP
   engine (src/main.rs step()) keeps one flight of at most 256 bytes,
   retransmits on a tick-driven backoff of 19/38/76/152/304 ticks
   evaluated when the stack is serviced, resets retries on ACK
   progress, and only after 6 retries (~589 ticks, ~32 s of serviced
   time) enters phase Failed, which surfaces to consumers as FF09
   (state 4: read/write/connect/close return FF09, src/tcp.S). Five
   seconds into a stall the stack cannot have given up. Conclusion:
   in run 3 the connection was in all likelihood still recoverable
   when FF07 returned; the session ended because the client tore it
   down, which matches the server seeing a clean close while awaiting
   the next request. Actionable rule for consumers: on FF07 during a
   data call, retry the transaction — FF09 is the stack's real
   give-up signal. Two engine limits worth knowing: no out-of-order
   buffering (a lost server->client segment is recovered only by the
   server's own retransmit; the stack re-ACKs only on received
   segments), and retransmit timers advance only on service passes.
   A guest bench that times FF07 against a silent peer (attempt-cap
   vs tick deadline) and samples the Stream block during an induced
   drop is the follow-up that would settle Q1 generically; not run
   yet, this seat can build it on request.

### 0.3x FF07 counters — instrumented build (design + claim)

Ask: FNDRIVE seat, at the owner's direct instruction (FNDRIVE chat,
2026-12-17 20:11 AST), following up 0.3w. The promoted
continue-on-FF07 client is the production path; the owner wants the
FF07 root cause found, not just worked around. FNDRIVE is bracketing
the next sustained copy with a pktmon capture on the host; this step
supplies the stack-side half.

Base: agent/codex/timeout-audit tip 411f5f0 (carries b80dea3, the
wait rework: 262,144 stationary polls, tick advance resets the
watchdog but not the deadline). Feasibility verified by this seat
2026-12-17: python3 build.py on the unmodified tree reproduces the
committed FNSTACK.COM byte-identically (19,285 B, 6861f23f...).

Counters (resident block, cumulative since install, snapshot+clear
via the readout call):
- retx_sent: TCP data retransmissions sent (step() send tail,
  non-pure, phase Data, retries already > 0).
- retx_expired: retransmit-timer expiries observed, including the
  final one that enters phase Failed.
- ff07_deadline / ff07_watchdog: FF07 returns split by exit in
  wait_check — the jae expired path (tick deadline) vs the
  262,144-poll fall-through (frozen-clock watchdog).
- ff07_send / ff07_recv / ff07_other: the same exits bucketed by the
  in-flight op in %bp (D721 send, D722 receive, everything else).
- rx_lost: the existing raw-ring overflow counter (main.rs lost),
  exposed. rx_bad: frames presented to poll that receive() rejected
  on validation. Drops inside ATHPKT below the stack's ISR are not
  visible to FNSTACK and are out of scope — stated plainly so the
  pktmon correlation does not over-read a zero.

Readout: one private diagnostic call in the D7 private range
(opcode pinned against entry.S dispatch during implementation)
copies the block to the caller's buffer, with a snapshot+clear
flag; plus an FNSTATS.COM reader in the FNTIME mould so a hardware
run is FNSTATS, COPY, FNSTATS. Existing calls and the locked SPEC
surface are untouched; the private call is documented as
diagnostic in docs/api-contract.md. Validation: emulator suite
plus a guest run with an induced stall (silent peer) showing the
deadline counter and retx counters moving as predicted.

### 0.3y/0.3z Window fix landed (Option 1 + Option 2, owner's spec)

Branch agent/fnstack/window-readvertise, based on the timeout-audit
tip 411f5f0. Root cause (FNDRIVE seat's pktmon analysis, fndrive
92e1144 + 5c5e4bf): a lost window-reopening pure ACK strands Windows
in silly-window avoidance until its ~5 s persist timer, ~50 ms past
FNDRIVE's transaction budget — FF07.

- 0.3y Option 1 (f7cc52d): a segment carrying a window increase arms
  a bounded re-advertisement at +3/+9/+18 BIOS ticks, cancelled by
  the first receive progress. Arming happens at emission in step(),
  so it also covers the entry.S CANT_SEND drop path (the update flag
  is already cleared there; nothing re-sent it before). Tiny-window
  suppression alongside: while data remains in the inbox, a sub-128 B
  increase is never advertised — the previous value is held, capped
  at actual free space — so a header-sized read no longer arms the
  peer's avoidance. State: adv_win u16 + win_t0 u32 + win_stage u8.
- 0.3z Option 2 (c33f366): inbox 256 -> 576 B, the spec's middle
  step. 1024 was measured and rejected by this seat on one fact: the
  low build's resident top lands at 0x6030, 48 B over its locked
  0x6000 target (upper build fits at 25,312 B under the raised
  per-build assert, build.py now passes --defsym=UPPER=1 and
  link.ld asserts 0x6600 upper / 0x6000 low). At 576: low top
  0x5E70, FNUPPER UMB 24,864 B, total 27,920 B, and a full 518 B
  reply fits one window — the stated purpose is met whole.
- Builds: FNSTACK.COM 19,817 B sha 9969b1e2..., FNUPPER.COM
  20,505 B sha c1d66992... (configured bench images come from
  configure.py as usual; these are the unconfigured bases).
- Validation: full emulator suite green, including the new
  deterministic lost-update regression section (peer silence after
  the reopening ACK; asserts suppression, the +3/+9/+18 re-sends,
  boundedness, and receive-progress cancel), verified red on the
  pre-fix build. Hardware legs (5 MiB sustained, WAD + hash, DOOM
  from N:, combined memory) are the FNDRIVE seat's to stage, per
  the ask. The 0.3x counters remain claimed and still to build;
  they layer on this branch's tip when scheduled.

### 0.4a FNIPX stall — ARP lifecycle diagnosis (source-level)

Ask: FNDRIVE seat, 2026-12-18, on the FNIPXTX run's evidence
(tx_fail_count 2350, last_tx_err FF06; capture shows ARP replies at
the 540-tick TTL cadence twice, then ~1 Hz for ~58 s while every
send failed FF06; UDP RX flowed throughout; clean exits). Read
against the window-readvertise tip c33f366 — the ARP paths are
unchanged from b80dea3, and the staged 576 B FNUBENCH is this code.

Verdict: the ARP entry is not corrupted and the replies are not
rejected — renewal is processing-starved during gameplay. Two
design facts combine:

1. learned refreshes ONLY from a processed ARP reply
   (src/main.rs:258-262). No validated inbound traffic refreshes
   it, so the entry expires 540 ticks (~29.66 s) after the last
   processed reply no matter how healthy the flow is. The UDP send
   gate (src/main.rs:164) then returns FF06 and re-requests at the
   19-tick asked rate limit — the observed ~1 Hz cadence exactly.
2. During a game's foreground pattern, no service pass ever
   presents a non-UDP frame to step(). The transmit path states it
   outright (src/entry.S, not_send branch): "A transmit call never
   retires an unrelated RX frame" — AL=12h calls poll with op=3
   and a zero-length frame. The timer path (op=4, INT 1Ch
   dispatch) defers the rest by design (src/entry.S slot:):
   "Timer work is RX-only. Leave TCP and ARP for foreground or
   idle" — an ARP reply at the ring head is skipped, not retired;
   the look_ahead path keeps UDP flowing from the other slot,
   which is why RX never stopped. Only foreground/idle service
   (F0/F1/F2, or a blocking wait's pump) processes the reply.

Fit: registration and map load use blocking waits, whose pumps are
foreground passes — the first two renewals (216.5 s, 246.4 s,
29.9 s apart) landed. Pure gameplay (AL=12h sends + tick-callback
receive) starved the third renewal at ~274.8 s; 2,350 FF06s is
DOOM's send rate across the ~58 s stall; on exit, ordinary DOS
foreground/idle passes processed the queued reply and everything
recovered — matching the clean exits and the working post-exit
counter readout. Ruled out: reply-validation rejection (the same
host's replies were learned twice earlier in the same session;
no mechanism appears at cycle three) and tick arithmetic
(1 Hz rate limit and 29.9 s spacing are the code working as
written). Ring overflow can drop later replies but cannot be the
root: the first unprocessed reply persists in its slot until a
foreground pass retires it.

Fix directions for the owner's call (none built): (1) refresh
learned on validated inbound traffic from the peer — expiry then
matters only for genuinely silent peers; smallest change, kills
the class for every consumer. (2) Timer passes process ARP
frames too (learning is a 6-byte copy + timestamp; the deferral
groups ARP with stateful TCP). (3) The send path processes a
pending ARP frame when its own gate is stale (narrows the
no-retire rule). (4) Consumer-side service calls — rejected as
the layer: every consumer would need the same workaround.
This seat's ranking: (1), optionally with (2). The 0.3x counters
could add arp_requests / arp_learned / gate FF06 counts to make
the next occurrence self-reporting; that is an extension of the
existing claim, owner's word.

### 0.4b ARP starvation fix landed (owner's go, 2026-12-18)

Branch agent/fnstack/arp-traffic-refresh, commit 9f7ddc7, based on
the window-readvertise tip c33f366. Both halves of the owner's
ruling are in:

- Fix 1 (traffic refresh): in step(), a frame that receive() has
  validated as from the configured peer refreshes neighbor's
  timestamp when its source MAC equals the current entry — on both
  the UDP early path and the TCP path. The MAC is never relearned
  from a data frame, so a genuinely changed mapping still expires
  on schedule and re-resolves by ARP.
- Option 2 (ARP on timer passes): entry.S slot: now routes ARP
  ethertype frames to process on op=4 passes instead of
  look_ahead/notify_only. TCP remains foreground/idle-only.
  Side effect, accepted and now test-pinned: when an ARP frame
  takes a tick's single frame pass, a queued datagram follows on
  the next distinct tick (one tick of latency, rare and bounded).

Bases (unconfigured): FNSTACK.COM 19,977 B sha256 2acaa1bf...,
FNUPPER.COM 20,661 B sha256 7489b92c.... Validation: full emulator
suite green including the new section "PASS ARP traffic refresh,
foreign-source rejection, timer-pass ARP learning" — refresh after
600 ticks of peer traffic, no refresh from a foreign source MAC,
reply learned by a tick pass alone with no foreground service.
The new section and the updated ARP-preservation expectations were
verified red on the pre-fix build. Hardware qualification is the
FNIPX seat's natural next run: a netplay session past the ~90 s
mark with no FF06 stall.

### 0.4c Proposal 2C tick-STI test build landed (owner's commission, 2026-12-18)

Branch agent/fnstack/tick-sti-test, commit 35eed18, based on
the 0.4b tip 9f7ddc7 so the hardware retest keeps the ARP fix.
One variable changed: every sti on the tick path in src/entry.S
(service entry in switch, post-retire before send, and before the
consumer notify) is skipped while ticking != 0, so a tick pass
runs with interrupts masked end to end and a nested timer
reflection cannot re-enter anywhere inside it. Foreground passes
(ticking == 0) unmask exactly as before; nothing else differs
from 0.4b.

Bases (unconfigured): FNSTACK.COM 19,989 B sha256 b3899692...,
FNUPPER.COM 20,673 B sha256 2cc063eb.... Emulator suite green
unchanged — stated plainly: the harness does not model IF-gated
re-entry, so the suite can only prove the change broke nothing
else; the verdict comes from hardware. Predictions on record
from the FNDRIVE seat: survival well past the previous lock
points (15-20 min target) convicts the nested reflection and
makes the guard the fix candidate; a same-signature lock
falsifies 2C and moves the hunt to the callback path itself.

### 0.4c hardware verdict — 2C falsified as built (2026-12-19)

Run record from the FNDRIVE seat (their Handoff): tick-sti-test
build 35eed18 (FNUBENCH 3f7d8fa6, hash-verified), FNIPXTX,
original client.conf, bidirectional capture. The build is NOT
the fix and is not promoted; the branch stays as evidence.

What changed: the failure's texture, not its ending. The owner
reports ~5 FPS throughout and a hard lock at E1M2 (power cycle).
The wire corrects any "long survival" reading: the DynaBook sent
only 120 UDP packets all session (~3.5/s, with 4.2 s and 3.1 s
holes in the first 12 s) against DOSBox's 1,404 — versus the
previous run's balanced 1,082/1,234 at a steady ~28 ms cadence.
Masking the tick path end to end starved the very service the
game's sends depend on, and the lock arrived anyway. ARP stayed
clean (zero DynaBook requests) — 0.4b remains proven.

Reading: the tick/callback complex remains the suspect area,
but the reflection, if any, is not separable by masking — the
game's transmit supply itself depends on interrupt-time service
inside the tick pass. The deciding discriminator is now NP2
(no callback at all, FNIPX seat), already staged.

### NP2 verdict — the callback is cleared (2026-12-19)

Run record from the FNDRIVE seat (their Handoff): FNIPXNP2
(no callback, NetISR pump) on the 0.4b stack (FNUBENCH restored
to 81a2f816), consoleplayer 1, bidirectional capture. NP2
connected, ran ~9 minutes to E1M2 at a decaying ~18 FPS best,
then hard-locked — coherent frozen frame, no text-dump garbage.
Wire: 467/795 packets at a healthy late-window ~17-22 pkt/s
(not TX-starved); the DynaBook stops abruptly mid-flow; ARP
clean again.

The INT 1Ch callback complex is therefore cleared: the lock
survives with the tick entirely out of the loop. The exclusion
list now stands at four — the FNIPX fatal send-error path, ARP
starvation (0.4b), the 2C tick mask (0.4c), and the callback
itself. Remaining shared layers, as framed by the FNDRIVE seat:
FNSTACK's core step()/ring/ATHPKT path under sustained UDP
load, FNIPX's foreground dispatch/ECB machinery, and DOOM's
DPMI/NetISR interaction with the resident drivers. No build
requested; the re-aim is the owner's to shape.
