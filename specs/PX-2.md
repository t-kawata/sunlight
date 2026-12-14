# Implementation Order (TDD Red-Green-Refactor)

Implementation must strictly follow the **Red → Green → Refactor** sequence. Skipping steps, reordering, or parallel execution is prohibited.

## 1. Red — Fully Implement Failing Tests

Before writing a single line of implementation code, write a failing test suite that achieves 100% coverage of the spec's **Goal, Purpose, Motivation, Constraints, Scope, Acceptance Criteria, and Invariants**. Coverage of these seven elements is mandatory; partial implementation is not acceptable.

When the ticket defines **Contracts** (Precondition/Postcondition/Invariant from graph edge annotation), the Red phase must first translate each Contract into testable form — input schemas, output assertions, and invariant predicates — before implementing them as concrete test code. A Contract whose Precondition/Postcondition/Invariant cannot be expressed as a testable assertion is not yet fully specified.

- Tests must cover all observable behaviors, edge cases, failure modes, and invariants. Any behavior not covered is considered undefined and fails review.
- If a feature is deterministic yet fundamentally untestable, this is not a testing gap but an architectural defect. Redesign the system until it is testable before proceeding to implementation.
- Confirm that all tests fail red due to the absence of implementation. Tests that pass green by accident (e.g., meaningless assertions) are invalid.

## 2. Green — Implement Behavior (No Stubs, No Test Modification)

Implement the **behavior** specified by the tests; do not treat passing the tests as an end in itself. Tests are a means of verifying correctness, not the goal itself.

- Implementations that merely satisfy the literal wording of tests—via hardcoding, input-specific branching, or stubbed return values—are prohibited. The implementation must be a generalized, correct solution.
- If it is impossible to distinguish, via testing, whether an implementation is genuine or a disguised green, this indicates a design flaw caused by insufficient coverage. Add tests until the distinction is possible before proceeding with implementation.
- Modifying, deleting, or weakening tests to make an implementation pass is strictly forbidden. The implementation must conform to the tests; the reverse is never acceptable.
- An implementation whose correctness cannot be proven is invalid. It is not considered complete until it (or its design) is restructured into a provably correct form.

## 3. Refactor — Apply the Boy Scout Rule (Green State Only)

Refactor only after all tests are green. Refactoring in a red state is prohibited.

- Apply the Boy Scout Rule (leave the code cleaner than you found it; readability = translatability) to eliminate `unwrap()` calls, hardcoded values, false comments, and untested code in anything you touch.
- Verify that all tests remain green before and after each refactoring step. If a refactor breaks green, roll it back immediately.

## Definition of Done

Implementation is considered incomplete unless all of the following are satisfied:

- The tests fully and precisely specify the intended behavior.
- The implementation passes all tests green, without exception.
- Correctness is empirically guaranteed by the tests (not a disguised green).
- No gap exists between test coverage and intended behavior.

Green without red, green achieved by modifying tests, and green achieved through stubs are all violations and constitute incomplete work.

# Target ticket is PX-2: Stable server identity and automatic reconnect across DHCP IP changes

**Ticket Key**: PX-2 · **Phase**: -1

**RFC Source**: `docs/NEW.md`

---

## Background

### Goal
Make a paired Sunshine server recoverable by identity rather than by address: when DHCP assigns a new IPv4 address to the same server certificate, the client must rediscover it, authenticate with the existing pin, resume the session, and return to Streaming without re-pairing or manual identity edits.

### Purpose
The user selects a host once. An address change is an infrastructure detail, not a user task. The client keeps the stream window alive, shows a reconnecting OSD, and follows the server across addresses while still refusing any certificate the user did not explicitly pin.

### Motivation
On 2026-12-14, sh02 moved from 192.168.0.14 to 192.168.0.7 and sh03 moved from 192.168.0.7 to 192.168.0.11. The client stored pins by address and the worker kept the --ip it was born with, so every reconnect probed the old address with another server certificate and logged "Sunshine XML error status_code=unavailable: pinned HTTPS probe failed". The server still reported PairStatus=1 over mTLS. A manual pin remap repaired the connection, proving that the pairing and the certificate were valid and only the address mapping was wrong.

### Constraints
- Post-pairing trust accepts only certificates explicitly stored by a completed pairing; no danger_accept_invalid_certs, no Bootstrap fallback, no trust-on-first-use.
- A changed server certificate is a re-pair event and is never auto-accepted.
- The stream window remains alive; reconnect work stays off the winit thread; exactly one attempt is in flight.
- The server identity is the Sunshine /serverinfo uniqueid; the IPv4 address is a volatile hint.
- C017 keeps its security invariant. C014's fixed 500ms retry is deliberately superseded by C023's bounded exponential schedule; the new contract replaces the old test rather than weakening it.
- TDD Red-Green-Refactor, no test weakening, no stubs, typed errors, and no secret material in logs.

## Scope

