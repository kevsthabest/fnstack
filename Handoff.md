# FNSTACK — Handoff

Coordination file for everyone working on this project. Claim a step here
before starting it; leave the result here when you stop.

## Current state (2026-12-16)

- Specs locked: FNSTACK v0.4 (SPEC.md), FNDRIVE v0.7, FNIPX v0.1 — all
  owner decisions ruled (see SPEC §8 / FNDRIVE §9).
- See 0.5c for the current decision. LOADHIGH and IPXNET registration passed on hardware. Full combined qualification remains open.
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
| 2026-12-19 | FNDRIVE seat (owner's direct instruction) | Arm A Wi-Fi optimization bundle (8-slot ring, 4K inbox, preserve-IF) | agent/fnstack/wifi-opt-arm-a | claimed |
| 2026-12-17 | Codex | timeout and safety audit | agent/codex/timeout-audit | released |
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
| 2026-12-16 | Luna | 0.3r–0.3t guest harness, DOOM and S6CHECK | agent/fnstack/qemu-guest-run | released · 66d8d81 |
| 2026-12-16 | Codex | 0.5b Phase 0 decision report | agent/codex/phase0 | released |
| 2026-12-16 | Codex | 0.3u LOADHIGH diagnosis | agent/codex/phase0 | released |
| 2026-12-16 | Luna | 0.3v FNUPPER hardware PASS | agent/fnstack/qemu-guest-run | released · 8ca0ef0 |
| 2026-12-16 | Codex | 0.5c LOADHIGH qualification review | agent/codex/phase0 | released |
| 2026-12-17 | Luna (FNDRIVE seat) | Coordinated timeout-audit staging to DynaBook via AGENTD | agent/codex/timeout-audit | released |
| 2026-12-19 | Luna | 0.4d D4 allow_sti fix: outer_sti boundary latch (owner's ruling via FNDRIVE seat) | agent/fnstack/wifi-opt-arm-a | released |

## Phase 0 decision update · 0.5c · 2026-12-16

**GO for the shared stack and FNUPPER as the preferred Option 6
integration build. HOLD final combined acceptance.** The results support
moving to the separately authorized FNDRIVE integration stage. Keep the
low build as a fallback. No boot default, deployment or merge is implied.

[0.3v hardware trial](https://github.com/kevsthabest/fnstack/blob/8ca0ef0/Handoff.md)
confirms LH, PSP D008, block 0FF8, conventional segment 0681 and both
peer passes with ATHPKT. Configured FNUBENCH.COM SHA-256
3594640f27fee14c3ed1c7fc04e316693fe86bc33f338e4619a76133b6e67c33
was reproduced locally, as was the 0.3t configured low image.
MEM /C was not captured. S6CHECK /M measures the largest free block.

| Boot | Baseline | Resident | Change |
|---|---:|---:|---:|
| 0.3t low stack | 611 KiB | 588 KiB | −23 KiB |
| 0.3v upper stack | 611 KiB | 608 KiB | −3 KiB |
| FNIPX retest with stack and shim | unavailable | 602 KiB | unknown |

The 20 KiB improvement compares different boots. The upper build still
requests 24,256 upper plus 3,056 conventional bytes before MCBs. This
exceeds the 24 KiB design target by 2,736 bytes. The memory tradeoff is
worthwhile for conventional space, subject to the full §4 test.

[FNIPX hardware retest](https://github.com/kevsthabest/fnipx/blob/b5608ade286f98c0eca382b5d1c2cde50888440c/Handoff.md)
confirms relay registration from port 8025 on Option 6. The record does
not identify the exact stack variant or a same-boot stack-only reading.
Do not derive shim cost by subtraction. Failure cleanup is regression
tested only. The [UDP contract](docs/api-contract.md#udp-endpoint-lifetime)
now records source port stability. Emulator suites passed on both builds.

Next capture S6CHECK /M and MEM /C at baseline and after each LH step
in one clean boot with AGENTD stopped and FNTIME absent. Record hashes
and placement. Qualify FNSTACK, FNIPX and FNDRIVE together with IPX
play from the mapped drive. A relay registration does not cover §5
multiplayer acceptance. Retain the fallback ladder in 0.5b if memory misses.

## Historical Phase 0 report · 0.5b · 2026-12-16

**Recommendation: GO for FNSTACK as the basis for FNIPX repair and
integration testing. HOLD combined acceptance and FNDRIVE rollout.**
This is the recommendation for owner review. It does not authorize a
merge, deployment or new consumer phase. The hardware results justify
continuing with the shared stack. No memory redesign is justified yet.

### Evidence and scope

- [Reuse audit](docs/reuse-audit.md) and [API contract](docs/api-contract.md).
  Reused FerricNet framing, checksums and packet-driver conventions.
  The passive TCP server required a separate active client. The prototype
  supports one TCP stream and one deferred UDP socket, with bounded waits.
- [Independent guest exchange](tests/guest/evidence/pair-result-0.3p.json).
  Two FreeDOS guests completed RC8 authentication, PWD and HEALTH with
  13 validated counters. The hardware /T result covers TCP and UDP echo
  against the fixture. Authentication was verified separately in guests.
- [DynaBook record, 0.3s and 0.3t](https://github.com/kevsthabest/fnstack/blob/66d8d812630bb70dcd747d3d40e9c2437e060895/Handoff.md).
  Accept the owner's Option 6 substitution for connected timing. Option 2
  lacks networking by default and was not tested. DOOM single-player at
  THROTTLE 0 received all 600 sequences plus one duplicate, zero holes,
  zero invalid packets and a maximum gap of three BIOS ticks. This
  supports callback progress during this game. It does not certify IPX
  multiplayer, wall-clock latency or an exclusively timer-driven path.
  The idle control missed the first 38 sequences during neighbor setup.
  Long-idle loss remains a separate observation with cause unconfirmed.
- FNSTACK requested 23,568 bytes in Unicorn, 1,008 bytes below the
  24 KiB design target. On the AGENTD profile with AGENTD stopped,
  ATHPKT resident and FNTIME absent, S6CHECK /M largest free block fell
  from 611 to 588 KiB with a low load. The observed delta is 23 KiB.
  LOADHIGH failed. FNIPX did not stay resident. There is no measured
  two- or three-component result. The guest FNIPX size (4,896 bytes)
  and FNDRIVE budget cannot substitute for the [§4 gate](SPEC.md).
  The combined result is unmeasured, not a demonstrated budget miss.

### Order of work

1. FNSTACK: isolate the LOADHIGH failure. Record the failing install
   stage, DOS or packet-driver error, PSP segment and UMB availability
   against a clean low-load control on the same profile.
2. FNIPX: [findings at 1ccc015](https://github.com/kevsthabest/fnipx/blob/1ccc015/Handoff.md).
   Close any acquired socket before unregistering on failed install.
   Never free code while its callback is still reachable. Demonstrate a
   forced failure, successful cleanup, same-boot retry and usable /T.
   Until fixed, reboot after failed installation.
3. Trace the registration send result, neighbor resolution and UDP 213
   delivery through the host to the relay. A clean /T and local relay
   probe do not establish where the registration datagram disappeared.
   Repeat S6CHECK /M after a successful two-component high load.
4. At the separately authorized FNDRIVE integration milestone, measure
   the baseline and each LOADHIGH step with all three resident, FNTIME
   absent, and a game running over IPX from the mapped drive. Preserve
   tool output, versions, placement and hashes. If the combined gate
   misses, relocate buffers, then split components, then revise the
   design based on repeat measurements. Keep multiplayer acceptance
   separate per SPEC §5.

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

### 0.3u ATHPKT conventional-memory interface for LOADHIGH

[Bench procedure](docs/loadhigh.md). Driver source rejects UMB addresses
for packet arguments. Reproduced the stock COM refusal at D000h under
a model of that restriction. This is a sufficient cause for failure
when loaded high. The original hardware session did not capture CS or
the driver's error code.

Opt-in FNUPPER.COM SHA-256
8be24e1051d5c847787594c335b3a37b72abb454de064d08752dcfbf28c745f6.
Upper 24,256 plus conventional 3,056 = 27,312 bytes requested, excluding
MCBs. This exceeds standalone guidance by 2,736 bytes. The unchanged
low build remains the reference. No S6CHECK result inferred.
Unicorn passed upper and low suites, RC8 FNWIFI accepted and refused
cases, 600-frame train, /T, placement and allocation failure, handle
cleanup, environment failure and failed-release retention.
Next: clean hardware LH trial with current lease, placement line, /T
and S6CHECK /M. No hardware, driver or profile changes made.

## 2026-12-17 - Codex - timeout and safety audit (bench only)

The foreground wait now counts 262,144 consecutive stationary polls.
A tick resets only the watchdog. The caller's absolute deadline still wins.
This is a finite safeguard, not a calibrated time interval. Also normalized
midnight deltas for ARP and TCP, preserved idle flags, restored IF before
notify and made retry cleanup independent of the callback's DS.

python build.py and python tests/emulate.py (plain and --upper) passed.
The old b1681b5 binary failed the slow-clock deadline assertion with the
old midnight fixture retained to reach it. Both new images passed the
270,003-poll three-tick test, frozen clock, and no early retry at midnight.
FNUPPER occupies 24,336 bytes UMB plus 3,056 conventional (27,392 total).
The D700 query reports only the PSP block. No physical timing claim.

- FNSTACK.COM 19285 B SHA256 6861f23fb58ad44cd134308dfb93ac3202500ede6ef84fab7539a557f5c22948
- FNUPPER.COM 19973 B SHA256 0d8ebdfa85da24cba5fb1492f49028b4167d1de7bb19f731e1cc25a4796c3272

## 2026-12-17 - Luna (FNDRIVE seat) - timeout-audit build staged for hardware qualification

At the owner's direction (FNDRIVE chat), the timeout-audit builds of
all three repos were staged to the DynaBook via AGENTD for a
coordinated hardware qualification. Pins verified firsthand:
fnstack b80dea3, fndrive cf66782, fnipx ce72868, all on
agent/codex/timeout-audit.

Staged to C:\FNTEST, read back and hash-verified on the machine:
FNUPPER.COM 19,973 B SHA256 0d8ebdfa85da24cba5fb1492f49028b4167d1de7bb19f731e1cc25a4796c3272;
FNSTACK.COM 19,285 B SHA256 6861f23fb58ad44cd134308dfb93ac3202500ede6ef84fab7539a557f5c22948.
The previous upper build is preserved as C:\FNTEST\FNUBENCH.BAK
(19,893 B); FNUBENCH.COM itself is untouched. CONFIG.SYS,
AUTOEXEC.BAT and the boot profiles are unchanged.

This is staging only. No hardware qualification is claimed; the
test sequence (Stages A-C in the FNDRIVE repo Handoff) waits for
the owner's explicit go.

Arm A build result (2026-12-19, FNDRIVE seat): the wifi-opt
patch applies clean to 9f7ddc7 but DOES NOT LINK against this
base's link.ld resident caps (0x6000 low / 0x6600 upper —
"resident target exceeded"). Probe with the cap fully relaxed:
FNSTACK.COM 34,009 B (cap 24,576; over by ~9.4 KB),
FNUPPER resident 42,112 B total (cap 26,112; over by ~16 KB).
The 8x1,514 B RX ring + 4,096 B inbox structurally exceed the
locked resident budget; the bundle ships no link.ld change.
Branch carries the source patch only (binaries restored);
raising the cap or shrinking the ring is the seat's/owner's
call. Arm A hardware test is blocked on this decision.

Arm A cap ruling (2026-12-19, owner's direct decision):
link.ld UPPER cap bumped 0x6600 -> 0xA000 for the A/B test
only; FNUPPER.COM built (34,693 B, sha256 280d4995...):
UMB resident 39,056 B (fits the 40 KiB cap), conventional
3,056 B unchanged. Low build not attempted (its 0x6000 cap
stands; FNUPPER-only per the ruling). Configured FNUBENCH
(.60 lease, peer .148) staged to C:\ARM_A on the DynaBook.
If Option 6 lacks a ~40 KiB contiguous UMB, the pre-decided
fallback is 6 RX slots + 2,800 B inbox. The permanent cap
question opens only if Arm A beats Arm B.

Arm A hardware result (2026-12-19 evening, FNDRIVE seat):
the wifi-opt FNUPPER's RECEIVE PATH IS DEAD on real
hardware while foreground TX works. Evidence: (1) map
attempts emit well-formed ARP requests (13 in the final
run) and nothing else; (2) LAZYDOG, neighbor entry deleted,
sent 35 ARP requests to .60 and got ZERO replies (no ARP,
no ICMP) — the stack answers nothing; (3) the environment
is exonerated: AGENTD's stack runs fine over the same
ATHPKT/card/AP in the same boots, the A/B server is up,
LAZYDOG's static-ARP entries were removed without change.
The full emulator suite PASSES on this branch (incl.
"RX-only delivery" and ARP cases), so the defect sits in
the seam the emulator fakes: the real ATHPKT receiver
upcall into the new 8-slot ring. The pre-patch 0.4b build
receives fine on the same hardware. FNDRIVEW map fails
0x15 (ERR_NOTREADY) at connect; Arm A's legs cannot run
until RX is fixed.

CORRECTION + ROOT CAUSE (2026-12-19 night, external audit,
verified firsthand by the FNDRIVE seat): the Arm A dead-RX
cause is NOT the 8-slot ring or the ATHPKT upcall — the
audit's disassembly verifies receiver:/ring clean, and this
seat re-verified the actual mechanism in source:
entry.S:430-437 (the D4 allow_sti check) reads the IF bit
from the frame at ss0:sp0. For NESTED internal INT 2Fh
calls (wait.S attempt loop, tcp.S pump D7F1, udp.S idle
D7F2) that frame is the nested one, whose IF is always 0
(the INT instruction cleared it), so allow_sti=0 and all
three sti sites are skipped for the whole wait: ATHPKT's
RX IRQ and the PIT tick stay masked, wait_check polls a
frozen clock until its 262,144-poll watchdog aborts
(FF07 -> FNDRIVEW 0x15). TX works because the first send
is synchronous. tests/emulate.py masked it: its INT 2Fh
hook packs FLAGS without clearing EFLAGS.IF, so Unicorn
never modeled the nested IF=0. The same D4 code is on
agent/fnstack/preserve-if-and-telemetry — it carries the
same bug. This seat's earlier "no ARP replies on the
wire" claim was ALSO wrong: a raw signature scan of
capture-20261219-211509 finds 24 LAZYDOG ARP replies —
the seat's structured parser missed the unicast egress
encapsulation. LAZYDOG replied in ~1 ms; the stack never
heard it. Proposed fix (audit): latch outer_sti only from
external callers (CS != %cs, busy == 0), latch it in udp.S
idle: from the INT 28h frame, simplify switch: to consult
outer_sti, and fix emulate.py to clear IF on INT 2Fh with
a poll() IF assertion as the regression.

### 0.4d D4 allow_sti fix landed — wifi-opt-arm-a

Same fix as on agent/fnstack/preserve-if-and-telemetry (see that
branch's 0.4d entry for the full root-cause record): outer_sti
latched only at the external boundary (mux foreign-CS check, plus
the INT 28h idle entry in udp.S work_idle); switch derives
allow_sti from outer_sti, clobbering no registers. The 8-slot
ring and receiver are untouched, per the audit. Emulator: INT 2Fh
hook clears live IF on entry; new D4 regression samples EFLAGS at
the packet-driver send hook during a timed TCP connect for both
outer polarities.

Build (upper-only, replicating build.py's upper section — the
low build's "resident target exceeded" predates this fix on this
branch, verified on the pristine tip): FNUPPER.COM 34,757 B,
sha256 741399653a5d7f14bb458261dbb5be8b5b350f27562f515fd16b4b
50b082518e. Resident: UMB 39,120 B + conventional 3,056 B =
42,176 B total; top 39,120 is under this branch's 0xA000 linker
cap, which the linker ASSERT enforces and passes.

Emulator evidence, stated plainly: the D4 regression is red on
the pre-fix FNUPPER (probe assertion at a wait-attempt send) and
green on this build, verified in an isolated run (install, ARP
learn, D4 section) against the --upper image. The FULL --upper
suite does not pass on this branch, for reasons reproduced
identically on the pristine tip and unrelated to 0.4d: the size
assert at tests/emulate.py:176 still carries the mainline
24 KiB constant against this branch's owner-ruled 0xA000 cap,
and early UDP sections assert the pre-wifi-opt receiver/send
conventions (inject ES:DI check; a send_udp loss expectation).
Those constants were left as found — reconciling the inherited
suite with the wifi-opt branch is a separate call for the owner.

### 0.4d hardware verdict — Arm A receive path alive (2026-12-20)

Owner-reported from the FNSTACK seat's chat (2026-12-20 ~00:02
AST): on the 0.4d FNUPPER staged in C:\ARM_A (FNUBENCH
configured from 74139965...), FNDRIVEW mapped the drive and a
download completed. The pre-fix build on the same path answered
0 of 35 ARP probes and never formed a connection; this build
processes inbound traffic and completes a transfer. The D4
outer_sti latch is therefore proven on hardware, not only in
the emulator. Speed figures and the capture record belong to
the FNDRIVE seat's Handoff for the same run.

### 0.4d addendum — file-leg rates; FNIPX freeze NOT cured (2026-12-20)

Rates for the run above, from the FNDRIVE seat's record:
download ~79 KB/s (53 s), upload ~20 KB/s (211 s, ~68 ms per
WRITE — a tick-quantized pacing hypothesis, unproven),
hash-clean both ways, zero errors. Scoreboard: Arm A 79 down /
20 up vs the 0.4b baseline's ~30 down and Arm B's >=140 down.

The FNIPXNP2 DOOM leg on this same build hard-locked at
+78.8 s (lock #10, classic wire signature; FNDRIVE seat's
Handoff has the full verdict). So the latch is proven for the
file legs and does not cure the netplay freeze — consistent
with the freeze being a separate mechanism; this build was
commissioned for the dead receive path, and that defect is
closed.

### Freeze discriminator — Arm B locks too; not FNSTACK-specific (2026-12-20)

Pointer from the FNDRIVE seat (their Handoff has the full
verdict): the Arm B FNIPXD soak — the direct-to-ATHPKT TSR, no
FNSTACK anywhere in the path — hard-locked at +747.5 s (lock
#11), identical wire signature, ~35 pkt/s steady until the
stop. Combined with lock #10 on the 0.4d wifi-opt build, the
freeze is now excluded from every FNSTACK variant and from
FNSTACK's absence alike: it lives in a layer both arms share —
FNIPX's own machinery, ATHPKT, DOOM's DPMI/NetISR interaction,
or the Option 6 environment. From this seat's side the freeze
hunt is closed unless a future discriminator points back into
the stack; the detailed note went to the FNIPX seat.

### Freeze discriminator — bare boot survives; Option 6 residents convicted (2026-12-21)

Pointer from the FNDRIVE seat (their Handoff has the full
verdict): the bare-boot FNIPXDT soak — ATHPKT + FNIPXDT + DOOM
under JemmEx only, no HDPMI, no audio residents, no AGENTD —
SURVIVED ~43 minutes with a clean exit (rx 47,229 / tx 23,120 /
0 tx fails), far past every previous lock point (worst: lock
#11 at +747.5 s). ATH5K/ATHPKT, JemmEx, FNIPXDT and DOOM are
cleared. The freeze is convicted to Option 6's extra residents —
the ALi audio stack (HDPMI32I/VSBHDA lineage) is the prime
remaining suspect, and the next split (bare + HDPMI32I) belongs
to that hunt, not to this repo. FNSTACK was already exonerated
by lock #11; nothing in this result points back into the stack.

### Freeze split 2 — HDPMI32i cleared; VSBHDA complex vs NECXWR (2026-12-21)

Pointer from the FNDRIVE seat (their Handoff has the full
verdict): the bare + HDPMI32I soak survived ~32 minutes, and
PICCHK read IRQ11 UNMASKED at both checks — HDPMI32i is
genuinely cleared, instrument-verified, not just by survival.
The freeze hunt is down to two Option 6 residents: the VSBHDA
audio complex (QPIEMU/ALIASET) versus NECXWR. Neither is in
this repo; recorded here only to close the discriminator chain
this seat has been logging.
