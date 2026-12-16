# Phase 0 timing and RC8 binary tests

## FNTIME

Use an isolated test boot and the same configured LAN pair as FNBENCH.
This bench TSR takes registration 1 and the only UDP slot. It uses INT
2Fh ID D8h for its report and refuses a reported conflict. It adds no
timer hook. The callback runs on the FNSTACK stack, makes one nonblocking
receive and returns far. No disk or console calls occur in the callback.

1. Boot with a packet driver, no AGENTD or other IP stack. Install
   FNBENCH.COM. Run FNTIME.COM once to install silently and again to
   confirm a zero FNT1 line. Stop on a nonzero exit.
2. From the configured host run the command below with real LAN addresses.
   This first run is a control at the DOS prompt. Use one train per boot.
   Allow DOS idle processing for ARP. Check the host neighbor entry.
3. Read FNTIME.COM again and save its output and the sender summary.
   Reboot to unload. Repeat with a fresh monitor for the game trial.
4. For the game trial ensure the host already has the correct LAN neighbor
   mapping before entering the game. Start the sender after active play
   begins. Keep playing until at least a few seconds after sending ends.
   Quit normally and read FNTIME.COM again. Record game, version, sound
   settings, throttling, observed stalls, and both outputs. An expired
   neighbor entry can cause loss because timer service never sends ARP.
   Repeat if neighbor resolution or sender timing was unreliable.
5. Reboot before memory qualification. Exclude this test TSR from
   S6CHECK measurements of the production stack.

    python timing_peer.py 192.0.2.1/24 192.0.2.2 --count 600

The peer sends 8-byte UDP datagrams from port 8025 to port 8025 with
ASCII FNT1 and a little-endian u32 sequence starting at 1. The requested
spacing is 100 ms. Compare against the actual host time and maximum gap.

FNT1 fields are hexadecimal u32 values, in order.

| Field | Meaning |
|---|---|
| total | Valid deliveries including duplicates |
| first | First sequence observed |
| highest | Highest sequence observed |
| skipped | Holes when a new high arrives, including later recovered holes |
| late | Reordered packets or duplicates |
| invalid | Invalid marker, port, size or dequeue failure |
| start | BIOS tick at first delivery |
| last | BIOS tick at most recent delivery |
| peak | Largest tick interval between consecutive valid deliveries |
| same_tick | Consecutive deliveries with identical BIOS tick values |

Check first and highest against 1 and the send count for edge losses.
For a clean 600-frame train expect 600, 1, 600, 0, 0, 0 in the first
six fields. Compare elapsed ticks (midnight modulus 0x1800B0), peak
and same_tick with the idle control. Tick rate is game-dependent.
These values measure callback spacing, not one-way latency. A stalled
clock or deferred work after exit can distort results. The monitor
cannot distinguish INT 28h delivery from INT 1Ch. Do not infer timing
success from packet counts alone.

    python tests/emulate.py --timing
    python tests/emulate.py --timing --train

The first test overwrites released memory and checks the resident
callback and second invocation with gaps, midnight, late packets,
invalid markers, same-tick suppression and idle service. The train
uses a simulated clock and injects on each send with a 1Ch opportunity.
It is a deterministic regression, not a game run.

## Two emulated DOS machines

    python tests/emulate.py --doswifi PATH_TO_RC8_FNWIFI.COM
    python tests/emulate.py --doswifi PATH_TO_RC8_FNWIFI.COM --denied
    python tests/emulate.py --doswifi PATH_TO_RC8_FNWIFI.COM --no-diag

The server image stays external. SHA-256 must match
6d08e9fa8f6726196b4b05d3c724a7527bafe669f7ea3602d57f88e80fab8082.
The two Unicorn instances run the actual COM binaries. Only synthetic
in-memory files, test addresses and a disposable fixture key are used.
No host credentials or network sockets are accessed. Ethernet frames
pass between packet callbacks. FNWIFI generates its own HEALTH counters.
DOS, BIOS, scheduling and packet drivers are simulated. The live
independent FreeDOS test in the README remains required.


## Independent FreeDOS pair (0.3o)

Use Linux, Python 3.10+ and qemu-system-i386 with ISA NE2000 support.
Start from the phase0 branch in the repo root. The 0.3l guest floppy
can supply the boot sector, KERNEL.SYS, COMMAND.COM and NE2000.COM.
Supply the unmodified RC8 FNWIFI.COM separately. If the driver is absent
from the root, append --driver PATH_TO_NE2000.COM. The matching file is
[FREEDOS/DRIVERS/CRYNWR/NE2000.COM](https://github.com/kevsthabest/dynabook-freedos/blob/12275cef11de5921a231087393ad10738d138129/FREEDOS/DRIVERS/CRYNWR/NE2000.COM).
The FDNET copy has a different hash.

    python3 tests/guest/test_pair.py
    python3 tests/guest/pair.py guest.img FNWIFI.COM --check
    python3 tests/guest/pair.py guest.img FNWIFI.COM > pair-result.json

Use only a trusted 1.44 MiB FAT12 FreeDOS source. The runner reads
the original and rebuilds both floppies from a file allowlist. It pins
the driver, client and RC8 binary hashes. It ignores the original startup
files and creates a new disposable test key per run. The temporary FAT
volume contains only test files. No external network, host NIC, privileged
tap device or production credentials are needed. Each guest uses its own
socket endpoint, MAC and packet driver. Server readiness is checked from
VGA text via QMP. The client runs direct redirected install, status and
FNLOGIN. This does not run the separate /T echo fixture.

Only accept exit 0 with result PASS, server_ready true, the expected
client messages and the validated 13 counters. MEDIA ONLY confirms file
readback and hashes. It says nothing about guest boot or traffic.
Retain the JSON from a successful full run and record the tested commit.
The client image hash changes with the random key. Temporary disks are
removed on exit. Keep any interrupted run's temp files private.