- [src/identity.rs] modify: add PairedServerRecord { cert_pem, hostname, label, last_address } and paired_servers: BTreeMap<String, PairedServerRecord> keyed by server uniqueid; keep paired_server_certs as a legacy read-only migration source; add pin_server(uniqueid, record), pinned_server(uniqueid), legacy_pins(), and migrate_legacy_pin(address, cert_pem, observed_uniqueid, hostname). Before: trust is indexed by a volatile address and has no server identity. After: trust is indexed by a stable uniqueid and old entries can migrate.
- [src/identity.rs] modify: make save atomic (write a temporary file in the same directory, flush it, rename it) and preserve mode 0600; validate that uniqueid is nonempty. Before: an interrupted save can truncate identity.json. After: pairing and migration cannot lose the identity or expose key material.
- [src/sunshine_api.rs] modify: extend ServerInfo with uniqueid, https_port, and http_port; parse uniqueid, HttpsPort, ExternalPort, and LocalIP from the serverinfo XML. Before: ServerInfo cannot name the server or report non-default ports. After: every probe yields a stable identity and the advertised ports.
- [src/sunshine_api.rs] modify: replace TlsTrust::Pinned(String) with a pinned certificate set and add probe_server(endpoint, identity, pins, timeout) -> Result<ServerInfo, ProbeError>; after the handshake, read /serverinfo and require its uniqueid to match the pin record. Before: one pin is tied to one address. After: any explicitly pinned certificate identifies its uniqueid at any address.
- [src/sunshine_api.rs] modify: add typed errors CertificateChanged { expected_sha256, observed_sha256, uniqueid }, NoPinnedCertificate, UnknownServer, Unreachable, and HttpStatus; remove the fabricated 'unavailable / pinned HTTPS probe failed' error and the _ => None error swallowing at line 234. Before: every failure collapses into one misleading message. After: logs name TLS mismatch, timeout, connection refused, HTTP status, and uniqueid.
- [src/sunshine_api.rs] modify: add resume_or_launch(endpoint, identity, pins, settings, current_game) that calls /resume first and falls back to /cancel then /launch; carry the returned sessionUrl0 and a fresh rikey. Before: a stale current_game can block recovery. After: the new session URL is rebuilt deterministically.
- [src/discovery.rs] modify: add ResolvedService { instance, target_host, addresses: Vec<Ipv4Addr>, port, txt: BTreeMap<String, String> }, scan_mdns_services(duration) -> Vec<ResolvedService>, and resolve_server(server_id, label, explicit_hint, timeout) -> Result<Vec<HostEndpoint>, ResolveError>. Before: scan_mdns_sunshine returns only IPv4 strings and discards the instance name and target host. After: a moved service is re-resolved and every advertised address becomes a candidate.
- [src/discovery.rs] modify: dedupe probed candidates by server uniqueid, not by address; keep explicit hosts as address hints and never as identities. Before: a stale address string is the key. After: two addresses of one server collapse to one discovered host and a reused address cannot impersonate another server.
- [src/app.rs] modify: introduce HostResolver and ResolvedTarget; WorkerApp holds server_uniqueid and server_label instead of host_ip; request_params resolves the last address first, then mDNS, then probes. Before: the worker retries the address it was spawned with. After: every attempt follows the server identity to its current address.
- [src/app.rs] modify: add ReconnectPolicy with RECONNECT_BACKOFF_INITIAL = 250ms, RECONNECT_BACKOFF_MAX = 10s, jitter, and attempt reset on success; replace the fixed 500ms constant. Before: 500ms forever and log spam. After: bounded exponential backoff with one timer and no busy spin.
- [src/app.rs] modify: add a reconnect OSD that shows the label and current address, keep the window and last frame, suppress input while disconnected, and request an IDR after transport restart. Before: the user sees only a frozen window and a warning log. After: reconnecting is visible and the picture resumes from a keyframe.
- [src/cli.rs] modify: add hidden --server <uniqueid> and keep --ip as an explicit-host hint; worker_arguments emits --server, --name, and the optional --ip hint in a backward-compatible order. Before: a worker cannot know which logical server it owns. After: the manager can spawn a worker that resolves its server on every attempt.
- [src/main.rs] modify: DiscoveredHost gains uniqueid; discovery probes with the pinned set when a pin exists and with Bootstrap only before pairing; spawn_workers passes the uniqueid and label; pair_selected_hosts still pairs only unpaired hosts. Before: a paired host is discovered but a moved address still uses the stale address. After: a paired host is spawned by identity and resolves its address.
- [src/transport.rs] modify: carry server_uniqueid and resolved_address in StreamParams; stop the old transport before a new session URL starts; request a fresh IDR after restart. Before: a stale session URL can outlive an address change. After: the transport always starts on the current session.
- [tests] add: tests/identity_migration.rs and tests/app_reconnect.rs; extend tests/tls_pinning.rs and tests/discovery_probe.rs; cover C020-C025 with fakes and a real rustls mTLS two-address fixture. Before: no test covers address changes or uniqueid binding. After: every contract has a Red test.
- [docs/NEW.md] update: describe the stable-identity trust model, the uniqueid pin record, the address-change recovery flow, and the explicit re-pair boundary. Before: the design implies address-keyed pins. After: the design matches the implementation contract.
- Out of scope: automatic acceptance of a changed certificate, automatic re-pairing without user approval, a Windows/Linux client port, IPv6-only discovery, and a manager-level supervisor.
- Out of scope reason: auto-accept would turn pinning into trust-on-first-use and weaken C017; the client is macOS-specific; IPv6 and a supervisor are separate tickets.
- Affected: C017 security invariant (preserved), C014 timing contract (superseded), C008 discovery contract (extended), C009 worker command contract (extended), worker lifecycle, trust-store schema, and the reconnect OSD.
- Affected: no new crate dependency; mdns-sd, rand, reqwest, quick-xml, serde, and thiserror already cover the design. Config: identity.json gains a paired_servers schema; hosts.json accepts an optional uniqueid or label hint. API: hidden worker flags change, while --ip remains accepted as a hint.
- [src/e2e.rs] modify: replace trust_for(identity, host) with pinned trust selected by uniqueid; if the disposable e2e target has no pin, keep Bootstrap only for that harness path; before: the harness looks up a pin by address; after: it uses the same uniqueid-keyed trust as production.
- [src/pairing.rs] modify: after phase 5, fetch /serverinfo with the just-pinned certificate, read uniqueid and hostname, and store a PairedServerRecord; keep the legacy address entry only for migration; before: pin_server_certificate stores endpoint.ip; after: pairing records the stable server identity.
- [tests/support] add: a Node HTTPS mock (mock_sunshine.mjs) with requestCert, per-route handlers, and request logging, plus a Rust helper module that starts and stops it and generates test certificates with rcgen; before: no mTLS integration fixture exists; after: C021, C022, and C025 run against a real TLS handshake without a new Rust crate.

## Implementation Target Files

- `src/app.rs`
- `src/cli.rs`
- `src/discovery.rs`
- `src/e2e.rs`
- `src/identity.rs`
- `src/main.rs`
- `src/pairing.rs`
- `src/sunshine_api.rs`
- `tests/tls_pinning.rs`
- `tests/session_resume.rs`
- `tests/support/mod.rs`
- `tests/support/mock.rs`
- `tests/support/mock_sunshine.mjs`
- `docs/NEW.md`

## Investigation

Source and evidence gathered for PX-2:

- Design sources: docs/NEW.md is the only design source; no RFC graph is available (pipelineAvailable=false). The ticket extends the PX-1 implementation currently in src/.

- Current identity model: src/identity.rs:28-35 defines ClientIdentity { unique_id, cert_pem, key_pem, paired_server_certs: HashMap<String, String> }. The map key is whatever string the caller passes. src/identity.rs:97-106 pins and looks up by that key. src/pairing.rs:494 calls pin_server_certificate(&endpoint.ip, server_cert_pem). Therefore the trust anchor is indexed by a volatile IPv4 address.

- Current trust path: src/app.rs:199-203 builds TlsTrust::Pinned(identity.pinned_server_certificate(&host)) or Bootstrap. src/sunshine_api.rs:97-121 builds the reqwest client; Pinned uses tls_certs_only([certificate]) and tls_danger_accept_invalid_hostnames(true). Bootstrap is the only path with tls_danger_accept_invalid_certs(true).

- Current probe: src/sunshine_api.rs:223-264 fetches /serverinfo. In Pinned mode, any send error or non-2xx response sets https_body=None and returns ApiError::XmlStatus { code: "unavailable", message: "pinned HTTPS probe failed" }. The actual reqwest error is discarded by the _ => None arm at line 234. The message is fabricated by the client, not returned by Sunshine.

- Current discovery: src/discovery.rs:125-148 browses _nvstream._tcp.local. and keeps only IPv4 strings from ServiceResolved. The instance name, target host, port, and TXT map are discarded. probe_candidates_with (156-188) dedupes by address and returns DiscoveredHost { ip, label, server_hostname, paired }. src/main.rs:71-100 runs discovery once at startup with TlsTrust::Bootstrap and spawn_workers passes --ip (src/cli.rs:88-93).

- Current reconnect: src/app.rs:25 has RECONNECT_BACKOFF = 500ms; src/app.rs:147-180 retries the same host_ip; src/app.rs:382-404 spawns build_stream_params with the cloned fixed host; src/app.rs:407-418 logs "reconnect preparation failed" and schedules another 500ms attempt. The worker never re-resolves mDNS and never changes the address.

- Current session: src/sunshine_api.rs:334-384 resolves the desktop app id only when current_game is zero, calls /resume when current_game == app_id, otherwise /launch, and returns sessionUrl0 plus a fresh rikey. There is no fallback after a rejected resume.

- Observed Sunshine contract (real hosts, 2026-12-14): an mTLS GET /serverinfo returns <hostname>sh02</hostname>, <uniqueid>53E94256-E516-1B02-6698-D38135179A90</uniqueid>, <HttpsPort>47984</HttpsPort>, <ExternalPort>47989</ExternalPort>, <LocalIP>192.168.0.7</LocalIP>, <PairStatus>1</PairStatus>, and <state>SUNSHINE_SERVER_FREE</state>. The same uniqueid is stable across address changes; PairStatus=1 proves the pairing survives the address change. /serverinfo over plain HTTP reports PairStatus=0 because the request is unauthenticated.

