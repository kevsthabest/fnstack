# FNSTACK LOADHIGH trial

[Option 6 hardware PASS](https://github.com/kevsthabest/fnstack/blob/8ca0ef0/Handoff.md)
on 2026-12-16. The largest free block went from 611 to 608 KiB and
both TCP and UDP passed. Capture MEM /C during the combined trial.

The stock FNSTACK.COM remains the known low-load build. FNUPPER.COM
is a separate test build. It refuses a fresh low install. If a stack
is already present, a bare invocation only queries it. Start clean.

## Why the split is necessary

[ATH provider packet_api.rs](https://github.com/kevsthabest/ferric-drivers/blob/main/crates/ferric-ath-provider/src/packet_api.rs)
(blob ea96362bd9a3fd85ffa72c347c2890d0c159c6ad) checks the filter,
callback, MAC destination, transmit buffer and receive offer with
linear(). Anything ending above physical 0xA0000 fails. At a UMB PSP
the original ARP filter alone is enough for AH=02 to return DH=05.
The generic hardware error did not identify the specific failing call.

The upper build uses a separate DOS block below that limit. It saves
and restores the allocation strategy, uses first-fit conventional
allocation, and checks the returned range. A five-byte far jump enters
the existing callback in the UMB. Copy-in completes before RX publication.
TX has separate space so an arriving frame cannot overwrite a send.
The driver still enforces its normal DMA and stub exclusions.
The program retains its PSP-owned block on TSR exit. Normal failed
installs release handles before DOS termination frees memory. If a
release fails, reboot. The callback and block are deliberately retained.

| Request | Bytes |
|---|---:|
| Upper TSR, including PSP and private stacks | 24,256 |
| Conventional I/O block, 191 paragraphs | 3,056 |
| Total before allocator metadata | 27,312 |

The existing D700 query reports the main TSR block only. Include both
blocks in accounting. The 24 KiB standalone target is exceeded by
2,736 bytes. Actual conventional savings require S6CHECK measurements.

## Hardware trial

Use the same connected profile and current lease for both runs. Stop
AGENTD before installing. Exclude FNIPX, FNTIME and other network clients.
Do not edit the boot files. On the host, with Python 3.12, prepare a
separate configured file and record the printed hash.

    python configure.py LEASE.CFG PEER_IP --upper

Copy FNUBENCH.COM to the test directory and verify its hash. Keep
FNBENCH.COM intact. On a clean boot capture the complete console output.

    S6CHECK /M
    MEM /C
    LH FNUBENCH.COM
    FNUBENCH.COM
    S6CHECK /M
    MEM /C

Only proceed past LH if the install succeeded. Capture the FNUPPER
line. PSP and low are segment addresses in hex. Block is the initial
PSP allocation in paragraphs, not the retained size. Expect PSP at or
above A000, block at least 05EC, and low below A000. Err is the packet
driver DH on registration or MAC failure, or DOS AX on memory allocation,
environment release or strategy restoration failure. Zero may indicate
a local validation failure. Save the accompanying stage message.

Start python peer.py PEER_IP CLIENT_IP on the matching host. Then run

    FNUBENCH.COM /T

Require DOS success and both peer passes. Reboot before repeating
with the original FNBENCH.COM loaded low. Compare memory on the same
profile. A fallback to low, a missing second block, or a failed test
does not qualify LOADHIGH. Do not use the full three-consumer gate
until the other components can run concurrently.

## Offline reproduction

    python build.py
    python tests/emulate.py --old-upper
    python tests/emulate.py --upper
    python tests/emulate.py --upper --launch --freecom --redirect
    python tests/emulate.py --upper --timing --train
    python tests/emulate.py --upper --doswifi PATH_TO_RC8_FNWIFI.COM

The old-upper case expects refusal. Additional --upper failure cases
are --fallback, --small, --no-low, --reject-ip, --reject-mac,
--env-error and --release-error. Unicorn models the DOS allocator and
packet address constraints. It does not run JemmEx or ATHPKT.
