# dns-resolve-clients — spec

Feature 1 of the client-apps programme (claimed in Handoff.md,
2026-12-24, the owner's direct instruction). One shared DNS
resolution path for the DOS client tools, and FNFTP learns to take a
hostname. No stack API change, no wire change, no resident change.

## Problem

`FNDNS.COM` already resolves names, but the query/exchange loop lives
inside `src/bin/fndns.rs`, so no other tool can use it. `FNFTP.COM`
accepts only IPv4 literals in its host argument, even though the
stack configuration has carried `dns1`/`dns2` since the DHCP work.
Every future client in this programme (SNTP, HTGET, Telnet) needs the
same resolution step; it should exist exactly once.

## What exists today (the behaviour being preserved)

`src/dns.rs` is a pure RFC 1035 codec — `build_query` and
`parse_a_record`, no I/O. All transport lives in `fndns.rs`:

- Server selection: an explicit `[server_ip]` argument wins;
  otherwise the stack config's `dns1` if non-zero, else `dns2` if
  non-zero, else the tool fails with `No DNS server configured.`
- Transaction ID: `(ticks() as u16) ^ 0x444e`.
- Exchange: register a dynamic consumer, open an ephemeral UDP
  handle (D710), send the query once to `server:53` (D712), then
  poll receive (D713) up to **4 times**. Each received datagram is
  parsed; the first datagram whose TXID matches and that carries an
  A record wins. A receive error or a non-matching datagram does not
  abort the loop — the next poll still happens. Close (D711) and
  unregister happen on every path after a successful open.
- Errors, verbatim strings and exit code 1 in every case:
  `Invalid DNS server IP.` (bad explicit server), `GET_CONFIG
  failed.` (config read failed), `No DNS server configured.`,
  `Invalid hostname.` (`build_query` rejected the name — checked
  before registering), `Register failed.`, `UDP open failed.`,
  `DNS lookup failed.` (send failed, or no usable answer after 4
  polls). Success prints `<host> -> <ip>` and exits 0.

## Design

### `fnstack::dns::resolve()` — the shared exchange

In `src/dns.rs`, beside the codec:

```rust
pub trait DnsUdp {
    /// Send one datagram to `server:DNS_PORT`. `false` = transport error.
    fn send_to(&mut self, server: [u8; 4], pkt: &[u8]) -> bool;
    /// Poll once for a received datagram. `Some(n)` = `n` bytes in `buf`.
    fn recv(&mut self, buf: &mut [u8]) -> Option<usize>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// `build_query` rejected the name.
    InvalidName,
    /// The transport refused the query datagram.
    SendFailed,
    /// Polls exhausted with no usable A record.
    NoAnswer,
}

pub fn resolve(
    udp: &mut impl DnsUdp,
    server: [u8; 4],
    name: &[u8],
    txid: u16,
) -> Result<[u8; 4], ResolveError>
```

Semantics are FNDNS's current loop, moved — not re-thought: build
the query into a 512-byte buffer (`None` → `InvalidName`), send once
(`false` → `SendFailed`), then up to 4 receive polls, parsing each
datagram and returning the first A record (`Ok`), else `NoAnswer`.
The caller owns the transport lifecycle (register/open/close),
because only the caller knows when the registration must die
relative to its own session — FNFTP keeps one registration across
resolution and its TCP session.

The TXID is a parameter, not generated inside `resolve()`, so
`dns.rs` stays free of any clock source; both callers pass
`(ticks() as u16) ^ 0x444e`, FNDNS's existing derivation.

### The D7 transport adapter lives in `dos_rt.rs`

`src/dns.rs` must not learn about INT 2Fh: the resident stack links
the same lib crate, and a DOS-calling resolver has no business in
it. The adapter therefore lives with the other per-bin runtime
helpers in `src/dos_rt.rs`, which only tool binaries include:

- `D7DnsUdp { tok, handle }` with `open(tok) -> Option<D7DnsUdp>`
  (D710, ephemeral local port) and `close(self)` (D711). Its
  `DnsUdp` impl reproduces FNDNS's exact `Req24` shapes: send =
  `Req24::new(54)` with `peer_port = DNS_PORT`, `peer_ip = server`;
  recv = `Req24::new(36)` into the caller's buffer, `Some(actual)`
  on `ax == 0`.
- `config_dns_server() -> Result<Option<[u8; 4]>, ()>` — reads the
  stack config once and returns the first non-zero of `dns1`,
  `dns2` (FNDNS's selection order, shared so the two tools can
  never drift apart). `Err(())` = GET_CONFIG failed;
  `Ok(None)` = neither server configured.

### FNDNS refactors onto it — no behaviour change

Same argument parsing, same strings, same exit codes, same order of
checks. One structural note: FNDNS still pre-validates the name with
`build_query` before registering (as today), so an invalid hostname
reports `Invalid hostname.` even on a machine with no stack;
`resolve()` rebuilding the same query internally is invisible.

### FNFTP accepts a hostname

`FNFTP <host[:port]> <LIST|GET|PUT> [remote] [local]` — the host
part may now be a hostname. The usage line changes `<ip[:port]>` to
`<host[:port]>`; everything else about the command line is
unchanged. Resolution happens after argument/verb validation and
registration, before the control connection opens:

1. If the host part parses as an IPv4 literal (`parse_ip`), use it —
   the path every existing script takes, byte-for-byte as today.
2. Else if it is a syntactically valid hostname (new pure helper
   `fnstack::dns::valid_hostname`: dot-separated labels of
   letters/digits/hyphens, 1–63 bytes each, no leading/trailing
   hyphen, total ≤ 253 bytes), resolve it via `config_dns_server()`
   and `resolve()`.
3. Else print `Invalid host.` and exit 1, as today.

Failure strings inside step 2 mirror FNDNS's vocabulary:
`No DNS server configured.` when the config carries no server
(GET_CONFIG failure folds into the same message — FNFTP has no
history of distinguishing it), `DNS lookup failed.` on any
`ResolveError`. Exit code 1 in both cases, control connection never
opened.

A name that is neither a valid literal nor a valid hostname never
reaches the network. A dotted-quad lookalike with an out-of-range
octet (e.g. `999.1.1.1`) fails `parse_ip`, passes the hostname
syntax check, and is sent to the DNS server as a name — it fails as
`DNS lookup failed.` That is accepted: it matches how resolvers
treat such input, and the alternative (a second, stricter IP
grammar) would duplicate `parse_ip`.

Deliberately out of scope: trying `dns2` when `dns1` is configured
but dead. FNDNS has never done that (selection is first-non-zero,
not try-in-order), and this feature preserves FNDNS semantics
exactly; a try-in-order resolver is a behaviour change that needs
its own decision. The PASV reply address is server-supplied and
stays a literal — "anywhere it takes an IP" means the command-line
host argument, the only place FNFTP takes one from the user.

## Linkage constraint — the resident must not change

`fnstack::dns` is referenced today only by `src/bin/fndns.rs` and
the lib's own unit tests; the resident (`src/main.rs`) never calls
it, and no bin includes `dos_rt.rs` except the tools. `resolve()`
and `valid_hostname` are therefore dead code in the resident link
and must be stripped. This is verified, not assumed: `build.py` is
run before and after the change and the sha256 of every resident
variant (FNSTACK.COM, FNSTACKT.COM, FNUPPER.COM, FNUPPERT.COM) must
be identical. If any resident hash moves, the change stops and the
PR explains instead of proceeding.

## Tests

- Cargo unit tests (`src/tests.rs` patterns) for the pure parts:
  `resolve()` against a scripted in-memory `DnsUdp` — immediate
  answer, wrong-TXID datagram then the right one, send failure,
  four empty polls, invalid name — plus `valid_hostname` accept /
  reject cases.
- Python emulator suite (`tests/test_v2.py` patterns): FNDNS's
  existing test must pass unchanged; a new FNFTP-by-hostname test
  runs the DNS exchange and then a full FTP GET in one session,
  asserting the control connection went to the resolved address.
- Full `build.py` with before/after hashes recorded in Handoff.md.

## Hardware verification

Emulator-green is the PR bar for this programme. The DynaBook run —
boot profile 4, `FNDNS example.com`, then `FNFTP <hostname> LIST`
against a LAN server — is the owner's console step and stays
recorded as pending until run.