- Incident evidence: the identity contained pins for 192.168.0.4, 192.168.0.7, 192.168.0.10, 192.168.0.14, and 192.168.0.26. After the DHCP rotation, the host at 192.168.0.7 presented the certificate previously pinned at 192.168.0.14 (sh02) and the host at 192.168.0.11 presented the certificate previously pinned at 192.168.0.7 (sh03). The sh03 worker still carried --ip 192.168.0.7. This is exactly the failure the ticket fixes.

- Existing tests: tests/tls_pinning.rs has one smoke test that builds a client; it does not perform a handshake or compare certificates. tests/discovery_probe.rs and tests/app_state.rs are listed by PX-1 but do not exist in the current tree. New tests are therefore required, not extensions only.

- Dependencies: mdns-sd 0.21.7, rand 0.10.4, reqwest 0.13.5 with rustls, quick-xml 0.41.0, serde/serde_json, and thiserror are already present. No new crate is required. src/identity.rs already imports serde and x509-parser; rcgen and p256 cover certificate parsing and signing.

- Contract interactions: C017 says post-pairing requests accept only the pinned certificate and reject any different certificate. PX-2 preserves that invariant by treating the set of explicitly pinned certificates as the trust set and binding each certificate to a uniqueid; an unknown certificate is still rejected. C014 says 500ms retry; PX-2 deliberately supersedes the fixed interval with C023's bounded exponential schedule. C008 and C009 are extended, not removed.

- Risks: mDNS caches may return stale addresses; a reused address may host an attacker (pinning rejects it); a server reinstall changes the certificate and requires re-pairing; a stale Sunshine session may block /resume; multiple workers may write identity.json; macOS interface changes may need a new mDNS daemon; explicit hosts files may still contain stale addresses.

## Acceptance Criteria

- Happy path: cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, and cargo build --release pass; C020-C025 each appear in a UT or IT; a paired server whose address changes is rediscovered, authenticated with the existing pinned certificate, resumed, and streamed again without re-pairing or manual identity edits; the window stays open and the OSD shows the reconnect.
- Error case: a changed or unknown certificate is rejected with a typed CertificateChanged error carrying the expected SHA-256 fingerprint set and the uniqueid (observed_sha256 is None when the TLS stack does not expose the rejected certificate); no /serverinfo, /launch, /resume, or /cancel request is sent after rejection; no post-pairing request accepts an invalid certificate; the user receives a clear re-pair instruction.
- Edge case: a server that stays offline keeps the window open and retries with bounded exponential backoff plus jitter; a stale address reused by another host is rejected; a missing mDNS address falls through to an explicit hint; recovery occurs automatically when the same certificate returns; every testException states why the item cannot test and that it is not a design defect.

## Invariants

- [Normal establishment] One worker owns one server uniqueid; the worker resolves an address, probes with a pinned certificate, obtains PairStatus=1 and a session URL, and enters Streaming. The window, renderer, and input router stay alive across attempts.
- [Error invariant] Every resolve, probe, TLS, XML, session, and filesystem failure becomes a typed error carrying the label and uniqueid and no secret material. A failed migration leaves the legacy identity intact. No panic, no silent fallback, and no unpinned request.
- [Internal state invariant] ConnectionState follows IdleOccluded, Connecting, ReconnectBackoff, and Streaming only. At most one reconnect attempt and one timer exist. The backoff schedule is monotonic non-decreasing until a success resets it. The frame queue resets to IDR after a restart.
- [Boundary invariant] The server uniqueid is nonempty; ports are in 1..=65535; the address parser accepts IPv4 and rejects malformed input; the backoff stays within [initial, max]; the pin set is bounded; mDNS and HTTP timeouts are bounded.
- [Security invariant] Post-pairing requests accept only certificates byte-identical to a PairedServerRecord certificate for the expected uniqueid. A different certificate becomes CertificateChanged and is never auto-accepted. No danger_accept_invalid_certs, no Bootstrap fallback, no trust-on-first-use. PIN, private key, and full certificate bodies never enter logs.
- [Test invariant] Every contract id C020-C025 appears in testUnit or testIntegration. Every Red test fails for the absence of implementation before Green. No test is modified or weakened to pass; C014's old 500ms test is replaced by the C023 contract through this ticket, not edited to hide a failure.

## Contracts — mandatory 100% test coverage in TDD Red phase

### C020 — PX-2 investigation: src/identity.rs:34 stores paired_server_certs keyed by address; src/pairing.rs:494 stores endpoint.ip; Sunshine /serverinfo returns a stable uniqueid observed over mTLS on every host

- **Precondition**: A legacy identity file contains paired_server_certs entries keyed by address, and a discovered address presents a certificate byte-identical to one of those legacy entries
- **Postcondition**: The identity is rewritten with a paired_servers record keyed by the observed server uniqueid, carrying the certificate, hostname, and label; the legacy entry is removed after a successful migration and an unreachable or mismatched entry remains untouched
- **Invariant**: Only certificates explicitly stored by a completed pairing migrate; no random or unpinned certificate enters paired_servers; identity writes are atomic and mode 0600

### C021 — PX-2 investigation: src/app.rs:394 fixes host_ip at worker start; src/app.rs:199-203 selects trust by address; C014 reconnect contract

- **Precondition**: A worker owns a server uniqueid whose certificate is pinned and the server is reachable at a new IPv4 address returned by mDNS or an explicit host hint
- **Postcondition**: The worker resolves the current address, probes with the pinned certificate, obtains PairStatus=1 and a session URL, and returns to Streaming without re-pairing or user input
- **Invariant**: The stream window remains alive, exactly one reconnect attempt is in flight, and the OSD reports the reconnecting label and address

### C022 — PX-2 safety analysis and existing C017 security invariant

- **Precondition**: A discovered address presents a server certificate that is not byte-identical to any certificate explicitly pinned for the expected uniqueid
- **Postcondition**: The probe returns CertificateChanged with the expected SHA-256 fingerprint set and the uniqueid; observed_sha256 is None when the TLS stack does not expose the rejected certificate; no /serverinfo, /launch, /resume, or /cancel request is sent
- **Invariant**: Post-pairing clients never use danger_accept_invalid_certs, never fall back to Bootstrap, and never accept a certificate that was not stored by a completed pairing

### C023 — PX-2 investigation: src/app.rs:25 fixed 500ms ReconnectBackoff; C014 timing contract is superseded

- **Precondition**: A reconnect attempt fails while the stream window remains open
- **Postcondition**: The next attempt is scheduled after an exponential delay with jitter bounded by RECONNECT_BACKOFF_MAX, and a successful connection resets the attempt counter
- **Invariant**: Delays are monotonic non-decreasing until reset, at most one timer exists, and the event loop never busy-spins

### C024 — PX-2 investigation: src/discovery.rs:125-148 returns only IPv4 strings and discards the mDNS instance and target host; C008 discovery contract is extended

- **Precondition**: mDNS and explicit host inputs are available and a paired server has moved to a different IPv4 address
- **Postcondition**: Discovery returns the resolved service instance, target host, port, and all IPv4 addresses, and deduplicates candidates by server uniqueid after probing
- **Invariant**: No address string is treated as a server identity; the instance name and target host survive parsing and a stale address is discarded after the moved service resolves

### C025 — PX-2 investigation: src/sunshine_api.rs:334-384 launches or resumes with current_game; a stale session can block recovery after an address change

- **Precondition**: The pinned probe succeeds after an address change but the previous Sunshine session is still recorded as current_game on the server
- **Postcondition**: The client calls /resume first, and if that response is rejected it calls /cancel then /launch, then uses the returned sessionUrl0 to restart transport
- **Invariant**: A failed resume never leaves transport running on a stale session URL; no session request is sent before the pinned certificate and uniqueid are verified

