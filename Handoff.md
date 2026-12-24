# FNSTACK — Handoff

Coordination file for everyone working on this project. Claim a step here
before starting it; leave the result here when you stop.

## Current state (2026-12-23)

- Programme PRs merged to `main`: `fnstack` `5c0731c` (PRs #1–#51), `fnipx`
  `c264f25` (PRs #1–#4), `fndrive` `0e40c5c` (PR #1), `dynabook-agentd`
  re-pinned to shipped `FNUPPER` `dc683661` / `FNSTACK` `bf638e66`.
- Shipped FNSTACK v2.0 stack is hardware-verified in profile 4 (provisional
  boot default `MENUDEFAULT 4,3`, PR #37, `CONFIG.BK9` backup): circular RX/TX
  rings, 8-slot RX ring, symmetric `(4380, 4096)` slot 0/1 tiers + round-robin
  `drive_tx` (PR #44), 4-segment TX burst (PR #38), resident DHCP renewal
  (F3: arm/countdown/forced `RENEW`/re-arm; natural T1 timer unobserved),
  hardened `FNDHCP.COM`, live `FNFTP`, and foreground `ATH5K` verb `0x30`
  demand-poll hook (PR #47).
- Shipped hardware numbers (PRs #48–#51): ping `avg 6 ms / max 17 ms / 0%`
  loss (down from `41 ms / 97 ms / 5%`); solo PUT `137–190 KB/s`, GET
  `80–126 KB/s`; combined (`FNDRIVE` slot 0 + `FNAGENTD` slot 1) PUT
  `158.6–170.9 KB/s`, GET `104.6–110.9 KB/s`, `rx_drops +0`, `tcp_retrans +0`;
  `N:\DOOM\DOOM.EXE` verified running cleanly off `FNDRIVE` in combined state.
- Standing ceiling `0xF000` locked in `SPEC.md` §5 (PR #41); UMB reclaim
  parked until a change needs headroom. Still open as records work:
  freeze-evidence consolidation from `wifi-opt-arm-a`.
- Historical baseline (2026-12-16): Specs locked at FNSTACK v0.4, FNDRIVE v0.7,
  FNIPX v0.1 — all owner decisions ruled (see SPEC §8 / FNDRIVE §9). See 0.5c
  for the historical decision; LOADHIGH and IPXNET registration passed on
  hardware. Full combined qualification remains open.
- Sibling repos: `kevsthabest/fndrive`, `kevsthabest/fnipx`. FerricNet
  itself lives in `kevsthabest/dynabook-agentd`; the drivers lineage is
  `kevsthabest/ferric-drivers`.

## Do not redo / do not re-derive

- IPXNET is a client-server relay protocol (DOSBox STARTSERVER, UDP 213),
  not LAN broadcast. Settled in FNSTACK-SPEC §5; do not re-open.
- TCP does not get embedded in FNDRIVE. The stack is the shared layer;
  settled in FNDRIVE v0.4+.
- FNSTACK v2.0 adds a passive TCP server (`D724`/`D725`) to support porting
  AGENTD onto FNSTACK while retaining 100% v1 ABI compatibility
  (`D700 DX=0100h`, `FNIPX` `CX=1`, `FNDRIVE` `CX=2`). In v1, FNSTACK and
  AGENTD/transient FerricNet clients were not concurrent.
- The RC7 crash lesson is contractual: callback return paths are specified
  and tested, never implementation details.

## Claim log
| 2026-12-23 | agent/fnstack/lock-ceiling-f000 | Lock the 0xF000 resident ceiling as the standing budget in SPEC S5 (owner's decision 2026-12-23) | Luna (FNSTACK seat) |


| agent/fnstack/fnftp-put-arg-swap | FNFTP PUT remote/local transposition found by the first live leg: fix the branch to mirror GET and the usage string; add an emulator PUT test (red first). | RELEASED 2026-12-23 (PR merged; see the FNFTP entry below). |

| agent/fnstack/fndhcp-setconfig-hardening | FNDHCP set_config hardening: raw D706 code in the failure print, readback decides applied-vs-failed, arm anyway when the config landed (owner approved 2026-12-22). | RELEASED 2026-12-22 (PR merged; see the hardening entry below). |

| Date | Who | Step claimed | Branch | State |
|---|---|---|---|---|
| 2026-12-24 | Builder (client-apps programme, the owner's direct instruction) | Feature 1 dns-resolve-clients: shared `fnstack::dns::resolve()`, FNDNS refactor (no behaviour change), FNFTP hostname support; spec at `docs/dns-resolve-spec.md` | agent/fnstack/dns-resolve-clients | complete · emulator-verified (see entry below); DynaBook hardware run pending the owner's console step |
| 2026-12-22 | FNSTACK seat (owner's go) | Throughput step 2: RX ring 2 -> 8 slots (evidence: rx_drops Δ576 in the 8192-window run) | agent/fnstack/rx-ring-8 | released · offline-verified (see entry below); hardware run pending |
| 2026-12-22 | FNSTACK seat (owner's go) | Throughput step: primary TCP window 2920 -> 8192 RX / 5840 TX; new FNSTATS.COM diagnostics tool | agent/fnstack/window-8192-fnstats | released · offline-verified (see entry below); hardware run pending |
| 2026-12-22 | FNSTACK seat (owner's decision) | SPEC amendment: temporary resident ceiling 0xA000 -> 0xF000 | agent/fnstack/temp-ceiling-f000 | released · see amendment entry below |
| 2026-12-22 | FNSTACK seat (owner's go) | TCP retransmit fixes F1+F2 with regression tests; FNAGENTD segment-aligned buffer + accumulated PUT writes | agent/fnstack/tcp-rtx-fixes | released · offline-verified (see entry below); hardware re-run pending |
| 2026-12-22 | Neon | FNSTACK v2.0 default FreeDOS stack | feat/fnstack-v2-default-stack | released · offline-tested; DynaBook hardware qualification pending |
| 2026-12-19 | FNDRIVE seat (owner's direct instruction) | preserve-IF (D4) + telemetry bundle patch | agent/fnstack/preserve-if-and-telemetry | released · emulator suite PASS; FNUPPERT telemetry-loss in the bundle patch found and fixed (see PR) |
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
| 2026-12-19 | Luna | 0.4d D4 allow_sti fix: outer_sti boundary latch (owner's ruling via FNDRIVE seat) | agent/fnstack/preserve-if-and-telemetry | released |
| 2026-12-22 | FNSTACK seat | agent/fnstack/dhcp-renewal | DHCP renewal (F3): resident renewal engine in the timer pass, lease fields in config, all lease UX in FNDHCP (single tool ruling, owner 2026-12-22). Option A as proposed. | RELEASED 2026-12-22 (PR merged; see the F3 entry below). |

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

### 0.4d D4 allow_sti fix landed — preserve-if-and-telemetry

Root cause (external audit, FNDRIVE-seat verified): D4's switch
read the IF bit from the frame at ss0:sp0. During a foreground
wait, that frame belongs to a nested internal INT 2Fh call (wait
attempts, tcp pump, idle service), whose IF the delivering INT
had already cleared — so allow_sti was 0 for the whole wait, the
packet driver's receive interrupt stayed masked, and wait_check
polled a frozen clock into its watchdog (the Arm A dead receive
path; TX survived because the first send is synchronous).

Fix, per the audited spec: a new byte outer_sti (init 1) is
latched ONLY at the external boundary — in mux, when no pass is
in progress and the interrupted CS is not the stack's own, from
that frame's IF bit; and in udp.S work_idle from the INT 28h
caller's frame (the D7F2 it issues is internal, so mux would
keep the old latch). switch now derives allow_sti from
outer_sti (ticking passes keep STI), clobbering no registers.
DOOM's IF=0 DPMI NetISR entries still latch 0 and stay masked —
D4's intent is preserved.

Emulator: the INT 2Fh hook now clears live IF on entry like a
real CPU (the pushed frame keeps the caller's IF), and a new
regression samples EFLAGS at the packet-driver send hook —
inside the pass, after its STI decision — during a timed TCP
connect, for both outer polarities. Verified red on the pre-fix
code (a wait-attempt retransmission went out masked despite an
IF=1 caller) and green on the fix; the rest of the suite is
unchanged-green on both.

Builds (unconfigured): FNSTACK.COM 20,093 B sha256 14c8bc50...,
FNUPPER.COM 20,777 B sha256 160a96d7....

## 2026-12-22 - FNSTACK v2.0 default FreeDOS network stack (offline-tested; hardware unverified)

Base commit: `73216a341dc53bb96f27694aee226f16ec69665e` (`main` after merging
programme PRs: `fnstack` #1–#2 -> `73216a3`, `fnipx` #1–#4 -> `c264f25`,
`fndrive` #1 -> `0e40c5c`).

Branch: `feat/fnstack-v2-default-stack`.

### Scope implemented

- Specs & contracts updated to v2.0: `SPEC.md`, `docs/api-contract.md`
  (`D700` keeps `DX=0100h` v1 compatibility; `D701` returns `BX=03FFh`).
- Single-segment resident core (`.init` discarded on TSR exit, `link.ld`
  enforces `ASSERT(top <= 0xA000)`): 8-entry ARP cache with subnet/gateway
  routing, 540-tick lazy expiry, traffic-based refresh (`0.4b`), and live
  config (`D705`/`D706` with gratuitous ARP); ICMP Echo Reply responder and
  ping client (`D730`/`D731`, 2-entry queue, payload <= 64 B); 4-socket UDP
  with broadcast/multicast, DHCP `0.0.0.0` source, ephemeral ports, and
  per-socket cap 2; 4-stream pipelined TCP (`D720`–`D723` client + `D724`/`D725`
  passive server LISTEN/ACCEPT, `D726` RST abort, `D727` info, MSS=1460, tiered
  circular RX/TX rings, 3-dup-ACK fast retransmit, due-RTO priority); `D707`
  stats counters; `/D` DHCP-ready startup flag.
- Preserved v1 invariants: `0.4d` `outer_sti` boundary latch (`mux` +
  `INT 28h`), 2-slot raw RX ring with `retire_hole`, 3x RC8 `CANT_SEND`
  pure-ACK retry, tiny-window suppression + `+3/+9/+18` tick re-advertisement,
  `0x1800B0` midnight-safe BIOS tick deltas, and `FNUPPER`'s 191-paragraph
  (`3,056 B`) conventional I/O trampoline.
- Companion zero-resident-cost transient `.COM` tools and C SDK: `FNDHCP.COM`,
  `FNPING.COM`, `FNDNS.COM`, `FNFTP.COM`, and `include/fnstack.h` (DJGPP +
  Open Watcom; `fnstack_call` parameter renamed from `ax` to `fn` to avoid
  Watcom inline-asm collision).

### Built artifacts (offline-built with `rustc +nightly-2026-11-20`)

| Binary | File size | Resident `top` (incl. PSP + stack) | SHA-256 |
| --- | ---: | --- | --- |
| `FNSTACK.COM` | 39,703 B | `0x9e60` (40,544 B, 2,534 paras, 416 B spare) | `c273cc70e70764a715c1e387d8d44101d0e45b4402d8d555976f0843b667752d` |
| `FNSTACKT.COM` | 39,783 B | `0x9eb0` (40,624 B, 2,539 paras, 336 B spare) | `6026cf1d2b57f94069a8da723af471aa54bfb0fddcdd851db8a0a9ee16190869` |
| `FNUPPER.COM` | 40,398 B | `0x9e90` (40,592 B UMB + 3,056 B conv = 43,648 B, 368 B spare) | `f7572c85fea38efa1b6788e4b23145bdfc00a6c3b7bf99081e56b546884921ff` |
| `FNUPPERT.COM` | 40,478 B | `0x9ee0` (40,672 B UMB + 3,056 B conv = 43,728 B, 288 B spare) | `c1bff2d4619f72a700691290a6a1d22bd5d17149d195156c4869cf412382b29b` |
| `FNPROBE.COM` | 1,113 B | transient (unchanged from v1) | `6d40b45c626258c871808b024ec670ab58ee55db8b709f8cecad50ec0341bdc1` |
| `FNTIME.COM` | 2,140 B | transient (unchanged from v1) | `dacab7ee2764dfed1ad8d71aee26ead47607c47dd663407149471aa2ec61264d` |
| `FNDHCP.COM` | 5,374 B | transient (0 B resident) | `9a2b010aa457defbb838f7758bac052287184b5f863fa4cdc284f00b8273cc2c` |
| `FNPING.COM` | 2,604 B | transient (0 B resident; supports `gw`) | `275b1baec6da133bc6a0544880a368d4f14e3da36ccd54cb1f5cbd270c79c2b8` |
| `FNDNS.COM` | 3,650 B | transient (0 B resident) | `d902be869158fc386ea9aed8d9ee2977ec25c45e398bc476ddf1579a3f08b36c` |
| `FNFTP.COM` | 6,002 B | transient (0 B resident) | `72e2ab81c9bb3a8c15ddda732e867066b89c92499d1785f74402be9cf901c551` |
| `bench/RUNFN2.BAT` | 1,963 B | CRLF Option 6 runner (`C:\FN2`) | `2188099ddf0e3d92adf829728693c524032b5b3c723fda4209d3327380a3bc64` |

### Offline verification (`offline-tested`)

- `cargo fmt --check`: **exit 0** (`src/dos_rt.rs` formatted).
- `cargo test --lib`: **8/8 passed**.
- `python3 tests/test_v2.py`: **8/8 passed** (real `.COM` binaries in Unicorn
  2.1.4: DHCP + GARP + `MTCP.CFG`, ICMP ping + `FNPING gw 1` + auto-reply, DNS
  routed query + pointer compression, 4-socket UDP + bcast/mcast, passive TCP
  server LISTEN/ACCEPT/INFO/ABORT, FTP GET + 4 concurrent TCP streams,
  `FNUPPER` pipelined 8,760 B + 3-dup-ACK fast retransmit, `configure.py`
  patching).
- `python3 tests/test_fnipx_interop.py --fnipx ../fnipx/FNIPX.COM` (real
  `FNIPX.COM` `21641dd3fc7e6f9145b066418ad23c0e6f6ca98f6cc89892baa361e217177a89`
  from `fnipx` `c264f25`): **2/2 passed** on both `FNSTACK.COM` (low) and
  `FNUPPER.COM` (UMB) covering registration, `7A00h`/`0009h`, Listen ECB +
  deferred ESR delivery, Send ECB `src_node` rewrite, concurrent v2 dynamic
  consumer (`UDP` + `ICMP`), and suppressed-ACK failure cleanup.
- `python3 -u tests/emulate.py` (low) and `python3 -u tests/emulate.py --upper`:
  **both exited 0** (all 4 TSR `.COM` binaries bit-identical after the
  `FNPING`-only edit; all 13 PASS lines including window suppression /
  `+3/+9/+18` re-advertisement / receive-progress cancel, ARP traffic refresh /
  foreign-source rejection / timer-pass learning, and D4 `outer_sti` boundary
  latch for both IF=1 and IF=0 callers).
- Quick Unicorn modes (7/7 passed on unchanged `FNUPPER.COM`): `--upper --launch
  --freecom --redirect`, `--upper --timing`, `--upper --probe ok`,
  `--upper --fallback`, `--upper --small`, `--upper --no-low`,
  `--upper --release-error`.
- `python3 tests/fixture.py` (PASS) and `python3 tests/guest/test_pair.py`
  (5/5 OK).
- `gcc -x c -fsyntax-only -Wall -Wextra -Iinclude` with `_Static_assert` on
  `include/fnstack.h` (`sizeof(fnstack_req_t)==24`, `fnstack_config_t==36`,
  `fnstack_stats_t==32`): exit 0.
- Offline GitHub Actions workflow added at `.github/workflows/ci.yml` with
  bit-exact `.COM` reproducibility gate, pinned `fnipx` interop check, and
  deterministic `FNSTACK-V2-REVIEW.zip` artifact upload.

### Physical hardware qualification (`unverified`)

- **No DynaBook contact occurred.** Zero files were staged, no boot profiles or
  interlocks were touched, and no hardware workflows were dispatched.
- Next step (requires owner go-ahead via coordinator): stage the isolated
  `C:\FN2` Option 6 package via `dynabook-agentd` `client/fixed_package.py`
  (`hardware/orders/fnstack2.json`), run `RUNFN2.BAT`, and collect `FN2.LOG`,
  `MEM0.LOG`, `MEM1.LOG`, and `FN2LEASE.CFG`. Full combined `FNUPPER` +
  `FNIPX` + `FNDRIVE` + live Wi-Fi play and AGENTD-over-`D724`/`D725` remain
  subsequent steps.


### FN2 BAT fix — DNS stage uses an explicit resolver (2026-12-22)

The first C:\FN2 hardware run passed load/presence/DHCP/ping and
failed stage 5 (FNDNS example.com) because the DHCP-supplied
router (192.168.2.1) returns NXDOMAIN for example.com on this
LAN — verified independently from LAZYDOG (Windows nslookup to
the router fails the same way; the router resolves other names,
and 1.1.1.1/8.8.8.8 resolve example.com). bench/RUNFN2.BAT now
queries 1.1.1.1 explicitly, with the reason in a REM block. New
RUNFN2.BAT: 2,174 B, sha256 a775a74383ea4cc6ac1913b7ffa54ebe7
669ea06710b34ea95497a265dc77bf5. Note: the dynabook-agentd
fnstack2.json manifest still pins the old BAT hash (2188099d…) —
a re-pin follow-up belongs to that repo.

### FN2 hardware qualification — FN2_PASS (2026-12-22)

Second run with the fixed BAT, fresh Option 6 boot, evidence
collected via fixed_package collect (LAZYDOG
fnstack2-evidence-run2): FN2.LOG ends FN2_PASS with zero
FN2_FAIL lines. FNUPPER LH-loaded in DHCP mode (PSP=D009,
block=0FF7, low=0681; MEM1: 40,608 B UMB + 3,072 B
conventional, 610 KiB free), presence OK, FNDHCP live lease
192.168.2.213 (gw/dns 192.168.2.1), FNPING gw 4/4 replies at
1–2 ticks, FNDNS example.com via 1.1.1.1 -> 172.66.147.243
(matches LAZYDOG's own 1.1.1.1 result). FNSTACK v2.0's core
(UMB fit, DHCP, ICMP, DNS over the D7 API) is hardware-
qualified on the C:\FN2 criteria. Still open as separate legs:
FNFTP live transfer, combined FNUPPER+FNIPX+FNDRIVE, AGENTD
over D724/D725, and any default-profile switch off mTCP.

### FNAGENTD.COM over FNSTACK v2.0 (offline-tested; hardware unverified)

Base commit: `439b71b42b7f991a91e30dc211fe553a01416b2a` (`main` after merging
PR #4 `agent/fnstack/fn2-dns-fix`; green `main` CI run `51170330597`, artifact
`17592524776`). `dynabook-agentd` PR #132 re-pinned `hardware/orders/fnstack2.json`
and recorded `FN2_PASS`.

Branch: `feat/fnagentd`.

- **Zero TSR perturbation:** `src/lib.rs`, `src/dos_rt.S`, `src/dos_rt.rs`, and
  all resident TSR files are untouched (`#[path]` module imports keep
  `libfnstack.rlib` unchanged). All 10 existing `.COM` binaries stayed
  **100% bit-identical** to the hardware-verified `FN2_PASS` hashes
  (`git diff --exit-code` exit 0).
- **New artifact:** `FNAGENTD.COM` (transient foreground daemon speaking the
  `AGENTD 0.5-fnstack` wire protocol over `D724`/`D725` with zero mTCP
  dependency, streaming `#![no_std]` SHA-256, `/STICKY` boot check, MCB shrink
  via `INT 21h/4Ah`, midnight-safe lockout timing, `.TMP`/`.BAK` atomic `PUT`,
  `EXEC`/`STATUS`/`OUT`, `REBOOT [STICKY|ONCE|CLEAR]`, and `ESC` exit `99`):
  - File size: `35,145 B`
  - `resident_end`: `0x8a50` (`35,408 B`)
  - `top`: `0x9050` (`36,944 B`, `2,309` paras, >4 KiB spare under `0xA000`)
  - SHA-256: `71109e3c9d3ea5855fa96a976f2109c69a63833d9b24b098f7865cbfd510fe01`
- **New files:** `src/sha256.rs`, `src/agentd.rs`, `src/agentd_rt.S`,
  `src/agentd_rt.rs`, `src/bin/fnagentd.rs`, `tests/test_fnagentd.py`. Updated
  `build.py`, `.github/workflows/ci.yml`, `SPEC.md` §4, and `src/tests.rs`.
- **Offline verification (`offline-tested`):**
  - `cargo fmt --check`: exit 0.
  - `cargo test --lib`: **10/10 passed** (incl. FIPS 180-4 SHA-256 streaming
    vectors and `agentd` parsers/helpers).
  - `python3 build.py` + `git diff --exit-code` on all 10 existing `.COM`s:
    exit 0.
  - `python3 -u tests/test_fnagentd.py --agentd-client ../dynabook-agentd/client`:
    **4/4 passed** (`/STICKY` + `4Ah` shrink, allowlist RST + lockout + full
    session + 12 KB `PUT`/`HASH`/`GET` + overwrite + `EXEC`/`OUT` + mid-`PUT`
    cleanup, `REBOOT STICKY`/`CLEAR` port `0x64 <- 0xFE` + `ESC` clean exit `99`
    with `D704 == 0`, and real `dynabook-agentd` `client/agentd.py` +
    `fixed_package.py` `stage()`/`collect()` over real `FNUPPER.COM`).
  - `python3 -u tests/test_fnagentd.py --agentd-client ""` (CI mode): **3/3
    passed**.
  - `python3 tests/test_v2.py` (8/8), `python3 tests/test_fnipx_interop.py`
    (2/2), `python3 tests/fixture.py` (PASS), `python3 tests/guest/test_pair.py`
    (5/5).
- **Physical hardware qualification (`unverified`):** `FNAGENTD.COM` has not been
  staged or run on the DynaBook. No hardware contact or boot-file edits
  occurred.

### FNAGENTD hardware qualification — core verbs PASS (2026-12-22)

PR #5 merged to main at 87c55bd (main CI 51175165408 green);
FNAGENTD.COM from that run's artifact (17596927778) verified
71109e3c… and staged to C:\FNAG\ on the DynaBook with
byte-exact copies of the incumbent's AGENTD.CFG/USERS.TXT.
Run on Option 6 over FNUPPER (DHCP 192.168.2.213), driven from
LAZYDOG by the real dynabook-agentd client: HELLO reports
0.5-fnstack / C:\FNAG; PUT of 65,536 B patterned data stored,
on-machine HASH matches local SHA-256 (d194663ddf06f848…),
GET byte-identical; EXEC "ECHO FNAGENTD-EXEC-OK" ran as job 1
exit 0 with JOB0001.OUT holding the exact output; DEL ok.
AGENTD over FNSTACK v2.0 D724/D725 is hardware-proven for the
core ferry verbs with zero mTCP involvement. Not yet covered
on hardware: REBOOT/STICKY cycle, lockout under live fire,
multi-hundred-KB transfers.

### FNAGENTD stability/speed run — PASS, zero failures (2026-12-22)

Same C:\FNAG setup as the qualification run, driven from
LAZYDOG (log: fnagentd-src\fnag-test.log). Phase 1: 10 rapid
connect/auth/HELLO/close cycles, 10/10 in 11.8 s (fresh listen
per session holds up). Phase 2 size ladder, hash- and
byte-verified both directions: 256 KiB PUT 41.2 KB/s / GET
33.0 KB/s; 1 MiB PUT 45.7 KB/s / GET 31.2 KB/s. Phase 3
endurance: 5 x 512 KiB PUT+HASH+GET round trips, all exact,
PUT 41.2–46.6 KB/s, GET 28.0–33.3 KB/s, no degradation across
rounds. Phase 4: 3 EXECs (jobs 2–4) all DONE exit=0 with exact
OUT. Total ~6.4 MiB moved, TEST DONE fails=0. GET (stack TX)
is the slower direction at ~31 KB/s vs PUT ~44 KB/s.

### FNAGENTD large-file legs — PASS (2026-12-22)

Same C:\FNAG setup (log: fnagentd-src\fnag-big.log).
4 MiB: PUT 89.1 s at 46.0 KB/s, GET 138.8 s at 29.5 KB/s.
8 MiB: PUT 183.5 s at 44.6 KB/s, GET 270.1 s at 30.3 KB/s.
Both legs hash-verified on-machine and byte-exact on GET;
BIG TEST DONE fails=0. Rates are flat against the small-file
runs (PUT ~44–46, GET ~30 KB/s) — no degradation at scale and
no stall across a 4.5-minute continuous GET. Session total
across the day's FNAGENTD runs: ~18.7 MiB, zero errors.

### FNAGENTD lockout, sticky, reboot legs — PASS (2026-12-22)

Same C:\FNAG setup (logs: fnagentd-src\fnag-lockout.log,
fnag-reboot.log, C:\FNAG\AGENTD.LOG). Lockout under live
fire: three bad AUTHs drew 530, 530, 421 in 0.3 s; a good
login during the 60 s lockout was RST at accept with no
banner; after expiry the ferry login worked again. Sticky
counter state machine via EXEC: seeded flag "2", first
FNAGENTD /STICKY exited 1 and rewrote the flag to "1",
second exited 0 and deleted it. REBOOT STICKY: replied
"Rebooting", logged, warm-booted the machine, and wrote
C:\FNAG\STICKY = 10 (STICKYCOUNT from AGENTD.CFG) — verified
by GET after relaunch; flag then deleted. Auto-reload after
the boot is a boot-profile property, not a daemon one: the
Option 6 chain loads the legacy stack and has no FNAGENTD
step, so the daemon was relaunched by hand (RUNFN2.BAT +
FNAGENTD.COM). Wiring FNAGENTD into a profile is a separate
decision. FNAGENTD's hardware matrix is now complete: core
verbs, stability/speed, large files, lockout, sticky, reboot.

### FNAGENTD hardware qualification — COMPLETE (2026-12-22, summary)

Roll-up of the four FNAGENTD entries above, all run the same
day on the real Option 6 profile against the merged build
(main 87c55bd, FNAGENTD.COM 35,145 B, sha256 71109e3c…,
staged in the C:\FNAG scratch dir with the incumbent's
AGENTD.CFG/USERS.TXT; driven from LAZYDOG by the real
dynabook-agentd client; zero mTCP in the path):

- Core verbs: HELLO 0.5-fnstack at the FNSTACK DHCP address
  (192.168.2.213); PUT/HASH/GET byte-exact; EXEC job plumbing
  (record persisted before reply) verified end to end.
- Stability/speed: 10/10 rapid session cycles in 11.8 s;
  size ladder 256 KiB and 1 MiB plus 5 x 512 KiB endurance
  round trips, all hash/byte-exact, fails=0; PUT ~41–47 KB/s,
  GET ~28–33 KB/s (stack TX is the slower direction).
- Large files: 4 MiB and 8 MiB round trips exact, fails=0,
  rates flat vs small files, no stall across a 4.5-minute
  continuous GET. Day total ~18.7 MiB, zero errors.
- Lockout: 530/530/421 on three bad AUTHs; good peers RST at
  accept during the 60 s lockout; clean recovery after expiry.
- Sticky: counter state machine verified via EXEC (2 -> 1 ->
  spent/deleted, exit codes 1 then 0).
- Reboot: REBOOT STICKY replied, logged, warm-booted, and
  wrote C:\FNAG\STICKY = 10 (STICKYCOUNT), verified by GET
  after relaunch; flag then deleted.

Verdict: FNAGENTD.COM is hardware-qualified as a drop-in
AGENTD replacement over FNSTACK v2.0 for the ferry workflow.
The only open item is not a daemon property: no boot profile
yet launches it (the Option 6 chain loads the legacy stack),
so adoption means wiring a profile step (FNUPPER /D ->
FNDHCP -> FNAGENTD /STICKY check -> FNAGENTD) — a separate
decision for the owner. Combined FNUPPER+FNIPX+FNDRIVE and
an FNFTP live transfer remain open v2 legs.

### External review triage — TCP defects + performance (2026-12-22)

An external review (Codex, 2026-12-22, two parts: correctness
review of main 9301b9f and a transfer-architecture
investigation) was triaged firsthand against source. Status
per claim:

CONFIRMED from source:
- F1 premature retransmission (P0): ACK handler sets
  retries=0 on progress (tcp.rs ACK branch); the scheduler
  treats retries==0 with data in flight as due immediately
  and computes is_rtx from retries>0, so the resend is both
  instant and invisible to tcp_retrans. Fix scope: re-arm on
  the Data progress path only (last_tx=now, retries=1);
  retries==0 first-send semantics for SYN/FIN are by design.
- F2 window updates counted as dup ACKs (P0): the dup-ACK
  branch never compares the advertised window; RFC 5681
  requires an unchanged window. Fix: skip the count when the
  window grew.
- F3 no DHCP renewal: lease_secs parsed (dhcp.rs) and never
  stored resident; no T1/T2/expiry anywhere. A named gate on
  default-stack adoption, not a test blocker; design item.
- F4 pipeline test gap: consistent with F1 surviving green
  CI. Regression tests ride with the fixes, red-on-old /
  green-on-new.
- Perf facts: 2-slot RX ring (entry.S, "2-slot RX ring");
  TCP tiers (2920/2920, 1460/512, 256/256, 256/256);
  FNAGENTD XFER_CAP 2048 splits every full read into
  1460+588 B segments; TX queue is a linear shift_left on
  every ACK (no rotation).

CREDITED with limits:
- The reviewer's emulator experiment (control build
  byte-identical; 5,840 B aligned FNAGENTD buffer +
  accumulated disk writes -> ~30% fewer packets, ~50–65%
  fewer DOS ops, byte-exact) is strong offline evidence.
  The FNAGENTD-side buffer change costs zero resident
  memory and is the best-value item after the P0 fixes.
- Tier consequence: a consumer on slot 2/3 lives under a
  256 B window — material for the combined
  FNUPPER+FNIPX+FNDRIVE run and FNFTP's dual streams.

DISCOUNTED:
- The 9.3x/5.8x FerricNet gap: unmatched benchmark
  conditions (conceded by the reviewer); needs the proposed
  matched THROTTLE runs before it sizes any work.
- The window-ceiling table alone does not explain the
  measured ~30 KB/s GET (implies ~95 ms effective RTT,
  unmeasured). Occupancy/ACK diagnostics come before any
  queue/window expansion; they overlap the 0.3x counters
  designed 2026-12-17 and not yet built.
- Bulk-transfer mode (dynamic buffers): a design proposal
  needing its own ruling, not a fix; UMB headroom is 352 B
  by the FN2 MEM picture, so the resident image cannot grow.

Docs items accepted: Handoff current-state header is stale
(pre-qualification); README still describes Phase 0. Freeze
consolidation from wifi-opt-arm-a accepted with a
correction: the branch text predates Run A (2026-12-22),
which exonerated NECXWR — consolidate with the Dec 22
resolution included.

Endorsed order: P0 fixes + regression tests -> FNAGENTD
buffer alignment + accumulated writes -> diagnostics +
matched THROTTLE measurement -> judge queue/window work on
evidence. Implementation awaits the owner's sequencing.

### TCP retransmit fixes F1/F2 + FNAGENTD transfer buffers (2026-12-22)

Implements the endorsed order from the external-review triage
above, steps 1–2. Branch agent/fnstack/tcp-rtx-fixes.

F1 (tcp.rs, ACK progress branch): retries is no longer zeroed
on progress; the handler re-arms the retransmission clock
(last_tx = now, retries = 1), so remaining flight waits a full
RTO and its eventual retransmit is counted. SYN/FIN first-send
semantics of retries == 0 are unchanged.

F2 (tcp.rs, dup-ACK branch): the advertised window is captured
before overwrite; only ACKs with an unchanged window count
toward fast retransmit, and a changed window resets the count
(RFC 5681 — a window update is new information, not a dup).

Regression tests (tests/test_v2.py, new test_9/test_10) were
written first and verified RED on the pre-fix binaries with
exactly the reported symptoms (instant retransmit on partial
ACK; fast retransmit on window updates), then GREEN after the
fix. Test-writing note: the harness clock_step only advances
time for guest INT 2Fh calls, so test_9 advances the BIOS tick
by writing 0x46C directly, as the interop suite does.

FNAGENTD (src/bin/fnagentd.rs): XFER_CAP 2048 -> 5840 (four
MSS segments exactly), so GET reads emit whole segments only
(no 1460+588 split) and the PUT loop now fills the buffer
across receives before each disk write (abort semantics
unchanged: a mid-fill abort discards the partial buffer with
the staging file). FNAGENTD.COM 35,145 -> 39,025 B (transient
program; the growth is the larger static buffer).

Offline verification (all local, pinned toolchain):
cargo fmt clean; cargo test --lib 10/10; test_v2.py 10/10
(incl. new test_9/test_10); test_fnagentd.py 3/3;
test_fnipx_interop.py PASS on both builds against the pinned
FNIPX.COM (sha256 21641dd3…); inherited emulate.py variants
(low, upper, launch/freecom, timing, probe, fallback, small,
no-low, release-error) all PASS; fixture.py and
guest/test_pair.py PASS. New hashes: FNUPPER.COM 57d05e85…,
FNAGENTD.COM 29af7f4c….

Open after this step: hardware re-run (FN2 profile load with
the fixed FNUPPER — check the MEM picture for the resident
delta — plus the FNAGENTD speed suite for the before/after),
then the diagnostics + matched-THROTTLE measurement step from
the triage order. README still describes the Phase 0
prototype; its refresh is a separate pending edit.

### Fixed FN2 + FNAGENTD staged on hardware (2026-12-22)

Staged through the running FNAGENTD (192.168.2.213) and
hash-verified on-machine, all MATCH:
- C:\FN2\FNUPPER.COM — 57d05e85… (F1/F2 fixed)
- C:\FN2\FNSTACK.COM — 14e8288e… (F1/F2 fixed)
- C:\FNAG\FNAGENTD.COM — 29af7f4c… (5840 B buffer build)
The other FN2 package files are unchanged from the qualified
set. The dynabook-agentd fnstack2.json manifest was re-pinned
to the new hashes the same day. README refreshed to the v2.0
state (PR merged).

Ready to test: reboot, run C:\FN2\RUNFN2.BAT, launch
C:\FNAG\FNAGENTD.COM. The run to collect: MEM picture vs the
40,608 B UMB / 610 KiB conventional baseline (resident delta
of the fixes), FN2_PASS stages, then the FNAGENTD speed suite
against the 2026-12-22 before numbers (PUT ~41–47 KB/s,
GET ~28–33 KB/s).

### Fixed FN2 + FNAGENTD hardware re-run — PASS (2026-12-22)

The owner rebooted, ran RUNFN2.BAT, and launched the new
FNAGENTD; the suite ran from LAZYDOG with the same harness as
the 17:43 baseline run (fnag_test.py, logs fnag-test2.log).

FN2 stages: FN2_PASS again (LH install, presence, DHCP
192.168.2.213, ping 4/4, DNS example.com via 1.1.1.1).

Memory: FNUPPER resident 43,824 B total (was 43,648; +176 B
for the fixes), 40,752 B upper (was 40,608), conventional
unchanged at 3,072 B, free conventional unchanged at
610 KiB. UMB design headroom is now 208 B of the 40,960 B
ceiling — future resident growth has effectively no room;
plan accordingly.

Speed, same suite, fails=0, all hash/byte-exact:
- Sessions 10/10: 11.7 s (was 11.8 s).
- PUT (DOS receives): unchanged, 39.3–46.7 KB/s across the
  ladder and endurance rounds (was 41.2–46.6).
- GET (DOS sends — the direction F1 taxed): endurance rounds
  30.9 / 38.1 / 38.8 / 45.4 / 45.9 KB/s, mean ~39.8 vs
  ~30.2 KB/s before (+~32%); 1 MiB GET 34.8 (was 31.2);
  256 KiB GET 34.8 (was 33.0). Round variance remains wide
  (RF conditions), but the floor and the best rounds both
  rose, consistent with removing the spurious retransmits
  and the 588 B stub segments.

Verdict: the F1/F2 fixes and the FNAGENTD buffer change are
hardware-verified. GET remains well short of the review's
100 KB/s milestone; the remaining gap is the architectural
set (window, RX ring, per-packet costs) and is what the
diagnostics + matched-THROTTLE step is for.

### SPEC amendment — temporary resident ceiling 0xF000 (2026-12-22)

Owner's decision: raise the resident ceiling temporarily
while the throughput work is in flight; optimize back down
later if the room turns out not to be needed, and revisit
immediately if the raise causes a problem (a profile install
wall is the named trigger).

- link.ld ASSERT: top <= 0xA000 -> 0xF000 (60 KiB).
- SPEC.md §5 records the amendment and its temporary status;
  the v2.0 summary bullet and docs/api-contract.md updated to
  match.
- Basis: the Option 6 MEM picture measured 2026-12-22 —
  largest free upper block ~64 KiB before FNUPPER loads;
  FNUPPER resident 40,752 B of it. The 60 KiB ceiling keeps
  ~4 KiB of slack inside that measured block.
- The raise changes no code: a rebuild produces bit-identical
  COMs (the ASSERT only rejects oversize images). Nothing to
  restage. The headroom it opens (~20 KiB) is earmarked for
  the window/RX-ring work, gated on the diagnostics step in
  the triage order.

### Throughput step 1 — primary window 8192 + FNSTATS.COM (2026-12-22)

First spend of the temporary 0xF000 ceiling, sequenced
deliberately: the window is the provable limiter (throughput
ceiling = window / RTT), while the RX ring's role is still
unmeasured — so this step also builds the instrument that
measures it, and the ring decision waits for that evidence.

- tcp.rs tiers: slot 0 is now (8192 RX, 5840 TX); slots 1–3
  unchanged. Pool 8,836 -> 17,028 B. FNUPPER top 0xBF80
  (49,024 B), inside the temporary ceiling with ~12 KB to
  spare — a later ring expansion (6 extra slots ≈ 9 KB)
  still fits if the evidence calls for it.
- FNSTATS.COM (new, 1,343 B, sha256 cda834a3…): transient
  tool printing the resident D707 counters (rx/tx frames,
  rx_drops at the ring, udp_drops, tcp_retrans, ARP
  hits/misses). Shared StatsBlock/get_stats added to
  dos_rt.rs; SPEC tool table and build.py updated. The
  ring-drop counter already existed in the resident; it was
  simply unreadable from DOS until now.
- Test fallout, both stale-ceiling artifacts, re-based with
  reasons recorded in-line: tests/emulate.py's hardcoded
  40960 size assert now tracks SPEC S5 (61440), and its
  window re-advertisement scenario now fills the 8192 B
  receive buffer (poll per segment — one frame drains per
  poll, as the harness models the 2-slot ring).
  tests/test_v2.py test_5's D727 assertion tracks the new
  slot-0 TX tier (5840); new test_11 runs FNSTATS.COM in the
  emulator.
- Offline verification: cargo test --lib 10/10; test_v2
  11/11; test_fnagentd 3/3; FNIPX interop PASS both builds;
  emulate.py all nine variants PASS; fixture + guest pair
  PASS. New hashes: FNUPPER.COM 36592ae4…, FNSTACK.COM
  16701499….

Hardware run to follow: FNSTATS before/after the FNAGENTD
speed suite — the rx_drops and tcp_retrans deltas across a
known transfer are the ring/window evidence for the next
step.

### Window-step binaries staged on hardware (2026-12-22)

Staged through FNAGENTD and hash-verified on-machine, all
MATCH: C:\FN2\FNUPPER.COM (36592ae4…), C:\FN2\FNSTACK.COM
(16701499…), FNSTATS.COM in both C:\FN2 and C:\FNAG
(cda834a3…). dynabook-agentd fnstack2.json re-pinned.

Run to collect after the owner's reboot + RUNFN2 + FNAGENTD
cycle: FN2_PASS, MEM picture (FNUPPER was 43,824 B total at
the 2920 window; expect ~+8.2 KB), FNSTATS before the speed
suite and after it (rx_drops / tcp_retrans deltas are the
ring evidence), then the suite itself against the fixed
build's numbers (GET endurance mean ~39.8 KB/s).

### Window step on hardware — GET way up, PUT exposes the ring (2026-12-22)

FN2_PASS with the 8192-window build. MEM: FNUPPER total
52,016 B (43,824 + exactly the 8,192 pool growth), upper
48,944, conventional unchanged 3,072.

FNAGENTD suite (log fnag-test3.log) vs the 2920-window build:
- GET transformed: 256 KiB 96.0 KB/s (was 34.8); 1 MiB 47.9
  (was 34.8); endurance 34.5 / 69.6 / 62.2 / 44.7 / 61.9,
  mean ~54.6 (was ~39.8). All hash/byte-exact, fails=0.
- PUT collapsed: 15.9–16.4 KB/s in every leg (was
  39.3–46.7), dead flat across sizes — a retransmit-paced
  equilibrium, not a throughput ceiling.

FNSTATS deltas across the suite (the instrument's first
evidence): rx_drops 11 -> 587 (Δ576, ~7.8% of offered
frames refused at the ring), our tcp_retrans Δ30,
udp_drops 0. BEFORE snapshot already showed rx_drops=11
from boot traffic alone. Mechanism: at an 8192 B window the
peer bursts 5–6 segments; FNAGENTD's foreground loop drains
the 2-slot ring between disk writes, bursts arriving
mid-write overflow it, and the peer's RTO paces PUT to
~16 KB/s. At the old 2920 window a burst was 2 segments and
the ring just kept up — which is why PUT was faster before.

Verdict: the window raise is a clear GET win and it exposed
the ring as the PUT bottleneck with counter evidence, as
the sequence was designed to do. Next step: RX ring 2 -> 8
slots (a full window burst fits), ~9 KB — resident top
lands ~58 KB, inside the temporary ceiling.

### Throughput step 2 — RX ring 2 -> 8 slots (2026-12-22)

Built on the FNSTATS evidence from the 8192-window run
(rx_drops Δ576, PUT retransmit-paced at ~16 KB/s).

- entry.S: sizes table 2 -> 8 entries, rx pool 3,028 ->
  12,112 B, slot offsets via a new rx_off table; producer
  completion and consumer head advance by 2 mod 16 instead
  of toggling. The timer-pass look-ahead advances the same
  way.
- Alt-slot retire rule, generalized with care: the freed
  look-ahead slot is handed to the producer only when the
  producer's next target is the skipped head frame itself
  (tail == head). Unconditional rewinding — harmless with
  two slots — would strand free slots behind the fill
  frontier and break fill order with eight. The two-slot
  behaviour is preserved exactly in the case it existed
  for. SPEC S5 reentrancy line amended to match (the S5
  ceiling note already named this step).
- FNUPPER top 58,064 B UMB (61,120 total): inside the
  temporary 0xF000 ceiling, 3,376 B of slack left.
- Test fallout: tests/emulate.py's ring-full scenario now
  fills eight slots (six extra corrupt copies, refused
  ninth) and drains them before continuing — intent
  unchanged, re-based with the reason in-line.
- Offline verification: cargo test --lib 10/10; test_v2
  11/11; test_fnagentd 3/3; FNIPX interop PASS both
  builds; emulate.py all nine variants PASS (timer-pass
  ARP learning and the look-ahead paths exercise the new
  retire rule); fixture + guest pair PASS.

Hardware run to follow: FNSTATS before/after plus the
FNAGENTD suite — PUT is the number that should move
(16.4 KB/s retransmit-paced with the 2-slot ring), and
rx_drops should land near zero.

### Ring step on hardware — PUT 16 -> 115 KB/s, zero drops (2026-12-22)

FN2_PASS with the 8-slot ring build. MEM: FNUPPER total
61,152 B, upper 58,080, conventional unchanged 3,072.

FNSTATS across the suite (log fnag-test4.log): rx_drops
19 -> 19 (Δ0 across ~13.7 MB transferred; the 19 are
boot-phase), our tcp_retrans Δ10, udp_drops 0. The ring
refusal mode is gone under transfer load.

FNAGENTD suite, all hash/byte-exact, fails=0:
- PUT: 256 KiB 109.5 KB/s; 1 MiB 117.3; endurance
  117.9 / 115.7 / 114.7 / 109.7 / 114.7 (mean ~114.5).
  Was 16.4 flat with the 2-slot ring at this window, and
  ~44 at the original 2920 window.
- GET: 256 KiB 92.6 KB/s; 1 MiB 85.4; endurance mean
  ~72.7 (was ~54.6 window-only, ~30 at the start of the
  day).

The throughput sequence is complete as evidence ordered
it: retransmit fixes, segment-aligned daemon buffers,
window 2920 -> 8192 (GET up, PUT exposed the ring),
FNSTATS instrumentation, ring 2 -> 8 (PUT up 7x, drops
to zero). Both directions clear the review's 100 KB/s
milestone on the large legs. The temporary 0xF000
ceiling turned out load-bearing: the image stands at
58,064 B UMB. Remaining candidates (circular TX queue,
ACK coalescing) are unproven at these numbers and are
parked unless a workload asks for more; the adoption
gates (combined FNUPPER+FNIPX+FNDRIVE run, DHCP
renewal) are unchanged.

### Combined run — three consumers on v2 in one boot (2026-12-22)

FN2 boot (FNUPPER v2 + FNDHCP, .213) plus, installed live
through FNAGENTD in the same boot:

- FNIPX.COM (fnipx main, 21641dd3…) registered with a real
  DOSBox Staging 0.82.0 IPXNET server on LAZYDOG
  (eXoDOS emulators path, server.conf startserver 213):
  "FNIPX: registered with the IPXNET server." Resident
  6,368 B. Game-level netplay remains the FNIPX seat's own
  qualification; this leg proves transport registration
  and coexistence.
- FNDRIVE.COM (fndrive main, e9aba885…) LOAD: server audit
  log shows ATTACH GAMES (writable) + FREEDOS (read-only)
  from 192.168.2.213, role=publisher (key matched by hash;
  .213 added to the server allow list, server restarted).
  Resident 10,192 B.
- FNAGENTD serving throughout. MEM /C with all three:
  FNUPPER 61,152, FNIPX 6,368, FNDRIVE 10,192, free
  conventional 556K.

Simultaneity: a 256 KiB FNAGENTD cycle with all three
resident ran PUT 110.3 KB/s / GET 88.7 KB/s, hash- and
byte-exact; FNSTATS across it: rx_drops Δ0, tcp_retrans
Δ0, udp_drops 0. No coexistence degradation.

OPEN LEG: FNDRIVE file operations could not be verified
from FNAGENTD EXEC jobs — DIR N:\ returns only the volume
header, TYPE fails "Bad function", STATUS reports "not
loaded", and no op after ATTACH reaches the server, while
MEM /C shows the TSR resident. The pattern points at the
EXEC job's process context (the FNDRIVE seat's runbook
runs its ops at the physical console). The console check
(DIR N:\, TYPE N:\HELLO.TXT) is the discriminator and is
with the owner; if it passes there, the leg closes as an
EXEC-context tooling note for the FNDRIVE seat, not a
stack defect.

### Combined run — FNDRIVE leg verdict (2026-12-22, console check done)

The owner ran the discriminator at the physical console.
Result: identical failure — STATUS "FNDRIVE is not
loaded.", TYPE N:\HELLO.TXT "Bad function", and a fresh
LOAD refused with "FNSTACK not found, wrong version, or
registration refused." So the EXEC-context hypothesis is
dead; the defect is in FNDRIVE's resident state.

Proven facts (fnstack side exonerated): (a) the first
LOAD's D702/CX=2 registration succeeded — "FNDRIVE
loaded." plus server-side ATTACH of both workspaces;
(b) MEM /C shows the TSR resident (10,192 B) yet its
INT 2Fh handler answers nothing — presence probe
(AX=1100h+PV_QUERY with its signature) and every
redirector op decline from console and EXEC alike, and
no op after ATTACH reaches the server; (c) a second LOAD
is refused at D702 because the first CX=2 registration is
still held — FNSTACK has no liveness reaping, and
UNLOAD cannot run because the resident cannot be found;
(d) FNIPX (CX=1) and FNAGENTD consumers work on the same
stack in the same boot.

Candidate mechanism (from fndrive src/fndrive.asm, for
the FNDRIVE seat to confirm): the resident handler
declines every call when its handler_busy byte is set —
a front-end call during LOAD's auto-MAP sequence leaving
busy stuck would produce exactly this signature. The
CX=2 registration stays wedged until a reboot clears the
consumer table.

FNIPX and FNAGENTD legs of the combined run stand as
recorded above. Pointer sent to the FNDRIVE seat.

### Combined run — CLOSED (2026-12-22, second boot)

Fresh FN2 boot, everything loaded at the physical console
in profile order (FNUPPER, FNDRIVE, FNIPX, FNAGENTD):

- FNDRIVE console LOAD: healthy. Server audit shows
  ATTACH FREEDOS + GAMES and DREAD ops served. STATUS
  (via EXEC) answers "Session: up", DIR N:\ lists the
  GAMES workspace, TYPE N:\HELLO.TXT prints its text —
  from EXEC jobs and the console alike. The wedge from
  the first boot therefore tracks the LOAD context:
  loaded under an FNAGENTD EXEC job it wedges; loaded at
  the console it works. Standing rule until the FNDRIVE
  seat fixes it: load FNDRIVE at the console, never via
  EXEC. (UNLOAD via EXEC returns "error 15" with FNIPX
  and FNAGENTD resident after it — noted for the seat.)
- FNIPX registered with the DOSBox IPXNET server again;
  all three consumers resident (FNUPPER 61,152, FNDRIVE
  10,176, FNIPX 6,368; 556K free).
- Coexistence cost found: FNAGENTD bulk speed in this
  boot is PUT ~25 / GET ~5 KB/s (two cycles, exact),
  vs 110/89 in the wedged boot where FNDRIVE's session
  was dead. Leading explanation: stream-tier allocation
  order — FNDRIVE's live session holds slot 0
  (8192/5840) and the daemon's accepted stream sits on
  slot 1 (1460/512); GET 5.1 KB/s matches a 512 B window
  at the observed RTT. Not yet discriminated from
  FNDRIVE polling cost; the discriminating run is one
  more boot with the FNAGENTD session established BEFORE
  FNDRIVE loads. Either way it is an adoption-profile
  load-order note, not a correctness defect: every
  transfer in both boots was hash/byte-exact.

COMBINED RUN VERDICT: PASS — all three v1 consumers
coexist and function on FNSTACK v2 in one boot, with a
documented load-order caveat (console-load FNDRIVE;
bulk-tier order matters). The v2 adoption gate is
cleared on the combined-run leg; DHCP renewal remains
the open gate before any default-profile switch.

### Load-order test — tier order CONFIRMED (2026-12-22)

Third boot, arranged so the FNAGENTD session was
established BEFORE FNDRIVE held any stream (FNDRIVE
loaded with the drive server stopped — resident,
session failed, no stream; FNAGENTD up, client session
connected; server started; FNDRIVE revived remotely).

Three configurations now measured, same 256 KiB cycle,
all transfers hash/byte-exact:

  FNDRIVE stream first, daemon on slot 1:  PUT ~25, GET ~5
  Daemon stream alone (FNDRIVE unattached): PUT 113, GET 78
  Daemon slot 0 + FNDRIVE live on slot 1:  PUT 97, GET 34

The slot-1 catastrophe (GET 5 KB/s, the 512 B window
tier) is an allocation-order effect, full stop: with
FNDRIVE live in both runs, moving the daemon's stream
to slot 0 multiplies GET by ~6.6. A smaller coexistence
cost remains (GET 78 solo -> 34 shared), attributed to
sharing the stack/ring with a second live stream —
ordinary contention, not a defect.

ADOPTION-PROFILE RULE: establish the bulk consumer's
stream (the FNAGENTD session) before FNDRIVE's session,
or accept slot-tier speeds for whichever connects last.

Side finding for the FNDRIVE seat: after a server-down
LOAD, RECONNECT prints "Reconnected." and STATUS claims
"Session: up" but restores NO mappings and the server
sees no ATTACH — MAP <alias> <letter>: per workspace is
required before any drive exists. The status wording
overstates the state.

### F3 DHCP renewal — SHIPPED offline (2026-12-22)

Owner's ruling: Option A (engine in the stack) with all lease UX in
the single FNDHCP tool. SPEC §3 amended in this change to match,
api-contract gained the LeaseBlock section.

Design as built: FNDHCP copies the ACK's option 51/54 into a new
D728 set-lease verb (20-byte LeaseBlock; D729 get, D72A renew-now).
The resident engine (src/renew.rs) renews unicast at T1, rebinds
broadcast at T2, retries ~60 s inside the lease and ~300 s after a
fail-open expiry, and stops only on an explicit NAK (address
cleared, state LOST). Replies are consumed in the UDP path only
while a REQUEST is outstanding and only on the parser's xid/MAC
match, so FNDHCP's own port-68 exchanges are never stolen. A
set_config disarms the engine (FNDHCP re-arms right after its own).
The engine unwraps the raw BIOS tick into a monotonic clock: the
tick wraps daily at 0x1800B0, inside a long lease's horizon, and a
raw wrapping comparison would never fire past midnight.

Two integration traps found by the emulator test and fixed in this
change: entry.S's mux range gate forwarded only verbs <= 0x27 and
0x30/0x31 (widened to 0x2A), and the new api.S blocks must stamp
api_box+20 with the BIOS tick themselves, as do_tcp_connect does —
without it the engine armed against a stale clock left by an
earlier verb.

Evidence: cargo test --lib 16/16 (6 new engine state-machine
tests, including the daily-wrap case); test_v2.py 12/12 with the
new test_12 driving a real FNDHCP exchange at a 120 s lease, then
T1 unicast (ciaddr + option 54 verified on the wire), ACK re-arm,
T2 broadcast rebind (BROADCAST flag), fail-open expiry (address
kept), STATUS/RENEW verbs, NAK stop (address cleared). FNIPX
interop, FNAGENTD suite, guest pair, fixture, and all 9
emulate.py variants green. FNUPPER.COM de0cf6be…, FNDHCP.COM
27f91bef…; resident total 63,248 B (UMB 60,192, top 0xEB20;
+2,128 B over the ring build; ceiling slack 1,248 B).

Hardware leg still owed: stage the new FNUPPER + FNDHCP, boot
FN2, confirm FNDHCP prints the router's real lease and STATUS
counts down; the full T1 observation needs a short lease (router
lease-time change, owner's hand) or a LAZYDOG DHCP server.

### F3 staging (2026-12-22)

FNUPPER.COM de0cf6be… and FNDHCP.COM 27f91bef… staged to
C:\FN2 via FNAGENTD, on-machine HASH MATCH both. dynabook-agentd
fnstack2.json re-pinned to the renewal builds (PR merged).
Main CI for the F3 merge was still running at record time.
Hardware leg: next FN2 boot's FNDHCP line will print the
router's real lease term; STATUS countdown readable via
FNAGENTD EXEC. Full T1 observation awaits a short lease
(router setting, owner's hand, or a LAZYDOG DHCP server).

### F3 hardware leg (2026-12-22, evening)

First FN2 boot on the renewal builds: FNUPPER installed, then
FNDHCP printed "SET_CONFIG failed." and RUNFN2.BAT stopped at
stage=DHCP (FN2_FAIL). NOT reproduced since: a full FNDHCP run
minutes later (via FNAGENTD EXEC) succeeded first try, and the
emulator path is green. Recorded as an open one-off; if a future
FN2 boot repeats it, capture the console run verbatim before
retrying. (How the stack came to hold .213 despite the printed
failure is corrected below.)

Renewal engine on hardware, same session: FNDHCP run printed
"DHCP OK ip=192.168.2.213 ... lease=235142s" — the router grants
235,142 s (~2.7 days). STATUS: BOUND, server 192.168.2.1,
next=117570s (exactly T1), remaining counting down. FNDHCP RENEW
then forced an immediate attempt: within 2 s the engine had sent
its REQUEST, taken the router's ACK, and re-armed on the reply's
terms (lease 235,073 s — the grant shortened by the elapsed 69 s,
i.e. a real server exchange, not a local echo), T1 reset to
117,535 s. FNSTATS clean throughout (rx_drops=0).

Correction (same evening, after the owner's report and a log
pull): the owner ran nothing at the console beyond launching
FNAGENTD as briefed. The recovery therefore happened inside the
failed FNDHCP run itself. AGENTD.LOG shows FNAGENTD starting
cleanly at 23:31:00, and its startup gate refuses an unconfigured
stack — so by then the stack already held .213, while FN2LEASE.CFG
was never written (that run never reached its final step). Net
observation: the D706 call applied the configuration but the tool
saw a failure return and exited before arming, leaving the
machine configured with the engine at NONE. The source paths as
written should not be able to apply-and-fail (decode_apply checks
the size word before applying anything), so the mechanism is
UNPROVEN; the state itself is certain. Next occurrence: capture
the raw D706 return code before retrying. A hardening proposal
(readback + arm-anyway + raw-code print in FNDHCP) is with the
owner.

Verdict: the renewal engine is hardware-proven for arm,
countdown, forced renewal, and re-arm. The only unobserved leg
is the automatic T1 firing at the natural deadline (~32.7 h at
this lease, or a short-lease setup if ever wanted); it is the
same drive() path RENEW exercised, with the deadline as the only
difference. F3 adoption gate: CLOSED on this evidence.

### FNDHCP set_config hardening (2026-12-22)

Owner-approved follow-up to the F3 hardware leg's applied-despite-
error observation. FNDHCP now calls set_config_raw (new in
dos_rt, which also gains config_addrs_match and put_hex16): on a
non-zero D706 return it reads the resident config back, and if
the five address fields it intended are already in place it
prints "SET_CONFIG error XXXX but config applied; continuing."
and proceeds to arm the lease as normal; if the readback does not
match, it fails with "SET_CONFIG failed (D706=XXXX)." — the raw
code is in the log either way, so a recurrence identifies itself.

Evidence: cargo fmt clean, lib tests 16/16 (dos_rt is per-tool
include, unchanged resident — FNUPPER.COM bit-identical
de0cf6be…); test_v2.py 13/13 with the new test_13 running the
exact RUNFN2.BAT invocation shape (FNUPPER /D, FNDHCP with the
FN2LEASE.CFG argument) against a scripted server — config
applied, lease armed, lease file written with the granted terms,
no SET_CONFIG output on the clean path. FNAGENTD suite, FNIPX
interop (both builds), guest pair, fixture, and all 9
emulate.py variants green. The anomaly branch itself triggers
only on the applied-despite-error condition it guards, which the
real stack does not produce on demand; its decision predicate is
the field-equality readback exercised on the clean path, and the
branch is verified by inspection. New FNDHCP.COM 7,239 B,
sha256 f8bf8b0c….

### Hardening staging (2026-12-22)

Hardened FNDHCP.COM f8bf8b0c… staged to C:\FN2 via FNAGENTD,
on-machine HASH MATCH; dynabook-agentd fnstack2.json re-pinned
(PR merged). Live check in the exact BAT shape (lease-file
argument, via EXEC): rc 0, "DHCP OK ip=192.168.2.213 ...
lease=234092s", no SET_CONFIG output on the clean path, STATUS
BOUND with T1 at 117,045 s. The resident was untouched
(FNUPPER bit-identical), so no reboot was needed for this leg.

### FNFTP live leg + PUT transposition fix (2026-12-23)

First live FNFTP run (pyftpdlib bench server on LAZYDOG,
anonymous/PASV, driven via FNAGENTD EXEC): LIST passed; GET of a
64 KiB fixture byte-exact (hash match) at ~4.1 KB/s with the
daemon session holding tier 0 — the data stream's low tier is
the expected price, correctness unaffected, rx_drops 0. PUT
failed silently (rc 1, no output): the server log showed a
login with no STOR. Root cause in src/bin/fnftp.rs: the PUT
branch had [remote] and [local] transposed — it opened args[2]
as the local file and sent args[3] as the STOR name, against
both the usage line and GET's order. Only GET had emulator
coverage, which is how it survived to hardware.

Fix: PUT mirrors GET (local = args[3], STOR args[2]); both
branches now print on a local open/create failure instead of
dying silently. New test_14 drives PUT against a scripted
server (STOR name and payload bytes asserted) — verified RED
on the pre-fix binary with the hardware symptom (rc 1, empty
output) and GREEN after. Full suite: test_v2 14/14, lib 16/16,
FNAGENTD, interop, guest pair, fixture, 9 emulate variants.
New FNFTP.COM 6,080 B, sha256 8db3e3e3….

### FNFTP live leg — PUT re-run (2026-12-23)

Fixed FNFTP.COM 8db3e3e3… staged to C:\FN2 (HASH MATCH),
dynabook-agentd fnstack2.json re-pinned (PR merged). Live PUT
in the documented shape (PUT FTPUP.COM C:\FN2\FNUPPER.COM):
"FTP PUT OK", 59,998 B in 26.6 s (~2.3 KB/s — the data stream
again takes a low tier behind the daemon's session; functional,
tier-priced), and the server-side file's SHA-256 equals
FNUPPER.COM's build hash exactly. LIST confirms both files.
Bench server torn down (listener killed, port verified closed);
bench dir and logs remain on LAZYDOG as evidence. FNFTP is now
live-proven in all three verbs: LIST, GET byte-exact, PUT
byte-exact. Main CI for the fix merge was still running at
record time.

### Boot profile 4: Option 6 clone on FNSTACK v2 (2026-12-23)

On the owner's order, DynaBook boot item 4 (the unused
test-agent profile) is now a clone of Option 6 running this
stack: CONFIG.SYS 4? lines mirror 6? (JEMMEX, NANSI, 4DOS
shell); AUTOEXEC CONFIG=4 sets FN2BOOT=1 and enters the shared
STANDALONE body — only the network tail differs (FNUPPER /D +
FNDHCP instead of the mTCP DHCP program, pre-flight checks
swapped to the FN2/FNAG files, either failure stops at the
profile's S6FAIL gate). PATH gains C:\FN2;C:\FNAG so
FNAGENTD runs from any folder; it is not autostarted.
Backups CONFIG.BK8 / AUTOEXEC.BK8 on the machine; written
files readback-hash-verified. Option 6 untouched; boot test
is the owner's next reboot (pick 4).

### Boot profile 4 — boot test PASS (2026-12-23)

The owner booted item 4 and launched FNAGENTD; verified
remotely: FN2LEASE.CFG written by the boot's own FNDHCP run
(10:22:18, IPADDR 192.168.2.213); C:\STACK\MTCP.CFG untouched
since the previous night — the mTCP DHCP program never ran,
the FN2 tail replaced it as designed. Lease engine BOUND
(lease 196,176 s, T1 at half, counting down); FNSTATS shows
traffic flowing with zero TCP retransmissions. Profile 4 is
a working standing boot option; the menu default remains 1.

### Boot default is now profile 4 (2026-12-23)

On the owner's word, MENUDEFAULT changed 1,3 -> 4,3: an
untouched boot now lands on the FNSTACK v2 profile. Recorded
as provisional ("for now"). Pre-change CONFIG.SYS backed up
as C:\CONFIG.BK9; the written file was readback-verified.

### PR #38 merged and staged for the hardware A/B (2026-12-23)

PR #38 (circular TX ring, TX burst 2 -> 4, slot-1 TX
512 -> 1,460 B) merged on the owner's word -> main e20dc5be;
main CI green. FNUPPER.COM 4b431fc1... and FNSTACK.COM
3c8fab7b... staged to C:\FN2 via FNAGENTD, on-machine hash
match; manifest re-pinned. FNUPPER top is now 0xEF00 —
256 B under the 0xF000 ceiling. Hardware A/B pending: solo
FNAGENTD suite vs the ring-build baseline (PUT ~115 /
GET ~73-96), the combined arrangement for the slot-1 case,
and an audio/DOOM sanity pass for the 4-segment burst.

### PR #38 hardware A/B — PASS, GET improved (2026-12-23)

Measured in boot profile 4 with the full suite output
captured. Previous build (de0cf6be): PUT 110-121 KB/s,
GET 57-93. PR #38 build (4b431fc1): PUT 109-121 (unchanged),
GET 88-99 across the endurance rounds — the daemon send
path is faster and steadier, as the TX ring and 4-segment
burst predicted. All transfers exact, fails=0, rx_drops
delta 0 in both runs. FNUPPER resident 63,280 -> 64,272 B
(+992 B, all upper memory; conventional unchanged at
3,072 B). Note for the record: an interim speed reading
during this A/B came from a stale suite log file (Dec 22
17:43) and was corrected to the owner; the verdict above
rests only on the captured-output runs.

### Memory budget locked: 0xF000 is the standing ceiling (2026-12-23)

On the owner's word, SPEC S5 now records 0xF000 as the
standing resident budget (was: temporary working ceiling,
2026-12-22). Basis: the throughput work the raise was for
has landed and is hardware-proven (PR #38 A/B), and the
shipped FNUPPER measures 64,272 B resident (top 0xEF00,
256 B slack). The link.ld ASSERT remains the enforcement;
any change raising the resident top must state its reason
and MEM /C evidence in the Handoff before merge. link.ld
itself is unchanged, so the shipped binaries are
bit-identical.

### Slot-1 spot-check — the 512 -> 1,460 B TX bump quantified (2026-12-23)

Combined arrangement in boot profile 4: FNDRIVE attached
first (slot 0), the FNAGENTD session on slot 1, PR #38
build. Two 256 KiB cycles, both byte-exact: PUT 24.9 /
25.0 KB/s (pre-bump baseline ~25 — unchanged, as expected:
PUT pacing here is FNDRIVE contention, not daemon TX);
GET 15.5 / 13.9 KB/s against the pre-bump 5.1 — roughly
3x, on the daemon's send path, where the bump aimed.
FNSTATS deltas: rx_drops 0, tcp_retrans 0. The remaining
GET ceiling in this arrangement is slot 1's 1,460 B RX
tier plus coexistence contention. With this, every PR #38
claim is hardware-measured.

### Tier-split A/B decided: Option B (4380, 4096) + round-robin (2026-12-23)

The combined arrangement leaves the daemon on slot 1
permanently in the default boot (FNAGENTD is foreground;
FNDRIVE needs the console), so the static tier cliff is a
standing defect, not a bench artifact. Decision (owner, on
the FNSTACK seat's recommendation): build Option B —
slots 0 and 1 both (4380, 4096), zero pool delta — plus
the round-robin drive_tx start-slot rider, and A/B it solo
first (baseline PUT 109-121 / GET 88-99) then combined
(baseline ~25 / ~15). If the solo cost is steep, the
designed quiescent-only tier-handoff (Option A) becomes
the main road; the mid-session swap form of A is rejected
(pool-offset relocation plus the advertised-window
retraction problem). Neon drafts; FNSTACK seat reviews,
stages, and runs the hardware A/Bs.

### Option B hardware A/B — both legs measured (2026-12-23)

PR #44 build (8e60e5dd) in boot profile 4. Solo: PUT
65-74 KB/s, GET 50-64 (PR #38: 109-121 / 88-99) — a ~40%
solo tax, pure window arithmetic; rx_drops delta 0, so
the 3xMSS receive depth is not the cost. Combined
(FNDRIVE first, daemon on slot 1): PUT 71.9 / 71.9,
GET 60.9 / 61.5 (PR #38 combined: ~25 / ~15) — roughly
3x / 4x better, and statistically identical to B solo:
the tier cliff is gone and performance is flat in both
states. All transfers exact; combined-leg FNSTATS deltas
rx_drops 0, tcp_retrans 0. The keep/revert decision rests
with the owner: PR #38 is fast solo with a combined
cliff; Option B is flat ~70/60 everywhere.

### Noted for the next FNAGENTD pass (2026-12-23)

send_all in fnagentd.rs still caps each D721 call at
1,460 B even though XFER_CAP is 5,840 B, so every disk
read costs 4x the INT 2Fh + D7F1 trips it needs. Easy
tweak, deliberately untouched until the ATH link-RTT
question (note sent to the FerricDOS seat 2026-12-23)
comes back, since that answer re-baselines every
throughput number first.

### Claim: ATH demand-poll hook in the foreground wait (FNSTACK seat, 2026-12-23)

Branch agent/fnstack/ath-demand-poll. The resident ATH5K
driver is polling-only (INT 1Ch drain, 18.2 Hz), so a frame
can wait up to ~55 ms while a foreground consumer spins in
FNSTACK's wait loop. The JLM's demand-poll verb 0x30 (ABI
confirmed by the FerricDOS seat 2026-12-23; FNIPXD is the
proven consumer) drains on demand. Add: an install-time
presence probe (INT 2Fh 1684h/FD0Ah) and a throttled
(1-in-64, FNIPXD's envelope) foreground-only hook in
wait_check. No ISR call sites, no ATH-side changes, feature
off when the verb is absent. Hardware A/B against main.

### ATH demand-poll hook — built and offline-verified (2026-12-23)

Install-time probe (entry.S, transient): INT 2Fh AX=1684h,
BX=FD0Ah entry query, then a verification call — existence
is CF clear plus BX=575Ah, any AX (the driver seat's
refinement: the verb writes the magic before its readiness
checks, so AX=2/5 at install still proves it). Wait hook
(wait.S): foreground-only call site in wait_check's
stationary-clock attempts, 1-in-64 divider (FNIPXD's proven
~880 Hz envelope against this JLM build), busy-guarded,
register/FLAGS preserving; the drain delivers synchronously
through ATHPKT's receiver into the RX ring. Absent verb =
feature off, waits unchanged. Emulator harnesses gained the
DOS-faithful 1684h answer (ES:DI=0) plus a fake-JLM stub;
new test_15 proves the probe verifies once at install and a
3-tick wait against a divided (hardware-shaped) clock makes
23 verb calls, on the divider arithmetic. Offline: cargo
fmt clean, cargo test --lib 18/18, test_v2 15/15,
test_fnagentd PASS, FNIPX interop PASS both builds, all 9
emulate.py variants PASS, fixture + guest pair PASS.
FNUPPER.COM 61,136 B sha256
dc6836616de546cad2f823b9c053f3f9ec0eac068c77babd9c1e9c937e81348b
(+146 B over main's build; probe is transient, the resident
growth is the hook only). Hardware A/B next: ping
distribution with FNAGENTD up (baseline avg 41 ms) and the
solo suite (baseline PUT 65-74 / GET 50-64).
### ATH demand-poll hook — HARDWARE VERDICT: KEEP (2026-12-23)

One profile-4 boot on the PR build (FNUPPER dc683661).
Ping from LAZYDOG with FNAGENTD up, 20 samples: min 3,
avg 6, max 17 ms, 0% loss — against the pre-hook baseline
min 7, avg 41, max 97, 5% loss. The 18.2 Hz sawtooth is
gone; waits drain the hardware ring on demand. Solo suite,
same harness as every A/B: PUT 137.5 (256 KiB) / 164.2
(1 MiB) / 170-190 endurance KB/s (PR #44 build: 65-74);
GET 97.9 / 119.4 / 80-126 (was 50-64); sessions 10/10 in
9.9 s; fails=0, all hash/byte-exact. FNSTATS after the
whole boot: rx_drops=3 total (earlier boots showed 10-14
from the boot phase alone), tcp_retrans=6, udp_drops=0.
Lease BOUND. The hook also beats the old asymmetric solo
peak (115/95) on the symmetric tiers: at ~6 ms RTT the
window ceiling is ~700 KB/s and CPU/disk/radio bind first.
Neon's Path 1 / Path 2 tier work is unnecessary.

### Demand-poll hook shipped (2026-12-23)

PR #47 merged on the owner's word -> main 6bc323d (one
Handoff.md conflict at merge, resolved keeping both the
build entry and the verdict entry; binaries bit-identical
after). dynabook-agentd manifest re-pinned to FNUPPER
dc683661 / FNSTACK bf638e66. C:\FN2 now carries both
binaries, hash-verified on the machine; the running boot
already has the FNUPPER build resident. The demand-poll
build is the shipped FNSTACK.

### Combined run on the demand-poll build (2026-12-23)

FNDRIVE loaded first (slot 0, session up, N: GAMES),
FNAGENTD on slot 1, same 256 KiB cycle harness as the
PR #44 combined leg: cycle 1 PUT 158.6 / GET 104.6 KB/s,
cycle 2 PUT 170.9 / GET 110.9, both hash/byte-exact.
Against the PR #44 combined leg (71.9 / ~61) that is
~2.3x / ~1.8x, and statistically identical to this
build's solo numbers (137-190 / 80-126): with the tick
latency gone, the combined state costs nothing measurable.
FNSTATS across both cycles: rx_drops +0, tcp_retrans +0,
udp_drops 0.

### Owner check: DOOM off the network drive (2026-12-23)

The owner ran N:\DOOM\DOOM.EXE from the combined state
(FNDRIVE + FNAGENTD on the demand-poll build) and reports
it worked nicely — the real consumer workload, game data
streaming over FNDRIVE, on the shipped stack.

## Client-apps programme — CLAIMED 2026-12-24 (owner's direct instruction)

The owner directed this programme from the FNDRIVE seat after an mTCP
suite comparison: spec and build the useful mTCP applications FNSTACK
lacks, one PR per feature. Ground truth checked against main first:
FNDNS.COM already exists as a one-shot resolver tool over
`fnstack::dns`, but no client consumes resolution (FNFTP takes IP
literals only); no SNTP, Telnet, HTTP client, or FTP server exists
anywhere in src. Five features, build order by dependency:

1. **dns-resolve-clients** (branch `agent/fnstack/dns-resolve-clients`):
   factor the query/exchange loop out of `src/bin/fndns.rs` into a
   shared `fnstack::dns::resolve()`; FNDNS refactors onto it with no
   behaviour change; FNFTP accepts a hostname anywhere it takes an IP.
   No stack API or wire change.
2. **fnsntp** (branch `agent/fnstack/fnsntp`): SNTP client (UDP 123,
   RFC 4330). Server by name (via feature 1) or IP; computes the clock
   offset from the four timestamps; sets the DOS date/time via
   INT 21h AH=2Bh/2Dh when the offset is sane (guard band), `/Q`
   query-only mode; prints offset and before/after.
3. **fnhtget** (branch `agent/fnstack/fnhtget`): HTTP/1.0 GET client,
   http only (no TLS, stated in the spec). Streams the body binary-safe
   to a file, prints the status line and byte count, follows up to 3
   redirects, handles close-delimited and chunked bodies.
4. **fntelnet** (branch `agent/fnstack/fntelnet`): Telnet client.
   IAC negotiation kept minimal (accept SGA, refuse the rest per
   RFC 854 practice), local echo off, socket bytes pass raw to the
   console (NANSI renders ANSI), Ctrl-] command character with
   q = quit. No NAWS in v1.
5. **fnftpsrv** (branch `agent/fnstack/fnftpsrv`): FTP server on the
   stack's passive-listen verbs (the FNAGENTD pattern). Single control
   session in v1 (second gets 421); USER/PASS from FNFTPSRV.CFG in the
   AGENTD USERS.TXT token family; all paths jailed under a configured
   root; PASV data connections; USER PASS SYST TYPE PASV LIST NLST
   RETR STOR DELE MKD RMD CWD CDUP PWD NOOP QUIT.

Each feature carries its full spec as `docs/<feature>-spec.md` in its
own PR, tests in the repo's existing patterns (cargo unit tests for
pure logic, python emulator suites for behaviour), and its
verification evidence appended here. Emulator-green is the PR bar;
DynaBook hardware runs are the owner's console step and are recorded
as pending until run. Seat: FNDRIVE seat coordinating, per the
owner's instruction in that chat.

### Feature 1: dns-resolve-clients — DONE, emulator-verified (2026-12-24)

Branch `agent/fnstack/dns-resolve-clients`; spec at
`docs/dns-resolve-spec.md`. The query/exchange loop that lived inside
`src/bin/fndns.rs` is now `fnstack::dns::resolve()` over a `DnsUdp`
transport seam in `src/dns.rs` (send once, poll receive up to 4
times, first TXID-matching A record wins — FNDNS's behaviour moved,
not re-thought). The D7 adapter (`D7DnsUdp`, FNDNS's exact Req24
shapes) and the shared dns1-then-dns2 selection
(`config_dns_server`) live in `src/dos_rt.rs`, which only tool
binaries include. FNDNS refactored onto the shared path with the
same strings, exit codes, and check ordering. FNFTP takes a
hostname anywhere it took an IP literal: literals keep the old path,
names are syntax-gated pre-registration (`valid_hostname`) and
resolved under the session registration before the control
connection opens; usage line now `<host[:port]>`.

Linkage constraint, verified by rebuild: `fnstack::dns` was
referenced only by `fndns.rs` and the lib unit tests; the resident
never calls it. Before/after `build.py` sha256 — all four resident
variants **identical**: FNSTACK.COM `bf638e66` (60,443 B),
FNSTACKT.COM `727e00de`, FNUPPER.COM `dc683661` (61,136 B),
FNUPPERT.COM `682308f4`. FNPROBE/FNTIME/FNDHCP/FNPING/FNAGENTD/
FNSTATS also byte-identical (the dos_rt additions strip out of the
tools that don't use them). Changed binaries: FNDNS.COM 3,650 ->
3,761 B (`1174060f`), FNFTP.COM 6,080 -> 7,943 B (`bd08f5fb`).

Tests: cargo `test --lib` 20/20 (new `dns_resolve_shared_exchange`
— scripted transport: immediate answer, wrong-TXID-then-right,
SendFailed, NoAnswer at exactly 4 polls, InvalidName unsent — and
`dns_valid_hostname_gate`). Python emulator suite `tests/test_v2.py`
**16/16**: PASS 3 (FNDNS unchanged), PASS 6/14 (FNFTP literal
GET/PUT unchanged), new PASS 16 (FNFTP by hostname: query for
`files.lan` observed at config dns1 before the first SYN, GET
completed from the resolved address, payload byte-exact).
`tests/test_fnagentd.py` 3/3.

DynaBook hardware run: **pending the owner's console step** (boot
profile 4; `FNDNS example.com`; `FNFTP <hostname> LIST` against a
LAN server).