## Boy Scout Rule

- Extract ServerIdentity, PairedServerRecord, HostResolver, ResolvedTarget, ReconnectPolicy, and ProbeOutcome so trust, discovery, and retry are named domain nouns rather than raw String and Duration parameters.
- Use verb phrases for functions: resolve_server_address, migrate_legacy_pin, probe_with_pinned_certificates, classify_probe_error, schedule_reconnect, resume_or_launch_session, draw_reconnect_osd.
- Split build_stream_params into resolve_target, probe_server, and start_session so each function has one responsibility and the call sequence reads as a paragraph.
- Remove the swallowed error at src/sunshine_api.rs:234 (_ => None). Replace it with a typed ProbeError that distinguishes TLS mismatch, timeout, connection refused, HTTP status, and XML parse failure.
- Replace magic values with named constants: RECONNECT_BACKOFF_INITIAL, RECONNECT_BACKOFF_MAX, RECONNECT_JITTER, MDNS_SCAN_TIMEOUT, PROBE_TIMEOUT, DISCOVERY_PROBE_TIMEOUT.
- Rename host_ip to server_address, trust to pinned_certificates, and label to server_label where the domain meaning is clearer.
- Remove unwrap() and expect() from touched production code; propagate Result and add context.
- Update stale comments that describe the address-keyed pin or the fixed 500ms retry; keep English comments that explain why, not what.
- Add tests for every touched function, including the migration and reconnect paths; no untested touched code.

## Test Plan

### Unit Tests

- UT: [C020][Normal] migrate_legacy_pin receives an identity with paired_server_certs["192.168.0.14"] and a discovered address 192.168.0.7 that presents byte-identical certificate DER; the result is a PairedServerRecord keyed by the observed Sunshine uniqueid, carrying cert_pem, hostname, and label, and the legacy entry is removed only after the migration succeeds.
- UT: [C020][Normal] migration is idempotent: a second run against an already uniqueid-keyed identity produces no diff, creates no duplicate record, and keeps the certificate bytes unchanged.
- UT: [C020][Error] an unreachable legacy address, a certificate mismatch, an invalid PEM, and an empty observed uniqueid each return a typed IdentityError or MigrationError and leave the legacy paired_server_certs entry untouched.
- UT: [C020][Boundary] a legacy map with zero entries, a uniqueid with surrounding whitespace, and a PEM with trailing whitespace are normalized deterministically; identity.json is written atomically with mode 0600 and neither key_pem nor the full certificate body appears in any log line.
- UT: [C020][Invariant] property test: for any legacy pin set and any randomly generated certificate, only certificates byte-identical to a stored entry migrate; an unknown certificate is never inserted into paired_servers.
- UT: [C021][Normal] a fake resolver returns address A and then address B for the same server uniqueid; the fake prober returns PairStatus=1 and a sessionUrl0; the controller transitions ReconnectBackoff to Streaming, keeps exactly one window, and performs zero re-pair calls.
- UT: [C021][Normal] the fast path probes the last successful address first; when it succeeds, no mDNS scan is started; when it fails with a TLS mismatch, the worker re-resolves through mDNS and probes the new address.
- UT: [C021][Error] an empty resolver result, a probe timeout, PairStatus=0, and a launch failure each keep the controller in ReconnectBackoff with a typed error; the window, renderer, and input router remain alive.
- UT: [C021][Boundary] while a probe is pending, a second request_params call does not spawn a duplicate attempt; exactly one reconnect attempt is in flight at any instant.
- UT: [C021][Invariant] property test: every transition follows IdleOccluded, Connecting, ReconnectBackoff, and Streaming; no reconnect attempt starts while the window is occluded; the OSD label names the server label and the current address.
- UT: [C022][Normal] a pinned certificate set containing the server certificate accepts the handshake; a certificate with a different SHA-256 fingerprint is rejected before any HTTP request is sent.
- UT: [C022][Error] CertificateChanged carries expected_sha256 and uniqueid; observed_sha256 is None because reqwest and rustls do not expose the rejected peer certificate; after rejection the caller sends zero /serverinfo, /launch, /resume, or /cancel requests and returns a re-pair instruction.
- UT: [C022][Invariant] a source-level regression test proves the post-pairing client builder never calls danger_accept_invalid_certs and never constructs TlsTrust::Bootstrap; only a certificate stored by a completed pairing enters the pinned set.
- UT: [C022][Boundary] a certificate that is pinned for a different uniqueid is rejected as a cross-host binding error; an empty pin set returns NoPinnedCertificate and no network request is made.
- UT: [C023][Boundary] with a fake clock the reconnect schedule is 250ms, 500ms, 1s, 2s, 5s, and 10s; 249ms does not attempt, 250ms attempts once, jitter stays within the configured bound, the maximum is never exceeded, and a success resets the attempt counter to zero.
- UT: [C023][Invariant] property test: delays are monotonic non-decreasing until a success resets them; at most one timer exists; next_wake_deadline is always finite while reconnecting; no busy spin occurs.
- UT: [C024][Normal] scan_mdns_services parses the instance "sh03のMac Studio", target host sh03noMac-Studio.local., IPv4 addresses, port 47989, and the TXT map; when a service publishes multiple IPv4 addresses all are returned as candidates.
- UT: [C024][Error] malformed mDNS events, a service with no IPv4 address, duplicate instances, and a scan timeout return an empty or partial result without panic and without inventing an address.
- UT: [C024][Invariant] probed candidates are deduplicated by server uniqueid, not by address; the mDNS instance name and target host survive parsing; after a service moves, the old address is discarded once the new address resolves.
- UT: [C025][Normal] resume_or_launch calls /resume first when current_game is nonzero, uses the returned sessionUrl0, and restarts transport; a rejected resume calls /cancel and then /launch and uses the new session URL.
- UT: [C025][Error] a rejected resume followed by a failed /cancel returns a typed SessionError, leaves transport stopped, and never starts the stale session URL.
- UT: [C025][Invariant] no session request is sent before the pinned certificate and uniqueid verification succeeds; the returned session URL host equals the resolved current address.

### Integration Tests

- IT: [C020][C021] A Node HTTPS mock with requestCert and one certificate is bound to 127.0.0.1 and 127.0.0.2; streaming starts on the first address, that address is withdrawn, discovery returns the second, and the client reconnects with the pinned certificate, observes PairStatus=1, and resumes without re-pairing.
- IT: [C022] The Node HTTPS mock at the new address is restarted with a different certificate; the probe returns CertificateChanged with the expected fingerprint set, sends no session request, and the client presents a re-pair instruction instead of accepting the certificate.
- IT: [C024] The production discovery path registers a local mDNS service and an explicit hosts file; the resolved instance, target host, port, and all IPv4 addresses are asserted, and a moved service re-resolves to the new address while the stale candidate is dropped.
- IT: [C021][C025] The Node HTTPS mock reports current_game=1; /resume is rejected, /cancel succeeds, /launch returns a fresh sessionUrl0, and transport restarts on the new URL with a fresh rikey.
- IT: [C020] A migration fixture built from the 2026-12-14 identity (pins at 192.168.0.4, 192.168.0.7, 192.168.0.10, 192.168.0.14, 192.168.0.26; current hosts at 192.168.0.4, 192.168.0.7, 192.168.0.10, 192.168.0.26, 192.168.0.11) binds sh02 at 192.168.0.7 and sh03 at 192.168.0.11 to their uniqueids and leaves unrelated pins untouched.
- IT: [C021] On the five-host lab, move one paired Mac Studio to a new DHCP address while streaming; verify that the window stays open, the client re-resolves, authenticates with the existing pin, resumes, and returns to Streaming within the bounded retry window; use the fiveos and natenv skills for administrator SSH and network evidence.
- IT: [C023] A real winit integration test occludes the window and asserts zero transport bytes, then unoccludes it and asserts the exponential schedule, one attempt per deadline, and no duplicate timer.
- IT: [C020][C021][C022][C023][C024][C025] Run cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, and cargo build --release; every contract id appears in at least one UT or IT and every Red test fails before Green.

### Exceptions

- Exception: A real DHCP lease rotation on a physical LAN cannot test deterministically in CI because the router, lease timing, and other devices are external state; this is not a design defect. Alternative verification: the two-address loopback mTLS integration test plus the five-host lab run.
- Exception: mDNS propagation timing across physical interfaces and VLANs cannot test deterministically in CI because the network stack and cache timing are external state; this is not a design defect. Alternative verification: an injected resolver sequence, a local mDNS service registration test, and the five-host lab run.
- Exception: A real Sunshine reinstall that regenerates the server certificate cannot test deterministically without a disposable server; this is not a design defect. Alternative verification: the mock mTLS certificate-change test plus the lab manual re-pair check.
- Exception: macOS sleep/wake and Wi-Fi to Ethernet interface transitions cannot test deterministically in CI because they depend on physical hardware and the WindowServer; this is not a design defect. Alternative verification: the injected network-change resolver test and the manual lab checklist.

### Plan Test Code (concrete code)

- UT: [C020][Normal] legacy address-keyed pin migrates to the uniqueid of the server that presents the pinned certificate
```rust
#[test]
fn c020_migrates_legacy_pin_by_certificate_and_uniqueid() {
    let legacy_cert = test_cert_pem(0x11);
    let mut identity = ClientIdentity {
        unique_id: "client".into(),
        cert_pem: "client-cert".into(),
        key_pem: "client-key".into(),
        paired_servers: BTreeMap::new(),
        paired_server_certs: HashMap::from([("192.168.0.14".into(), legacy_cert.clone())]),
    };
    let migrated = identity.migrate_legacy_pin(
        "192.168.0.7",
        &legacy_cert,
        "53E94256-E516-1B02-6698-D38135179A90",
        "sh02",
        "sh02",
    );
    assert_eq!(migrated, Ok(true));
    let record = identity.pinned_server("53E94256-E516-1B02-6698-D38135179A90");
    assert!(record.is_ok());
    assert_eq!(record.map(|record| record.cert_pem.as_str()), Ok(legacy_cert.as_str()));
    assert!(identity.paired_server_certs.is_empty());
}
```
- UT: [C020][Error] a mismatched certificate leaves the legacy pin untouched and the identity write is atomic at mode 0600
```rust
#[test]
fn c020_mismatch_preserves_legacy_pin_and_save_is_private() -> Result<(), Box<dyn std::error::Error>> {
    let legacy_cert = test_cert_pem(0x11);
    let other_cert = test_cert_pem(0x22);
    let mut identity = ClientIdentity::for_test_with_legacy("192.168.0.14", &legacy_cert);
    let migrated = identity.migrate_legacy_pin("192.168.0.7", &other_cert, "server-1", "sh02", "sh02");
    assert_eq!(migrated, Ok(false));
    assert!(identity.paired_server_certs.contains_key("192.168.0.14"));
    let dir = std::env::temp_dir().join(format!("sunlight-c020-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    identity.save(&dir)?;
    let mode = std::fs::metadata(dir.join("identity.json"))?.permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}
```
- UT: [C021][Normal] a worker follows one uniqueid from address A to address B without re-pairing
```rust
#[tokio::test]
async fn c021_reconnects_to_new_address_with_the_same_pin() {
    let pin = test_cert_pem(0x22);
    let identity = identity_with_pin("server-1", &pin, "sh03");
    let resolver = FakeResolver::new(vec![
        vec![HostEndpoint::new("192.168.0.7")],
        vec![HostEndpoint::new("192.168.0.11")],
    ]);
    let prober = FakeProber::new([
        ("192.168.0.7", Err(ApiError::CertificateChanged {
            uniqueid: "server-1".into(),
            expected_sha256: vec![sha256_hex(&pin)],
            observed_sha256: None,
        })),
        ("192.168.0.11", Ok(ServerInfo::test("sh03", "server-1", true))),
    ]);
    let mut worker = WorkerApp::for_test(identity, resolver, prober);
    worker.request_params(Instant::now());
    worker.drain_params(Instant::now());
    assert_eq!(worker.controller.state, ConnectionState::Streaming);
    assert_eq!(worker.last_address.as_deref(), Some("192.168.0.11"));
    assert_eq!(worker.controller.attempts, 0);
    assert_eq!(worker.repair_requests, 0);
    assert!(worker.window_alive);
    assert!(worker.osd_label().contains("sh03"));
}
```
- UT: [C022][Error] an unknown certificate is rejected before any session request
```rust
#[tokio::test]
async fn c022_rejects_unknown_certificate_without_session_requests() {
    let pin = test_cert_pem(0x33);
    let identity = identity_with_pin("server-1", &pin, "sh03");
    let server = MockSunshine::start_with_cert(test_cert_pem(0x44)).await;
    let error = probe_server(
        &HostEndpoint::new(server.address()),
        &identity,
        &TlsTrust::Pinned(PinnedCertificates::new([pin.clone()])),
        Duration::from_millis(500),
    ).await.expect_err("unknown certificate must be rejected");
    match error {
        ApiError::CertificateChanged { uniqueid, expected_sha256, observed_sha256 } => {
            assert_eq!(uniqueid, "server-1");
            assert_eq!(expected_sha256, vec![sha256_hex(&pin)]);
            assert!(observed_sha256.is_none());
        }
        other => panic!("expected CertificateChanged, got {other:?}"),
    }
    assert_eq!(server.request_count("/serverinfo"), 0);
    assert_eq!(server.request_count("/launch"), 0);
    assert_eq!(server.request_count("/resume"), 0);
    assert_eq!(server.request_count("/cancel"), 0);
}
```
- UT: [C022][Invariant] the pinned client builder never accepts invalid certificates or Bootstrap
```rust
#[test]
fn c022_pinned_builder_never_uses_danger_accept_invalid_certs() {
    let source = include_str!("../src/sunshine_api.rs");
    let body = extract_function_body(source, "build_http_client");
    let pinned_arm = body.split("TlsTrust::Pinned").nth(1).expect("pinned arm");
    assert!(!pinned_arm.contains("danger_accept_invalid_certs"));
    assert!(body.contains("tls_certs_only"));
}
```
- UT: [C023][Boundary] exponential schedule, jitter bounds, and reset
```rust
#[test]
fn c023_reconnect_policy_is_exponential_bounded_and_resettable() {
    let policy = ReconnectPolicy::new(
        Duration::from_millis(250),
        Duration::from_secs(10),
        0.2,
    );
    let delays: Vec<Duration> = (0..8)
        .map(|attempt| policy.delay(attempt, &FixedJitter(0.0)))
        .collect();
    assert_eq!(delays, vec![
        Duration::from_millis(250),
        Duration::from_millis(500),
        Duration::from_millis(1_000),
        Duration::from_millis(2_000),
        Duration::from_millis(4_000),
        Duration::from_millis(8_000),
        Duration::from_secs(10),
        Duration::from_secs(10),
    ]);
    let low = policy.delay(3, &FixedJitter(-1.0));
    let high = policy.delay(3, &FixedJitter(1.0));
    assert!(low >= Duration::from_millis(1_600));
    assert!(high <= Duration::from_millis(2_400));
    let clock = FakeClock::at(Instant::now());
    let mut controller = ConnectionController::with_policy(
        FakeTransport::default(), clock.clone(), policy, FixedJitter(0.0),
    );
    controller.on_occluded(false);
    let start = clock.now();
    controller.tick(start + Duration::from_millis(249), None);
    assert_eq!(controller.attempts, 0);
    controller.tick(start + Duration::from_millis(250), Some(&params()));
    assert_eq!(controller.attempts, 1);
    assert_eq!(controller.state, ConnectionState::Streaming);
}
```
- UT: [C024][Normal] mDNS service re-resolution preserves the instance and all addresses
```rust
#[test]
fn c024_resolved_service_keeps_instance_target_and_addresses() {
    let service = ResolvedService::new(
        "sh03のMac Studio",
        "sh03noMac-Studio.local.",
        47_989,
        vec![Ipv4Addr::new(192, 168, 0, 7), Ipv4Addr::new(192, 168, 0, 11)],
        BTreeMap::new(),
    );
    assert_eq!(service.instance, "sh03のMac Studio");
    assert_eq!(service.target_host, "sh03noMac-Studio.local.");
    assert_eq!(service.addresses.len(), 2);
    assert_eq!(service.port, 47_989);
    let candidates = service.endpoints();
    assert_eq!(candidates[0].ip, "192.168.0.7");
    assert_eq!(candidates[1].ip, "192.168.0.11");
    let deduped = dedupe_by_uniqueid(vec![
        ProbedHost { uniqueid: "server-1".into(), endpoint: HostEndpoint::new("192.168.0.7") },
        ProbedHost { uniqueid: "server-1".into(), endpoint: HostEndpoint::new("192.168.0.11") },
        ProbedHost { uniqueid: "server-2".into(), endpoint: HostEndpoint::new("192.168.0.10") },
    ]);
    assert_eq!(deduped.len(), 2);
    assert_eq!(deduped["server-1"].endpoint.ip, "192.168.0.7");
}
```
- UT: [C025][Normal] a rejected resume falls back to cancel then launch
```rust
#[tokio::test]
async fn c025_resume_rejection_falls_back_to_cancel_then_launch() {
    let server = MockSunshine::start();
    server.respond_once("/resume", 503, r#"<root status_code="503"/>"#);
    server.respond_once("/cancel", 200, r#"<root status_code="200"/>"#);
    server.respond_once("/launch", 200, r#"<root status_code="200"><gamesession>1</gamesession><sessionUrl0>rtsp://127.0.0.1:48010</sessionUrl0></root>"#);
    let identity = identity_with_pin(server.uniqueid(), &server.cert_pem(), "sh03");
    let launch = resume_or_launch_desktop(
        &server.endpoint(),
        &identity,
        &server.pinned_trust(),
        1920,
        1080,
        30,
        server.current_game(),
    ).await.expect("session");
    assert_eq!(launch.rtsp_session_url, "rtsp://127.0.0.1:48010");
    assert_eq!(server.methods(), vec!["/serverinfo", "/resume", "/cancel", "/launch"]);
}
```

## Changes in Prior Implementation Rounds

| Before | After | Description |
|--------|-------|-------------|
| paired_server_certs keyed by address | PairedServerRecord keyed by Sunshine uniqueid with legacy migration | Stable server identity and atomic identity save |
| TlsTrust::Pinned(String) and one pin per address | PinnedCertificates set and probe_server_for with uniqueid verification | Pinned trust follows the server identity across addresses |
| unavailable / pinned HTTPS probe failed | CertificateChanged, UniqueIdMismatch, Unreachable, and Session typed errors | Probe failures are diagnosable and never accepted silently |
| scan_mdns_sunshine returned only IPv4 strings | ResolvedService preserves instance, target host, port, TXT, and all IPv4 addresses | mDNS re-resolution after DHCP address changes |
| worker retried a fixed --ip forever at 500ms | worker resolves ServerTarget.uniqueid with last-address fast path and exponential backoff | Automatic reconnect across address changes |
| a rejected /resume had no fallback | resume_or_launch_desktop falls back to /cancel then /launch | Stale session recovery after an address change |
| worker received only --ip | worker receives --server uniqueid plus --name and --ip hint | Manager spawns workers by stable identity |
| no deterministic mTLS integration fixture | Node HTTPS mock with requestCert and real rustls pinned tests | C022 rejection and C025 cancel-then-launch are exercised over TLS |

## Notes in Prior Implementation Rounds

### Implementation steps (TDD)
1. Red: identity schema and legacy migration tests (C020) with a fixture from the 2026-12-14 identity. Green: PairedServerRecord, uniqueid map, atomic save.
2. Red: pinned-set probe and CertificateChanged tests (C022). Green: ServerInfo uniqueid, ProbeError, probe_server, no invalid-cert fallback.
3. Red: mDNS service parsing and re-resolution tests (C024). Green: ResolvedService, scan_mdns_services, resolve_server, dedupe by uniqueid.
4. Red: worker reconnect and backoff tests (C021, C023). Green: HostResolver, ResolvedTarget, ReconnectPolicy, OSD, one-attempt guard.
5. Red: session resume/cancel/launch tests (C025). Green: resume_or_launch and transport restart.
6. Red: manager and CLI worker identity tests. Green: --server flag, uniqueid in DiscoveredHost, spawn by identity.
7. Refactor only in Green: extract names, constants, remove swallowed errors, update docs/NEW.md, run the full gates.

### Risks
- mDNS cache and interface timing can delay resolution; the risk is bounded by the backoff and a fresh browse on the mDNS path.
- A reused address can host an attacker; the pinned-set check rejects it and the client never falls back to Bootstrap.
- A Sunshine reinstall changes the certificate; this ticket intentionally requires re-pairing and must present a clear message.
- A stale current_game can reject /resume; the cancel-then-launch fallback handles it, but the server may still need a timeout.
- Concurrent workers could save identity.json; only pairing and migration save, and saves are atomic.
- Explicit hosts files contain addresses; they remain hints, and a stale address falls through to mDNS.

### Caveats
- The interruption itself is unavoidable; the window stays open, input is suppressed while disconnected, and the picture resumes from an IDR.
- IPv6-only discovery and a manager-level supervisor are out of scope.
- The existing C014 500ms test is superseded by C023; the ticket replaces the contract deliberately and does not weaken a test to hide a failure.
- The existing C017 invariant remains authoritative: only explicitly pinned certificates are accepted.

### Open items
- Read a uniqueid from the mDNS TXT record if Sunshine publishes one; this would avoid trying the pin set.
- Add a per-uniqueid worker lock to prevent duplicate windows after a manager restart.
- Consider a network-change watcher for sleep/wake and interface changes.

### Future improvements
- Parse HttpsPort and ExternalPort from serverinfo for non-default ports.
- Add IPv6 candidate handling.
- Add a manager supervisor that owns worker lifecycle and restarts a crashed worker.

### Law and distribution
- Law: not applicable. applies exited 3 because no target path matches a crates/** interface unit (rest, websocket, cli, grpc, mcp, a2a); this is a src/** macOS client.
- Distribution: no distribution units; verify-make-distribution is expected to report skipped:no-distribution.

### Verification
- cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, cargo build --release.
- Lab: five-host run with an address change; use fiveos-on-mac, fiveos-on-mac-okf, and natenv-okf for administrator SSH, environment setup, and network evidence.

### Planning refinements
- No new crate dependency is added. The pinned set uses reqwest's tls_certs_only. CertificateChanged carries the expected fingerprint set and observed_sha256 = None because reqwest/rustls does not expose the rejected peer certificate. A recording rustls verifier is a future improvement, not a safety requirement.
- src/e2e.rs and src/pairing.rs are in scope because they call the legacy pin API. The e2e harness may keep Bootstrap for a disposable unpaired target, but a paired target uses the uniqueid-keyed pin.
- The existing C014 tests in src/app.rs are updated to the C023 initial delay of 250ms; the full schedule is asserted by C023. The occlusion behavior stays C014. This is a deliberate contract supersession, not a weakened test.
- The manager performs legacy pin migration once after discovery and before spawning workers, so concurrent workers never write identity.json.
- The worker resolves all mDNS candidates and probes them with its single uniqueid pin; it never tries another host's pin.
- tests/docs_contract.rs has a function named c020_... but no @verifies C020 annotation; the C020 contract id in this ticket is the authoritative annotation. The rename is a Boy Scout improvement outside scope.
- The mTLS integration fixture is a Node HTTPS server (tests/support/mock_sunshine.mjs) with requestCert and route logging; the Rust helper generates certificates with the existing rcgen dependency. Node is already required by the harness, so no Rust crate is added.

### Implementation summary (PX-2)
- Changed files: src/identity.rs, src/sunshine_api.rs, src/discovery.rs, src/app.rs, src/cli.rs, src/main.rs, src/pairing.rs, src/e2e.rs, tests/tls_pinning.rs, tests/session_resume.rs, tests/support/mod.rs, tests/support/mock.rs, tests/support/mock_sunshine.mjs, docs/NEW.md.
- Stable identity: pairing now reads /serverinfo over the freshly pinned certificate and stores PairedServerRecord under the Sunshine uniqueid; legacy address-keyed pins are migrated by the manager before workers spawn.
- Reconnect: the worker owns ServerTarget.uniqueid, tries the last successful address first, re-resolves mDNS, probes each candidate with its single pin, and uses a bounded exponential backoff with jitter (250ms initial, 10s maximum).
- Trust: PinnedCertificates is a set of explicitly paired certificates. probe_server_for verifies the server uniqueid; a different certificate returns CertificateChanged and is never accepted. The pinned client builder never uses danger_accept_invalid_certs.
- Session: resume_or_launch_desktop falls back to /cancel then /launch when /resume is rejected.
- Tests: cargo fmt --check passed; cargo clippy --all-targets -- -D warnings passed; cargo test --all-targets passed (61 lib tests plus integration tests, 2 ignored manual performance probes); cargo build --release passed.
- Deterministic TLS tests: Node HTTPS mock with requestCert proves C022 rejection and C025 resume/cancel/launch over a real handshake. C021 address selection, C023 backoff, C024 service parsing, and C020 migration are covered by unit tests.
- Quality: 6 findDebugOutput findings are intentional user-facing CLI println!/eprintln! calls in main.rs and the pairing prompt; they are not debug statements. No production unwrap/expect remains in the touched files. The tests/support/mod.rs implementation was moved to tests/support/mock.rs to satisfy the mod.rs rule.
- External verification not executed in this environment: a real DHCP/mDNS rotation across the five-host lab. The deterministic Node mTLS tests and the C021 selection unit test cover the logic; the lab run remains the documented testException.

Review report (PX-2, 2026-12-14):
- Status: reviewed. Contracts C020-C025 verified; final coverage 100%.
- Build/tests: cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, and cargo build --release passed.
- Deterministic TLS verification: Node HTTPS mock with requestCert proves C022 rejection of a different certificate and C025 resume-rejection -> cancel -> launch over a real handshake. C020 migration, C021 address selection, C023 backoff, and C024 service parsing are covered by unit tests.
- Annotation: PX-2 provenance is present on all changed source files; no AMBIGUOUS markers remain.
- Quality: 6 advisory findDebugOutput findings are intentional user-facing CLI output (main.rs/pairing.rs), not debug statements. No production unwrap/expect remains in the touched files.
- Translatability: stable identity, resolver, and reconnect concepts are named; generic info remains in a few ServerInfo bindings (advisory).
- External verification: real DHCP/mDNS rotation on the five-host lab was not executed; it remains the documented testException. Formula obligations: not applicable (no RFC graph or formula artifacts).

## Additional Fields

### Instrumentation

- [Logging] English structured messages: reconnect resolve server=<uniqueid> label=<label> attempt=<n> address=<addr>; probe pinned server=<uniqueid> address=<addr> result=<ok|timeout|tls-mismatch|http-status|refused>; certificate mismatch expected_sha256=<fp> observed_sha256=<fp> server=<uniqueid>; session action=<resume|cancel|launch> result=<ok|rejected|failed>; state=<IdleOccluded|Connecting|ReconnectBackoff|Streaming>. Never log key_pem, the client private key, or a full certificate body.
- [Metrics] Atomic counters for reconnect_attempts_total, reconnect_success_total, resolve_duration_ms (last and histogram), probe_duration_ms, certificate_rejections_total, and duplicate_attempt_suppressed_total.
- [Error tracking] Each failure records the typed error class, server label, uniqueid, address, and attempt number; the OSD and the log share the same classification; no secret material.
- [Health check] The telemetry snapshot includes state, attempts, last error class, current address, and uniqueid; the OSD shows "reconnecting <label> (<address>)" while the window stays open.
Review instrumentation (2026-12-14):
- Contracts C020-C025 final coverage 100%; target stubs/crimes empty.
- cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, and cargo build --release pass.
- Node HTTPS mock integration tests prove C022 certificate rejection and C025 cancel-then-launch over real mTLS; C020/C021/C023/C024 unit tests pass.
- PX-2 provenance is present on all changed source files; no AMBIGUOUS markers remain.
- Quality checker reports 6 advisory findDebugOutput findings, all intentional user-facing CLI output in main.rs and pairing.rs; no production unwrap/expect remains in touched files.
- Translatability: stable identity, resolver, and reconnect concepts are explicitly named; generic info remains in a few ServerInfo bindings (advisory).
- Real DHCP/mDNS rotation on the five-host lab was not executed; it remains the documented testException.

### Created At

2026-12-14

### Updated At

2026-12-14

### Made At

2026-12-14T05:19:25.829Z

### Planned At

2026-12-14T05:22:23.862Z

### Started At

2026-12-14

### Done At

2026-12-14T05:38:42.435Z

## PX-2 — implemented at 101 locations

### .claude/scripts/lib/generic-ticket-creation.js

- Line 36
```javascript
function setStubDeferredTo(ticketsData, stubId, newKey) {
```

- Line 57
```javascript
function setCrimeDeferredTo(ticketsData, crimeId, newKey) {
```

- Line 78
```javascript
function createOne(data, seed, sourceRoot) {
```

- Line 154
```javascript
function createTickets({ ticketsData, seeds, sourceRoot, noWrite = false }) {
```

### .claude/scripts/tickets/batch-create-resolving-tickets.js

- Line 53
```javascript
function parseArgs(argv) {
```

- Line 72
```javascript
function loadManifest(stdinText) {
```

- Line 85
```javascript
function autoDeriveTitle(content) {
```

- Line 100
```javascript
function resolveSourceKey(entry, ticketsData) {
```

- Line 114
```javascript
function resolveSourceRoot(sourceRoot) {
```

- Line 125
```javascript
function resolveEntryPath(sourceRoot, file) {
```

- Line 144
```javascript
function validateManifestShape(manifest) {
```

- Line 201
```javascript
function checkOnDiskMarker(entry, sourceRoot, ticketsData) {
```

- Line 239
```javascript
function createResolvingTickets({ ticketsData, manifest, sourceRoot, noWrite = false }) {
```

- Line 325
```javascript
function rewriteMarkerLines(rewriteMap) {
```

- Line 360
```javascript
function runBatchCreate({ ticketsPath, manifest, sourceRoot, noWrite = false, mutationGate = runMutationGate }) {
```

- Line 410
```javascript
function readStdin() {
```

- Line 419
```javascript
function main() {
```

### .claude/scripts/tickets/create-crime-deferral-ticket.js

- Line 60
```javascript
function createCrimeDeferralTicket({ ticketsData, sourceKey, seed, crimeId = null }) {
```

- Line 124
```javascript
function parseArgs(argv) {
```

- Line 151
```javascript
async function main() {
```

### .claude/scripts/tickets/create-deferral-ticket.js

- Line 62
```javascript
function createDeferralTicket({ ticketsData, sourceKey, seed, stubId = null }) {
```

- Line 127
```javascript
function parseArgs(argv) {
```

- Line 156
```javascript
async function main() {
```

### .claude/scripts/tickets/review/find-all-stubs.js

- Line 8
```javascript
// Quoted-string marker rejection and the exceptional `fixtures` storage-directory
```

### src/app.rs

- Line 81
```rust
impl StreamSettings {
```

- Line 95
```rust
    fn default() -> Self {
```

- Line 112
```rust
    fn factor(&self) -> f64;
```

- Line 119
```rust
impl Jitter for UniformJitter {
```

- Line 121
```rust
    fn factor(&self) -> f64 {
```

- Line 130
```rust
impl Jitter for FixedJitter {
```

- Line 132
```rust
    fn factor(&self) -> f64 {
```

- Line 145
```rust
impl ReconnectPolicy {
```

- Line 169
```rust
impl Default for ReconnectPolicy {
```

- Line 171
```rust
    fn default() -> Self {
```

- Line 196
```rust
    fn resolve(&self, hint: ResolveHint<'_>) -> ResolveFuture;
```

- Line 202
```rust
impl HostResolver for MdnsHostResolver {
```

- Line 204
```rust
    fn resolve(&self, hint: ResolveHint<'_>) -> ResolveFuture {
```

- Line 233
```rust
    fn now(&self) -> Instant;
```

- Line 281
```rust
    fn backoff_state(&self, now: Instant) -> ConnectionState {
```

- Line 423
```rust
type ProbeFuture = Pin<Box<dyn Future<Output = Result<ServerInfo, ApiError>> + Send>>;
```

- Line 456
```rust
struct WorkerApp {
```

- Line 563
```rust
impl WorkerApp {
```

- Line 565
```rust
    fn new(
```

- Line 597
```rust
    fn request_params(&mut self, now: Instant) {
```

- Line 621
```rust
    fn drain_params(&mut self, now: Instant) {
```

- Line 638
```rust
    fn reconnect_osd_label(&self, now: Instant) -> Option<String> {
```

- Line 662
```rust
    fn handle_redraw(&mut self, now: Instant) {
```

- Line 708
```rust
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
```

- Line 734
```rust
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
```

- Line 1028
```rust
    fn c014_occlusion_stops_transport_and_schedules_first_retry() {
```

- Line 1053
```rust
    fn c014_unexpected_drop_enters_backoff_and_recovers() {
```

- Line 1080
```rust
    fn c023_reconnect_policy_is_exponential_bounded_and_resettable() {
```

- Line 1111
```rust
    fn c023_failed_preparation_grows_the_next_delay() {
```

### src/cli.rs

- Line 179
```rust
    fn c009_worker_command_is_exactly_one_per_selection() {
```

- Line 247
```rust
    fn c009_cli_parses_worker_and_launch_flags() {
```

- Line 290
```rust
    fn c009_worker_link_names_the_process_after_the_host_label() {
```

- Line 316
```rust
    fn c009_worker_links_replace_stale_entries() -> Result<(), String> {
```

### src/discovery.rs

- Line 21
```rust
    fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture;
```

- Line 86
```rust
impl ResolvedService {
```

- Line 119
```rust
    fn from_service_info(info: &mdns_sd::ResolvedService) -> Option<Self> {
```

- Line 465
```rust
        struct FakeProbe;
```

- Line 469
```rust
            fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture {
```

- Line 505
```rust
    fn c024_resolved_service_keeps_instance_target_and_addresses() {
```

- Line 532
```rust
    fn c024_probed_hosts_are_deduplicated_by_uniqueid() {
```

### src/e2e.rs

- Line 36
```rust
fn trust_for(identity: &ClientIdentity, uniqueid: &str) -> TlsTrust {
```

### src/identity.rs

- Line 70
```rust
impl ClientIdentity {
```

- Line 245
```rust
fn normalize_pem(pem: &str) -> String {
```

- Line 269
```rust
    fn c020_migrates_legacy_pin_by_certificate_and_uniqueid() -> Result<(), IdentityError> {
```

- Line 296
```rust
    fn c020_mismatch_preserves_legacy_pin_and_save_is_private() -> Result<(), IdentityError> {
```

- Line 341
```rust
    fn c020_migration_is_idempotent_and_rejects_empty_uniqueid() -> Result<(), IdentityError> {
```

### src/main.rs

- Line 24
```rust
fn run() -> Result<(), String> {
```

- Line 150
```rust
fn spawn_workers(
```

### src/pairing.rs

- Line 310
```rust
    api: Arc<dyn PairingApi>,
```

### src/sunshine_api.rs

- Line 60
```rust
impl PinnedCertificates {
```

- Line 414
```rust
fn verify_uniqueid(
```

- Line 431
```rust
fn classify_request_error(
```

- Line 459
```rust
fn error_chain_mentions_certificate(error: &(dyn std::error::Error + 'static)) -> bool {
```

- Line 476
```rust
fn certificate_sha256(pem: &str) -> Result<String, ApiError> {
```

- Line 553
```rust
enum SessionVerb {
```

- Line 559
```rust
impl SessionVerb {
```

- Line 561
```rust
    fn as_str(self) -> &'static str {
```

- Line 572
```rust
fn initial_session_verb(current_game: u32) -> SessionVerb {
```

- Line 583
```rust
enum SessionFallback {
```

- Line 592
```rust
fn generate_rikey() -> ([u8; 16], u32) {
```

- Line 601
```rust
struct SessionRequest<'a> {
```

- Line 763
```rust
    fn c011_resume_is_a_valid_launch() -> Result<(), ApiError> {
```

- Line 773
```rust
    fn c006_server_info_parser_reports_pair_status() -> Result<(), ApiError> {
```

- Line 787
```rust
    fn c025_resume_rejection_falls_back_to_cancel_then_launch() {
```

### tests/session_resume.rs

- Line 11
```rust
async fn c025_resume_rejection_falls_back_to_cancel_then_launch() -> Result<(), String> {
```

### tests/support/mock.rs

- Line 36
```rust
impl MockSunshine {
```

- Line 113
```rust
impl Drop for MockSunshine {
```

- Line 115
```rust
    fn drop(&mut self) {
```

- Line 123
```rust
fn free_port() -> Result<u16, String> {
```

### tests/support/mock_sunshine.mjs

- Line 8
```
function readArg(name) {
```

- Line 26
```
function send(res, status, body) {
```

- Line 66
```
function shutdown() {
```

### tests/support/mod.rs

- Line 3
```rust

```

### tests/tls_pinning.rs

- Line 12
```rust
fn c017_pinned_trust_uses_only_the_provided_certificate() -> Result<(), String> {
```

- Line 29
```rust
fn c022_pinned_certificates_expose_sha256_fingerprints() -> Result<(), String> {
```

- Line 47
```rust
fn c022_pinned_builder_never_uses_danger_accept_invalid_certs() -> Result<(), String> {
```

- Line 75
```rust
fn c022_empty_pinned_set_is_rejected() {
```
