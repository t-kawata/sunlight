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

# Target ticket is PX-1: Implement corrected Sunlight multi-Space Mac client and headless Sunshine installer with comprehensive contract-covered tests

**Ticket Key**: PX-1 · **Phase**: -1

**RFC Source**: `docs/NEW.md`

---

## Background

### Goal
Deliver a correct, buildable, and test-proven implementation of the Sunlight multi-Space Mac client and headless Sunshine installer described by docs/NEW.md, with every audited blocker fixed and every contract covered by executable UT or IT.

### Purpose
Let one MacBook Pro control several headless Apple Silicon Mac Studios through native macOS fullscreen Spaces, a Moonlight-compatible video and input pipeline, and a zero-dongle virtual display, while a swiped-away Space stops transport traffic.

### Motivation
The design is valuable only if it can be built and proved. The prior audit found three compile blockers, a headless pairing deadlock, an incorrect Sunshine API field, corrupted URLs, false-positive E2E checks, and contract tests that did not exist. This ticket converts the design into a normative, contract-complete implementation instruction.

### Constraints
- Apple Silicon macOS 14 or newer on both client and target.
- Sunshine 2026 on the target; moonlight-common-c at commit b4ee1ce for the client protocol.
- Permissive licenses only: BSD-3-Clause, MIT, Apache-2.0, Zlib; no GPL runtime dependency.
- LoginWindow screen capture, real Space swipe, and Accessibility are physical macOS gates; they must be explicit, never simulated as green.
- The implementation must follow TDD Red-Green-Refactor and the project stub marker law.

## Scope

- [Cargo.toml] modify: replace font8x8 0.1.0 with 0.3.1, add log and env_logger, keep the audited crate versions and rustls feature set; before: render.rs cannot compile against BASIC_FONTS; after: the dependency graph resolves and the crate compiles.
- [build.rs] modify: build moonlight-common-c and enet with cmake, link the exact static library directories, generate Limelight bindings with bindgen, and fail with an actionable error when a link input is missing; before: link paths and target selection were unproven; after: the build derives every path from OUT_DIR and is tested by cargo check.
- [src/identity.rs] modify: persist the P-256 identity, combined PEM, unique id, and pinned server certificate map with mode 0600; add certificate pinning helpers; before: paired_server_certs was never used; after: post-pairing clients trust only the pinned certificate.
- [src/sunshine_api.rs] modify: strict HTTP and XML validation, parse the id field for pending pairings, add a post-pairing pinned TLS client, and keep the pre-pairing self-signed bootstrap explicit; before: danger_accept_invalid_certs applied to every request and pair responses used pairing_id; after: distinct bootstrap and pinned clients with typed errors.
- [src/pairing.rs] modify: parse GET /api/pin entries by id, spawn the PIN POST concurrently with phases 2 through 5, retain the five-phase crypto checks, and support interactive and headless modes; before: GET parsing failed and the POST deadlocked the phase chain; after: headless pairing completes and the POST result is joined at the end.
- [src/discovery.rs] modify: inject a probe adapter so the production probe is testable against a local mock, fix the corrupted localhost URL, and keep merge, dedup, label precedence, and concurrent probing; before: the test bypassed the production function and the URL was invalid; after: the production path is covered by UT and IT.
- [src/transport.rs] modify: replace LatestFrameSlot with an ordered bounded frame queue, preserve IDR recovery, keep atomic rx counters, and test FIFO order and backpressure; before: overwriting P-frames corrupted H.264 decoding; after: every delivered frame is in order and overflow is explicit.
- [src/input.rs] modify: complete the Win32 VK table, set MODIFIER_EXTENDED for right-side and extended keys, keep HiDPI normalization, and test 16ms scroll coalescing with single-shot and trailing events; before: partial table and no extended state; after: full mapping and zero dropped scroll.
- [src/app.rs] modify: fix the E0502 closure borrow by capturing cloned fields, move HTTP and launch work off the event loop, drive reconnect with a fake-clock-testable timer, and keep the OSD and state machine; before: compile error and blocking 2s/10s calls defeated 500ms retry; after: the event loop stays responsive and 500ms is proven.
- [src/render.rs] modify: use font8x8 0.3.1 BASIC_FONTS, keep the BT.601 limited-range conversion, add bounds checks, and retain golden H.264 and OSD tests; before: the old font API did not compile; after: decode and OSD are proven by golden pixels.
- [src/macos_window.rs] modify: introduce a testable AppKit adapter, set FullScreenPrimary, call toggleFullScreen once, and never use Borderless; before: no test and the call sequence was unproven; after: a fake adapter verifies the call sequence and the E2E verifies a real Space.
- [src/e2e.rs] modify: drive the real pairing, launch, transport, decode, input, occlusion, and restart checks; assert received bytes and decoded frames rather than booleans; before: synthetic occlusion and a fresh-process restart were treated as recovery; after: the same controller survives a Sunshine restart and the tests assert behavior.
- [install-sunshine.sh] modify: restore the literal Apple DOCTYPE, add plutil validation before bootstrap, keep C-01 through C-04, add an ordering wait between the virtual display and Sunshine, and make every sub-command testable without root; before: plutil failed and LoginWindow bootstrap was unproven; after: lint and Aqua bootstrap pass and C-03b remains an explicit hardware gate.
- [tests/e2e_target.m] modify: subclass NSWindow so canBecomeKeyWindow and canBecomeMainWindow return YES, keep the magenta and cyan pattern, and log MOUSE_DOWN, SCROLL, and KEY_DOWN; before: the borderless window could not become key; after: key events reach the target.
- [tests/run_e2e.sh] modify: fix all Markdown-corrupted URLs, add curl timeouts, assert DISPLAY_ID and output_name, run the full input and occlusion checks, and kill and restart Sunshine under the same controller; before: curl and restart checks were false-green; after: six behavioral assertions pass or the script fails.
- [tests/test_installer_logic.sh] modify: add plist lint, permission, idempotency, DOCTYPE, C-04, and URL-integrity checks; before: only three installer cases were tested; after: the installer contract matrix is executable without root.
- [tests/*.rs] add: pairing mock, discovery probe, transport queue, input mapping, app state, render golden, TLS pinning, build contract, fullscreen adapter, and documentation link tests; before: the contract table named tests that did not exist; after: every contract id appears in an executable UT or IT.
- [docs/NEW.md and README.md] modify: replace the corrupted URLs and API field, align the code examples with the corrected design, and add the contract matrix and hardware gates; before: the document was not a valid implementation instruction; after: it is a valid design reference and the ticket is the normative execution spec.
- Out of scope: Windows, Linux, Intel Macs, HDR, HEVC, AV1, audio playback, gamepad support, and MDM profile authoring; these are separate tickets or future phases and are not required to prove the macOS baseline.
- Out of scope: a claim of zero network bytes outside the transport counters; C-11 measures transport rx bytes only, and OS-level traffic is outside the contract.
- Affected area: macOS TCC and LoginWindow behavior; security and operator procedure; response is the C-03b hardware gate and MDM or Auto-Login fallback.
- Affected area: Sunshine 2026 API compatibility; external contract; response is the typed API layer, the id-field regression test, and the concurrent POST test.
- Affected area: macOS virtual display capture; performance and correctness; response is the single-Mac E2E and the explicit hardware exception.

## Implementation Target Files

- `Cargo.toml`
- `build.rs`
- `src/main.rs`
- `src/cli.rs`
- `src/identity.rs`
- `src/sunshine_api.rs`
- `src/pairing.rs`
- `src/discovery.rs`
- `src/transport.rs`
- `src/limelight_ffi.rs`
- `src/render.rs`
- `src/input.rs`
- `src/macos_window.rs`
- `src/app.rs`
- `src/e2e.rs`
- `src/telemetry.rs`
- `src/installer_contract.rs`
- `install-sunshine.sh`
- `installer/macstudio-vdisplay.m`
- `installer/com.macstudio.vdisplay.plist`
- `installer/com.lizardbyte.sunshine.plist`
- `hosts.example.json`
- `tests/e2e_target.m`
- `tests/run_e2e.sh`
- `tests/test_installer_logic.sh`
- `tests/test_no_markdown_corruption.sh`
- `tests/build_contract.rs`
- `tests/installer_contract.rs`
- `tests/pairing_mock.rs`
- `tests/discovery_probe.rs`
- `tests/transport_queue.rs`
- `tests/input_mapping.rs`
- `tests/app_state.rs`
- `tests/app_occlusion.rs`
- `tests/render_golden.rs`
- `tests/tls_pinning.rs`
- `tests/fullscreen_adapter.rs`
- `README.md`
- `docs/NEW.md`

## Investigation

Source and evidence gathered for this ticket:

- Repository state: the repository contains docs/NEW.md, docs/OLD.md, the conver harness, and no Cargo crate or implementation. The ticket must create the whole target tree.
- docs/NEW.md is the design source. The audit of that document found the following concrete defects:
  - font8x8 0.1.0 has BASIC but not BASIC_FONTS or UnicodeFonts, so docs/NEW.md rendering code does not compile. Verified against the published crate source.
  - aes 0.9.4 does not implement From for a mutable slice to a fixed block, so chunk.into() in AES-ECB encrypt and decrypt fails with E0277 under cargo check.
  - The app event-loop closure borrows self immutably while controller.tick needs a mutable borrow, producing E0502 under rustc.
  - Sunshine getPendingPairings returns pairings entries with an id field, while the design deserializes pairing_id. The mismatch makes the pairing id unreachable.
  - Sunshine savePin holds the POST response until phases 2 through 5 complete. Awaiting that POST before phase 2 deadlocks the headless pairing flow.
  - Seven Markdown autolinks corrupted code: the submodule URL, two plist DOCTYPE literals, one discovery test URL, and three run_e2e curl URLs. plutil -lint fails on the extracted plist with unexpected character bracket.
  - The e2e_target window is borderless; AppKit does not make a borderless window key by default, so KEY_DOWN cannot be delivered.
  - run_e2e restarts Sunshine and starts a fresh client process; it does not exercise the same ConnectionController automatic recovery.
  - build_stream_params blocks the winit event loop on HTTP with 2s and 10s timeouts, so the 500ms reconnect contract is not met.
  - LatestFrameSlot overwrites unread P-frames, which breaks H.264 inter-frame decoding until the next IDR.
  - The contract table names pairing mock HTTP, macos_window, transport, and full C-06 and C-10 tests that do not exist in the design.
  - The design uses danger_accept_invalid_certs on every request and never uses the pinned server certificate map.

- External compatibility verified: all declared crate versions exist on crates.io; reqwest 0.13.5 has the rustls feature and Identity::from_pem; p256 0.14.0 implements Signer for DER signatures; rand 0.10.4 exposes RngExt; openh264 0.9.8 exposes Decoder::decode and YUVSource; rcgen KeyPair implements SigningKey; softbuffer accepts Rc window handles; winit 0.30.13 emits Occluded on macOS; moonlight-common-c commit b4ee1ce exists and the LiStartConnection, LiSendKeyboardEvent, decoder callback, and audio callback signatures match the design; audio callbacks are optional and receive placeholders.
- Sunshine compatibility verified: POST /api/pin accepts pairing_id, pin, and name; GET /api/csrf-token returns csrf_token; root.named_devices is the persisted pairing array; macOS output_name accepts a numeric CGDirectDisplayID; the five pairing phases match the design with the corrected id field and concurrent POST.
- CGVirtualDisplay helper: the extracted Objective-C source compiles with clang on macOS ARM64. Runtime display creation and ScreenCaptureKit capture remain hardware gates.
- Testability decisions: inject a clock, transport, host probe, pairing HTTP client, TLS verifier, and AppKit adapter; never sleep in unit tests; use local TCP and rustls servers for integration; keep physical gates as explicit exceptions.
- rust-interface-law applies precheck exited 3 (no crates interface unit matched); the law is not applicable to this src layout.
- PipelineAvailable is false because no RFC-GRAPH.json or Dirs-Tree exists; the ticket relies on docs/NEW.md, the audit evidence, and local conventions.
- No distribution units and no prerequisites are attached; verify-make-distribution will skip with no-distribution.

## Acceptance Criteria

- Happy path: cargo fmt, cargo clippy --all-targets -- -D warnings, cargo test, and cargo build --release all pass; every contract id appears in at least one UT or IT; the single-Mac E2E proves pairing, pattern decode, OSD, mouse, scroll, key, zero transport bytes while occluded, and same-controller recovery after a Sunshine restart.
- Error case: every audited defect has a regression test that fails before the fix and passes after it: font8x8 0.1.0, AES chunk.into(), event-loop E0502, GET /api/pin pairing_id, synchronous PIN POST, plist DOCTYPE brackets, README and curl URL brackets, borderless key window, and fresh-process restart.
- Edge case: virtual-display capture, LoginWindow TCC, real Space swipe, and Accessibility remain explicit hardware gates with manual checklists; no automated test may claim them green without the physical run.
- Security: post-pairing requests use only the pinned server certificate; the pairing bootstrap is the only self-signed path; secrets never appear in logs.
- Quality: no unmarked allow attribute, no unwrap in production code, no swallowed error, and no test weakened or deleted to reach Green.

## Invariants

- [Normal establishment] Every selected host has exactly one worker; each worker owns one window, one transport, and one state machine; a successful launch carries a session URL, rikey, and rikey id into the transport.
- [Error invariant] Every network, XML, filesystem, crypto, FFI, and AppKit failure becomes a typed error with context; no panic, silent fallback, or partial write may escape a failed operation.
- [Internal state invariant] ConnectionState follows only IdleOccluded, ReconnectBackoff, and Streaming; the scroll coalescer has one pending deadline; the frame queue preserves arrival order and never overwrites an unread IDR.
- [Boundary invariant] The virtual display ID is positive, the pairing id is exactly 32 hex, AES inputs are 16-byte aligned, Win32 VK values are 0x00 through 0xFF, and every generated plist passes plutil -lint.
- [Security invariant] Post-pairing HTTPS requests trust only the pinned server certificate; the pre-pairing bootstrap is the only self-signed path; PIN, private key, and certificate material never enter logs.
- [Test invariant] Every contract id appears in a UT or IT; every test fails for the absence of implementation before Green; weakening or deleting a test is a defect.

## Contracts — mandatory 100% test coverage in TDD Red phase

### C001 — docs/NEW.md section 1.2 dependency manifest and sections 4.1-4.2 Cargo/build; audit findings Build-1 and Build-2

- **Precondition**: Cargo.toml declares the audited dependency set, font8x8 is 0.3.1, and build.rs pins vendor/moonlight-common-c at b4ee1ce
- **Postcondition**: cargo check succeeds for every module and the link step produces the sunlight-client binary with all declared crate APIs present
- **Invariant**: No compile error may arise from the font8x8 API, AES block conversion, winit event-loop borrow, or bindgen FFI; the build must be reproducible

### C002 — docs/NEW.md C-01 and install-sunshine.sh CGVirtualDisplay helper

- **Precondition**: the helper is compiled with clang and executed inside a macOS GUI session with CoreGraphics available
- **Postcondition**: the helper prints DISPLAY_ID with a positive value and the display appears in CGGetActiveDisplayList until the helper exits
- **Invariant**: display creation must not require a physical HDMI dummy plug, must not busy-loop, and must fail closed when the display ID is zero

### C003 — docs/NEW.md C-02

- **Precondition**: the installer resolves a real non-root target user and writes both user and root Sunshine config trees
- **Postcondition**: both sunshine.conf files contain exactly one sunshine_name equal to the resolved user and origin_web_ui_allowed = lan with mode 0600
- **Invariant**: repeated installation is idempotent, preserves unrelated keys, never duplicates managed keys, and never changes ownership unexpectedly

### C004 — docs/NEW.md C-03a

- **Precondition**: the installer generates /Library/LaunchAgents plists for the virtual display and Sunshine
- **Postcondition**: plutil -lint accepts both plists and launchctl bootstrap loads them; KeepAlive is true and session types include LoginWindow and Aqua
- **Invariant**: the DOCTYPE literal must remain the unmodified Apple property-list URL; no Markdown link syntax may appear in a plist

### C005 — docs/NEW.md C-04

- **Precondition**: sunshine_state.json exists after admin credential creation
- **Postcondition**: the pairing gate passes only when root.named_devices is a non-empty array
- **Invariant**: admin credential creation alone must never pass; missing, empty, non-array, and malformed files must reject

### C006 — docs/NEW.md C-05 pairing phases

- **Precondition**: a local Sunshine host is reachable, the client has a P-256 identity, and a four-digit PIN plus 32-hex salt are available
- **Postcondition**: phases getservercert, clientchallenge, serverchallengeresp, clientpairingsecret, and pairchallenge complete and PairStatus reports 1
- **Invariant**: the AES key must be SHA-256(salt || pin)[0..16], the server and client certificate signatures must be exact, the ECDSA signature must be DER, and phases must never reorder

### C007 — docs/NEW.md C-05 Sunshine 2026 /api/pin API; audit finding Pairing-1

- **Precondition**: GET /api/pin returns a pairings array whose entries carry the id field and a 32-hex pairing identifier
- **Postcondition**: the client posts pairing_id, pin, and name while phases 2 through 5 continue on separate requests
- **Invariant**: the client must not block the phase chain on the POST response; the id field must be accepted without requiring pairing_id on GET; the POST must never be awaited before phase 2 starts

### C008 — docs/NEW.md C-06

- **Precondition**: mDNS discovery and an explicit hosts JSON provide candidate IP addresses and optional names
- **Postcondition**: candidates are deduplicated by IP, labeled by hosts.json name then hostname then IP, and only reachable hosts are returned
- **Invariant**: an explicit name always wins on collision, no IP is duplicated, unreachable candidates are omitted within the timeout, and probing is concurrent

### C009 — docs/NEW.md C-07

- **Precondition**: at least one online host is selected in the interactive multi-select prompt
- **Postcondition**: every selected unpaired host is paired and one window worker is spawned per selected host with --window-worker, --ip, and --name
- **Invariant**: unselected hosts must never spawn, no host may spawn twice, and a pairing failure must abort the spawn set

### C010 — docs/NEW.md C-08

- **Precondition**: a winit window exists on the main thread and the AppKit adapter is available
- **Postcondition**: the window receives FullScreenPrimary collection behavior and toggleFullScreen is invoked exactly once
- **Invariant**: the implementation must use native fullscreen, never Borderless, and must expose an adapter that a fake can test

### C011 — docs/NEW.md C-09 launch validation

- **Precondition**: the client is paired and has resolved a Desktop application id
- **Postcondition**: launch or resume returns HTTP 200, root status_code 200, gamesession or resume equal to 1, and a non-empty sessionUrl0
- **Invariant**: 401, non-200 HTTP, non-200 XML status, missing gamesession or resume, and empty sessionUrl0 must reject before transport starts

### C012 — docs/NEW.md C-09 transport; audit finding Transport-1

- **Precondition**: LiStartConnection succeeds and decode units arrive from moonlight-common-c
- **Postcondition**: rx_bytes and rx_units increment and every decode unit is delivered to the decoder in arrival order
- **Invariant**: the frame queue must preserve FIFO order, bound memory, never silently drop a P-frame while later P-frames are delivered, and never overwrite an unread IDR

### C013 — docs/NEW.md C-10

- **Precondition**: winit keyboard, mouse, and scroll events are received while streaming
- **Postcondition**: each event becomes the exact Win32 VK, modifier mask, HiDPI reference coordinate, or coalesced scroll delta
- **Invariant**: the entire VK table must map, right-side modifiers must set extended state, single-shot and trailing scroll must never be lost, and no input is sent after stop

### C014 — docs/NEW.md C-11

- **Precondition**: a worker is streaming and the event loop receives an occlusion change
- **Postcondition**: Occluded true stops transport immediately and Occluded false schedules a reconnect at 500ms intervals until Streaming
- **Invariant**: delta_rx_bytes must be zero while occluded, the UI thread must never block on HTTP, and only legal state transitions may occur

### C015 — docs/NEW.md C-12

- **Precondition**: Annex-B H.264 decode units and a destination XRGB surface are available
- **Postcondition**: decoded frames convert from BT.601 limited-range YUV420p to XRGB8888 and the 1.5-second OSD badge is readable
- **Invariant**: conversion must match golden pixels, glyph ink must be non-black at exact coordinates, and no buffer overrun may occur for any supported resolution

### C016 — docs/NEW.md C-13

- **Precondition**: one Mac runs Sunshine, macstudio-vdisplay, and tests/e2e_target
- **Postcondition**: the harness proves auto-pairing, pattern decode, OSD, MOUSE_DOWN, SCROLL, KEY_DOWN, zero bytes while occluded, and reconnect after Sunshine restart
- **Invariant**: DISPLAY_ID must be positive, output_name must lock the virtual display, assertions must be behavioral rather than boolean-only, and the key window must be capable of receiving key events

### C017 — docs/NEW.md dependency manifest and security audit finding TLS-1

- **Precondition**: the client has completed pairing and stored the server certificate for the host
- **Postcondition**: post-pairing HTTPS requests accept only the pinned certificate and reject any different certificate
- **Invariant**: pairing bootstrap may accept a self-signed server certificate, but post-pairing requests must not use danger_accept_invalid_certs and must not trust a wrong certificate

### C018 — docs/NEW.md C-14 and README

- **Precondition**: the repository contains README and all scripts referenced by it
- **Postcondition**: README prerequisites, E2E, deployment, cold-boot checklist, and daily usage commands are complete and executable
- **Invariant**: no URL in documentation or scripts may contain Markdown autolink brackets; every command must be copy-paste valid

### C019 — project law TDD, Boy Scout, stub marker

- **Precondition**: the Red test suite is written before implementation code
- **Postcondition**: all tests fail for missing implementation first, then pass after implementation, and the stub and quality scans are clean
- **Invariant**: no test may be weakened, no unmarked allow attribute or unwrap may remain in production code, and no hardcoded test branch may fake behavior

## Boy Scout Rule

- Use verb phrases for functions: start_pairing, derive_aes_key, send_client_challenge, enqueue_decode_unit, flush_scroll, schedule_reconnect, draw_osd_badge.
- Use domain nouns for types and modules: ClientIdentity, ServerInfo, LaunchInfo, PairingSession, FrameQueue, ConnectionController, DisplayAdapter.
- Split responsibilities: pairing crypto from HTTP, transport callbacks from frame delivery, rendering from window management, installer checks from mutation.
- Extract constants for ports, timeouts, VK values, modifier bits, color coefficients, OSD timings, retry interval, and queue capacity.
- Remove every unwrap and expect from non-test code; propagate typed errors; log context; keep secrets out of logs.
- Replace comment-dependent blocks with named functions and update every touched comment so it explains why, not what.
- Apply the same rule to shell and Objective-C: named functions, quoted variables, set -euo pipefail, no buried magic paths.

## Test Plan

### Unit Tests

- UT: [C001][Normal] cargo check compiles Cargo.toml, build.rs, and every src module; font8x8 0.3.1 exposes BASIC_FONTS and UnicodeFonts; AES encrypt and decrypt use Array::from_mut_slice; the winit event-loop closure compiles without E0502; the link step produces sunlight-client; a second build is reproducible.
- UT: [C002][Normal] The extracted CGVirtualDisplay helper compiles with clang and a parser test accepts DISPLAY_ID=1 while rejecting DISPLAY_ID=0, a negative number, a missing line, and non-numeric text; the source contains no busy loop.
- UT: [C003][Normal] write_sunshine_conf twice on the same directory produces exactly one sunshine_name line and one origin_web_ui_allowed line, preserves unrelated keys, and sets directory mode 0700 and file mode 0600.
- UT: [C004][Normal] Generated vdisplay and Sunshine plists pass plutil -lint, contain the literal Apple DOCTYPE URL, KeepAlive true, and LoginWindow plus Aqua session types; a Markdown-linked DOCTYPE is rejected.
- UT: [C005][Normal] The pairing gate accepts root.named_devices with one entry and rejects missing files, empty arrays, non-array values, and malformed JSON.
- UT: [C006][Normal] derive_aes_key matches SHA-256(salt || pin)[0..16], AES-128-ECB round-trips aligned blocks, extract_cert_signature returns the raw X.509 signature bits, and sign_p256_der returns a DER sequence starting with 0x30.
- UT: [C007][Normal] GET /api/pin parsing accepts pairings entries with the id field, a 32-hex identifier, and optional name and address; a mock server holds the POST open while the client sends phase 2 and phase 3, proving the POST is not awaited before phase 2.
- UT: [C008][Normal] merge_candidates deduplicates IPs across mDNS and hosts JSON, resolve_label applies hosts.json name then hostname then IP, and probe_candidates_concurrently uses a local mock server to return only reachable hosts within the timeout.
- UT: [C009][Normal] Host formatting and filtering render label, IP, and paired status; the CLI parser accepts launch and worker flags; the worker command builder emits exactly one --window-worker, --ip, and --name set per selected host.
- UT: [C010][Normal] A fake AppKit adapter records FullScreenPrimary collection behavior and exactly one toggleFullScreen call; no Borderless path exists.
- UT: [C011][Normal] launch_or_resume_desktop accepts HTTP 200 with root status 200, gamesession 1 or resume 1, and non-empty sessionUrl0; it returns the rikey and rikey_id.
- UT: [C012][Normal] The frame queue preserves arrival order, bounds capacity, rejects overflow without silent P-frame loss, keeps an unread IDR, and delivers every queued decode unit to the decoder before stop.
- UT: [C013][Normal] The VK table maps every KeyCode in the supported table; right-side modifiers set extended state; normalize_cursor_position covers HiDPI 2x and clamp boundaries; ScrollCoalescer flushes single-shot and trailing events at 16ms.
- UT: [C014][Normal] ConnectionController with a fake clock and fake transport stops on Occluded true within one event, schedules Occluded false at exactly 500ms, retries until Streaming, and reports zero rx bytes while occluded.
- UT: [C015][Normal] yuv420_to_xrgb8888 matches golden BT.601 limited-range pixels; an openh264 encoded magenta frame decodes to the expected RGB range; draw_osd_badge produces white glyph and border pixels at exact coordinates for 640x360 and 1920x1080.
- UT: [C016][Normal] The e2e_target source compiles, its NSWindow subclass returns YES from canBecomeKeyWindow and canBecomeMainWindow, and the pattern and event log strings are present.
- UT: [C017][Normal] A rustls verifier accepts the pinned certificate and rejects a different certificate; the post-pairing client builder does not call danger_accept_invalid_certs; the pre-pairing bootstrap path accepts self-signed certificates.
- UT: [C018][Normal] A documentation link checker parses README and scripts, rejects any Markdown autolink bracket in a URL, and verifies every command block has a successful dry-run or parser check.
- UT: [C019][Normal] scan-crimes.sh reports no unmarked incomplete implementation in touched files; production sources contain no unwrap or unmarked allow; the Red suite fails before implementation and passes after it.
- UT: [C001][Error] cargo check fails when font8x8 is 0.1.0, when AES chunks use chunk.into(), or when the event-loop closure borrows self immutably; the regression matrix records each failure.
- UT: [C003][Error] write_sunshine_conf rejects a missing target user, an empty name, and an unwritable directory without partial writes; a repeated run after an injected write failure leaves the previous file intact.
- UT: [C004][Error] plutil -lint rejects a plist whose DOCTYPE contains bracket syntax, a missing Label, or a malformed KeepAlive value.
- UT: [C006][Error] A wrong PIN makes the server challenge hash mismatch; a malformed plaincert, a short pairingsecret, an invalid DER signature, and a reordered phase each return a typed PairingError.
- UT: [C007][Error] GET /api/pin with a missing id, a non-32-hex id, an HTTP 401, an invalid CSRF response, or a POST status false returns a typed error; the pairing flow does not hang.
- UT: [C008][Error] An invalid hosts JSON, a duplicate IP, an unreachable candidate, and a probe timeout are handled without panic; the result contains no unreachable host.
- UT: [C011][Error] HTTP 401, HTTP 500, root status_code 401, gamesession 0, resume 0, malformed XML, and empty sessionUrl0 each reject before transport starts.
- UT: [C012][Error] A stopped transport reports no new frames, a full queue applies backpressure instead of overwriting undecoded P-frames, and a decode unit with a null buffer is rejected safely.
- UT: [C013][Error] An unmapped KeyCode returns None; a zero window size returns zero coordinates; a scroll flush after reset returns None; input calls after stop are suppressed.
- UT: [C014][Error] An illegal Streaming to IdleOccluded transition without occlusion is rejected; a connect failure keeps ReconnectBackoff; a wake deadline never schedules a busy spin.
- UT: [C015][Error] A truncated or invalid H.264 packet returns false without panicking; a destination buffer smaller than width times height is rejected; an empty OSD label draws nothing.
- UT: [C017][Error] An expired or wrong server certificate is rejected; a missing pinned certificate is rejected; the client never falls back to an unpinned post-pairing request.
- UT: [C006][Boundary] Salt length 16 bytes and hex length 32, PIN 0000 and 9999, 16-byte AES blocks, and DER signatures at the maximum P-256 size are accepted; 15-byte salts and 5-digit PINs are rejected.
- UT: [C007][Boundary] Pairing id lengths 31 and 33 are rejected; 32 hex is accepted; polling timeout 10s and POST timeout are bounded; a POST that outlives ping_timeout is cancelled without leaking a task.
- UT: [C013][Boundary] Coordinates 0,0 and width-1,height-1 clamp correctly; scroll at i16 minimum and maximum clamps; a 16ms deadline flushes exactly once.
- UT: [C014][Boundary] Reconnect at 499ms does not attempt, at 500ms attempts once; repeated occlusion toggles do not create duplicate timers; IdleOccluded has no wake deadline.
- UT: [C015][Boundary] Widths 2 and 1920, heights 2 and 1080, odd dimensions, and a 1-pixel surface are handled or rejected without out-of-bounds writes.
- UT: [C002][Invariant] The display helper fails closed when displayID is zero and exits without leaking the virtual display; it does not busy-loop.
- UT: [C012][Invariant] Property test: for any sequence of decode units, queue output order equals input order and no unit is duplicated; an unread IDR is never evicted.
- UT: [C014][Invariant] Property test: every state transition follows the allowed graph and delta_rx_bytes is zero in IdleOccluded.
- UT: [C017][Invariant] Property test: for any certificate other than the pinned one, post-pairing verification fails.
- UT: [C019][Invariant] Mutation test: weakening an assertion or hardcoding a return makes the contract test fail; the suite distinguishes genuine behavior from disguised green.
- UT: [C001/precondition] Clause test: Cargo.toml declares the audited dependency set, font8x8 is 0.3.1, and build.rs pins vendor/moonlight-common-c at b4ee1ce. The final test suite exercises this clause with a concrete assertion.
- UT: [C005/precondition] Clause test: sunshine_state.json exists after admin credential creation. The final test suite exercises this clause with a concrete assertion.
- UT: [C005/postcondition] Clause test: the pairing gate passes only when root.named_devices is a non-empty array. The final test suite exercises this clause with a concrete assertion.
- UT: [C005/invariant] Clause test: admin credential creation alone must never pass; missing, empty, non-array, and malformed files must reject. The final test suite exercises this clause with a concrete assertion.
- UT: [C006/postcondition] Clause test: phases getservercert, clientchallenge, serverchallengeresp, clientpairingsecret, and pairchallenge complete and PairStatus reports 1. The final test suite exercises this clause with a concrete assertion.
- UT: [C007/precondition] Clause test: GET /api/pin returns a pairings array whose entries carry the id field and a 32-hex pairing identifier. The final test suite exercises this clause with a concrete assertion.
- UT: [C007/postcondition] Clause test: the client posts pairing_id, pin, and name while phases 2 through 5 continue on separate requests. The final test suite exercises this clause with a concrete assertion.
- UT: [C011/precondition] Clause test: the client is paired and has resolved a Desktop application id. The final test suite exercises this clause with a concrete assertion.
- UT: [C011/postcondition] Clause test: launch or resume returns HTTP 200, root status_code 200, gamesession or resume equal to 1, and a non-empty sessionUrl0. The final test suite exercises this clause with a concrete assertion.
- UT: [C011/invariant] Clause test: 401, non-200 HTTP, non-200 XML status, missing gamesession or resume, and empty sessionUrl0 must reject before transport starts. The final test suite exercises this clause with a concrete assertion.
- UT: [C012/precondition] Clause test: LiStartConnection succeeds and decode units arrive from moonlight-common-c. The final test suite exercises this clause with a concrete assertion.
- UT: [C012/invariant] Clause test: the frame queue must preserve FIFO order, bound memory, never silently drop a P-frame while later P-frames are delivered, and never overwrite an unread IDR. The final test suite exercises this clause with a concrete assertion.
- UT: [C015/precondition] Clause test: Annex-B H.264 decode units and a destination XRGB surface are available. The final test suite exercises this clause with a concrete assertion.
- UT: [C015/postcondition] Clause test: decoded frames convert from BT.601 limited-range YUV420p to XRGB8888 and the 1.5-second OSD badge is readable. The final test suite exercises this clause with a concrete assertion.
- UT: [C015/invariant] Clause test: conversion must match golden pixels, glyph ink must be non-black at exact coordinates, and no buffer overrun may occur for any supported resolution. The final test suite exercises this clause with a concrete assertion.
- UT: [C017/postcondition] Clause test: post-pairing HTTPS requests accept only the pinned certificate and reject any different certificate. The final test suite exercises this clause with a concrete assertion.
- UT: [C018/invariant] Clause test: no URL in documentation or scripts may contain Markdown autolink brackets; every command must be copy-paste valid. The final test suite exercises this clause with a concrete assertion.

### Integration Tests

- IT: [C001][C019] Run cargo test and cargo build --release on macOS ARM64 after the Red suite; confirm the exact commands from README; record failures for missing implementation before Green.
- IT: [C002][C016] Single-Mac loopback: start macstudio-vdisplay, assert DISPLAY_ID appears in CGGetActiveDisplayList, start Sunshine with output_name=DISPLAY_ID, compile and launch e2e_target, run sunlight-client --e2e-verify, and assert all six behavioral checks.
- IT: [C003][C004][C005] On a disposable macOS account with sudo: run install-sunshine.sh --write-conf-only, --check-paired-json, --build-vdisplay-only; plutil -lint both plists; assert permissions, idempotency, and the named_devices gate.
- IT: [C006][C007][C017] Against a real Sunshine 2026 instance: pair headlessly with the GET /api/pin id and a concurrent POST; assert PairStatus=1 and mTLS pinning; reject a wrong certificate; repeat pairing with an existing identity.
- IT: [C008][C009] Start a local mock server and hosts JSON; discover online hosts through the production probe; feed the result to the non-interactive selection adapter; assert one worker command per selection.
- IT: [C010][C014] On macOS: create a winit window, call the AppKit adapter, assert a native fullscreen Space; toggle the real WindowEvent::Occluded path and verify stop and 500ms reconnect.
- IT: [C011][C012][C015] Launch Desktop against Sunshine, receive real decode units through moonlight-common-c, assert rx_bytes and decoded_frames grow, frames remain ordered, and the rendered checksum matches the e2e_target pattern.
- IT: [C013][C016] Inject mouse, scroll, and key events through ENet; assert e2e_target logs MOUSE_DOWN, SCROLL, and KEY_DOWN; assert the target window is key-capable.
- IT: [C016] Kill and restart Sunshine while the same ConnectionController is streaming; assert automatic 500ms recovery without starting a new client process.
- IT: [C018] Execute README commands with dry-run or parser checks; assert no Markdown bracket URL appears in documentation or scripts.
- IT: [C019] Run scan-crimes.sh and the no-unwrap/no-unmarked-allow static checks over touched files; assert no unmarked incomplete implementation remains.
- IT: [Prerequisites] macOS 14 or newer on Apple Silicon, Sunshine 2026, Xcode Command Line Tools, cmake, OpenSSL 3, the pinned moonlight-common-c submodule at b4ee1ce, Screen Recording and Accessibility TCC grants, and a disposable sudo account for installer tests.
- IT: [Related tickets] None. docs/NEW.md is the design source and PX-1 is self-contained; no prerequisite ticket or package is required before this ticket.

### Exceptions

- Exception: [C002][C016] Actual ScreenCaptureKit capture of a CGVirtualDisplay on a truly headless Mac cannot test in CI because it depends on the physical macOS window server and TCC; this is not a design defect. Alternative verification: tests/run_e2e.sh on a Mac and the C-03b cold-boot checklist.
- Exception: [C003][C004][C016] LoginWindow (uid 0) screen capture and Accessibility TCC cannot test deterministically without a physical reboot and MDM policy; this is not a design defect. Alternative verification: the Section 7.2 cold-boot checklist plus MDM PPPC or Auto-Login fallback.
- Exception: [C010][C014] The real three-finger Space swipe gesture cannot test deterministically because it is a WindowServer and input-driver behavior; this is not a design defect. Alternative verification: the manual checklist, the fake AppKit adapter test, and the real Occluded event integration test.
- Exception: [C013][C016] macOS Accessibility permission for synthetic ENet input cannot test deterministically in a unit test; this is not a design defect. Alternative verification: the README TCC prerequisite and the E2E input roundtrip.
- Exception: [C008] Real LAN mDNS propagation across physical Mac Studios cannot test in CI; this is not a design defect. Alternative verification: the local mDNS integration test plus a two-host LAN check.

### Plan Test Code (concrete code)

- UT: [C001] Build and dependency contract. Red test: the crate must compile only when the dependency and API corrections are present.
```rust
#[test]
fn c001_build_and_dependency_contract() {
    let manifest = include_str!("../Cargo.toml");
    assert!(manifest.contains("font8x8 = \"0.3.1\""));
    let key = [0x11u8; 16];
    let cipher = aes::Aes128::new((&key).into());
    let mut block = aes::cipher::Array::from([0x42u8; 16]);
    let before = block;
    cipher.encrypt_block(&mut block);
    assert_ne!(block.as_slice(), before.as_slice());
}
```
- UT: [C002] Virtual display contract. Red test: the helper output parser accepts only a positive display id.
```rust
#[test]
fn c002_display_id_is_positive_and_fails_closed() {
    assert_eq!(parse_display_id("DISPLAY_ID=42\n"), Some(42));
    assert_eq!(parse_display_id("DISPLAY_ID=0\n"), None);
    assert_eq!(parse_display_id("noise\n"), None);
}
```
- UT: [C003] Installer identity contract. Red test: repeated config writes remain idempotent and preserve permissions.
```bash
tmp="$(mktemp -d)"
bash install-sunshine.sh --write-conf-only "$tmp/conf" alice
bash install-sunshine.sh --write-conf-only "$tmp/conf" alice
count="$(grep -c "^sunshine_name = alice$" "$tmp/conf/sunshine.conf")"
test "$count" -eq 1
mode="$(stat -f "%Lp" "$tmp/conf/sunshine.conf")"
test "$mode" = "600"
```
- UT: [C004] LaunchAgent contract. Red test: generated plists must pass plutil and carry the literal Apple DOCTYPE.
```bash
tmp="$(mktemp -d)"
bash install-sunshine.sh --write-plists-only "$tmp"
plutil -lint "$tmp/com.macstudio.vdisplay.plist"
plutil -lint "$tmp/com.lizardbyte.sunshine.plist"
grep -q "apple.com/DTDs/PropertyList-1.0.dtd" "$tmp/com.macstudio.vdisplay.plist"
! grep -q "](http" "$tmp/com.macstudio.vdisplay.plist"
```
- UT: [C005] Pairing completion gate. Red test: admin credentials alone never mean paired; only a non-empty named_devices array passes.
```rust
#[test]
fn c005_named_devices_gate() {
    assert!(!paired_state_has_devices(r#"{"root":{"named_devices":[]}}"#));
    assert!(paired_state_has_devices(r#"{"root":{"named_devices":[{"name":"x"}]}}"#));
    assert!(!paired_state_has_devices(r#"{"root":{"named_devices":""}}"#));
}
```
- UT: [C006] Five-phase crypto contract. Red test: KDF, AES-ECB, certificate signature extraction, and DER signing match the protocol.
```rust
#[test]
fn c006_kdf_aes_and_der_signature() {
    let salt = [0x11u8; 16];
    let key = derive_aes_key(&salt, "1234");
    let digest = sha2::Sha256::digest([salt.as_slice(), b"1234"].concat());
    assert_eq!(&key[..], &digest[..16]);
    let plain = [0x42u8; 16];
    let ciphertext = aes128_ecb_encrypt(&key, &plain).expect("encrypt");
    assert_eq!(aes128_ecb_decrypt(&key, &ciphertext).expect("decrypt"), plain);
    let identity = ClientIdentity::generate_ephemeral().expect("identity");
    let signature = sign_p256_der(&identity.key_pem, &[0xABu8; 16]).expect("sign");
    assert_eq!(signature[0], 0x30);
}
```
- UT: [C007] Sunshine API PIN contract. Red test: GET entries use id, and the PIN POST is not awaited before phase 2 starts.
```rust
#[tokio::test]
async fn c007_pin_id_and_concurrent_post() {
    let body = r#"{"pairings":[{"id":"0123456789abcdef0123456789abcdef","name":"x","address":"127.0.0.1"}]}"#;
    let pending: PendingPairings = serde_json::from_str(body).expect("pairings");
    assert_eq!(pending.pairings[0].id.len(), 32);
    let fake = FakePairingHttp::new(body);
    let flow = tokio::spawn(pair_with_fake(fake.clone()));
    fake.wait_until_post_entered().await;
    assert!(fake.phase2_started().await);
    flow.await.expect("join").expect("pairing");
    assert!(fake.post_completed());
}
```
- UT: [C008] Discovery contract. Red test: merge, dedup, label precedence, and the production probe path use an injected endpoint.
```rust
#[test]
fn c008_merge_and_label_precedence() {
    let mdns = vec!["10.0.0.2".to_string(), "10.0.0.1".to_string()];
    let explicit = vec![ExplicitHost { ip: "10.0.0.2".to_string(), name: Some("studio".to_string()) }];
    let merged = merge_candidates(&mdns, &explicit);
    assert_eq!(merged.len(), 2);
    assert_eq!(resolve_label(Some("studio"), Some("host"), "10.0.0.2"), "studio");
}
#[tokio::test]
async fn c008_production_probe_returns_only_online_hosts() {
    let probe = LocalProbe::start("<root status_code=\"200\"><hostname>studio</hostname><PairStatus>1</PairStatus></root>").await;
    let hosts = probe_candidates_with(vec![probe.endpoint()], &probe, Duration::from_millis(500)).await;
    assert_eq!(hosts.len(), 1);
    assert!(hosts[0].paired);
}
```
- UT: [C009] Selection and worker contract. Red test: one exact worker command is built per selected host.
```rust
#[test]
fn c009_worker_command_is_one_per_selection() {
    let host = DiscoveredHost { ip: "10.0.0.2".to_string(), label: "studio".to_string(), server_hostname: "studio".to_string(), paired: true };
    let cmd = build_worker_command(Path::new("/tmp/sunlight-client"), &host, None);
    let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(args, vec!["--window-worker", "--ip", "10.0.0.2", "--name", "studio"]);
}
```
- UT: [C010] Native fullscreen contract. Red test: the adapter sets FullScreenPrimary and toggles fullscreen exactly once without a borderless fallback.
```rust
#[test]
fn c010_fullscreen_adapter_is_native_and_single_call() {
    let fake = FakeFullscreenAdapter::default();
    enter_fullscreen_with(&fake, WindowId::dummy());
    assert_eq!(fake.behavior(), NSWindowCollectionBehavior::FullScreenPrimary);
    assert_eq!(fake.toggle_count(), 1);
    assert!(!fake.used_borderless());
}
```
- UT: [C011] Launch validation contract. Red test: only a complete session response is accepted.
```rust
#[test]
fn c011_launch_validation_accepts_only_complete_sessions() {
    let ok = r#"<root status_code="200"><gamesession>1</gamesession><sessionUrl0>rtsp://x</sessionUrl0></root>"#;
    assert!(validate_launch_xml(ok).is_ok());
    let missing = r#"<root status_code="200"><gamesession>1</gamesession></root>"#;
    assert!(validate_launch_xml(missing).is_err());
    let unauthorized = r#"<root status_code="401"></root>"#;
    assert!(validate_launch_xml(unauthorized).is_err());
}
```
- UT: [C012] Frame queue contract. Red test: FIFO order, bounded capacity, and IDR reset on overflow.
```rust
#[test]
fn c012_frame_queue_preserves_order_and_requests_idr_on_overflow() {
    let mut queue = FrameQueue::new(2);
    assert_eq!(queue.push(frame(1, true)), PushOutcome::Accepted);
    assert_eq!(queue.push(frame(2, false)), PushOutcome::Accepted);
    assert_eq!(queue.push(frame(3, false)), PushOutcome::ResetNeedsIdr);
    assert!(queue.is_empty());
    assert_eq!(queue.push(frame(4, false)), PushOutcome::DroppedUntilIdr);
    assert_eq!(queue.push(frame(5, true)), PushOutcome::Accepted);
    assert_eq!(queue.pop().map(|f| f.seq), Some(5));
}
```
- UT: [C013] Input contract. Red test: VK, modifier, extended-key, HiDPI, and scroll behavior are exact.
```rust
#[test]
fn c013_vk_modifier_and_scroll_contract() {
    assert_eq!(keycode_to_win32_vk(KeyCode::KeyA), Some((0x8000u16 | 0x41) as i16));
    assert_eq!(keycode_to_win32_vk(KeyCode::NumpadEnter), Some((0x8000u16 | 0x0D) as i16));
    let mods = ModifiersState::SHIFT | ModifiersState::CONTROL | ModifiersState::ALT | ModifiersState::SUPER;
    assert_eq!(modifiers_to_limelight(mods), (MODIFIER_SHIFT | MODIFIER_CTRL | MODIFIER_ALT | MODIFIER_META) as i8);
    assert!(is_extended_key(KeyCode::ShiftRight));
    assert_eq!(normalize_cursor_position(1920.0, 1080.0, 3840, 2160, 1920, 1080), (960, 540));
    let mut scroll = ScrollCoalescer::new();
    let now = Instant::now();
    assert_eq!(scroll.push(MouseScrollDelta::LineDelta(0.0, 1.0), TouchPhase::Moved, now), Some((0, 120)));
}
```
- UT: [C014] Occlusion and reconnect contract. Red test: stop is immediate and retry is 500ms with zero received bytes.
```rust
#[test]
fn c014_occlusion_stops_and_retries_at_500ms() {
    let clock = FakeClock::at(Instant::now());
    let transport = FakeTransport::new();
    let mut ctrl = ConnectionController::new(transport, clock.clone());
    ctrl.on_occluded(true, clock.now());
    assert_eq!(ctrl.state, ConnectionState::IdleOccluded);
    assert_eq!(ctrl.transport.stop_count(), 1);
    ctrl.on_occluded(false, clock.now());
    ctrl.tick(clock.now() + Duration::from_millis(499));
    assert_eq!(ctrl.attempts(), 0);
    ctrl.tick(clock.now() + Duration::from_millis(500));
    assert_eq!(ctrl.attempts(), 1);
    assert_eq!(ctrl.transport.rx_delta(), 0);
}
```
- UT: [C015] Decode and OSD contract. Red test: BT.601 golden pixels and readable glyph ink.
```rust
#[test]
fn c015_bt601_conversion_and_osd_pixels() {
    let mut out = vec![0u32; 4];
    yuv420_to_xrgb8888(&[255u8; 4], &[128u8; 1], &[128u8; 1], 2, 2, 2, 1, 1, &mut out);
    for pixel in &out {
        assert_eq!(*pixel & 0x00FF_FFFF, 0x00FF_FFFF);
    }
    let mut badge = vec![0u32; 640 * 360];
    draw_osd_badge(&mut badge, 640, 360, "alice | 127.0.0.1");
    assert!(badge.iter().any(|pixel| *pixel == 0x00FF_FFFF));
}
```
- UT: [C016] Loopback E2E contract. Red test: the harness fails until pairing, decode, OSD, input, zero-byte occlusion, and same-controller restart all pass.
```bash
bash tests/run_e2e.sh
grep -q "ALL E2E CONTRACTS VERIFIED" /tmp/sunlight-e2e/stage7.log
grep -q "KEY_DOWN" /tmp/sunlight-e2e/e2e-events.log
```
- UT: [C017] TLS pinning contract. Red test: only the pinned certificate is accepted after pairing.
```rust
#[test]
fn c017_pinned_certificate_verifier_rejects_other_certificate() {
    let pinned = test_cert_der(0x11);
    let other = test_cert_der(0x22);
    let verifier = PinnedCertVerifier::new(pinned.clone());
    assert!(verifier.check_server_cert(&pinned).is_ok());
    assert!(verifier.check_server_cert(&other).is_err());
}
```
- UT: [C018] Documentation contract. Red test: no Markdown-autolink URL remains and every script parses.
```bash
! grep -R "](http" README.md install-sunshine.sh tests docs/NEW.md
bash -n install-sunshine.sh
bash -n tests/run_e2e.sh
bash -n tests/test_installer_logic.sh
```
- UT: [C019] Red-Green and quality contract. Red test: the suite fails before implementation and the quality scans are clean after Green.
```bash
"$CLAUDE_DIR/scripts/tickets/scan-crimes.sh" | grep -q "\"count\": 0"
node "$CLAUDE_DIR/scripts/tickets/review/find-all-stubs.js" . | grep -q "\"count\": 0"
! grep -R "unwrap()" src --include="*.rs"
```

## Changes in Prior Implementation Rounds

| Before | After | Description |
|--------|-------|-------------|
| No Cargo crate | Cargo.toml, build.rs, src/lib.rs and 15 modules compile with font8x8 0.3.1, AES block conversion, and no E0502 borrow | Created the Rust implementation and fixed the three audited compile blockers |
| Sunshine pairing used pairing_id on GET and awaited the PIN POST before phase 2 | GET /api/pin parses id; the PIN POST is spawned and joined after phase 5 | Removed the headless pairing deadlock and matched the Sunshine 2026 API |
| LatestFrameSlot overwrote unread P-frames | Ordered bounded FrameQueue with ResetNeedsIdr, DroppedUntilIdr, and LiRequestIdrFrame | Preserved H.264 decode order and explicit IDR recovery |
| Blocking HTTP on the winit thread and borderless E2E target | Async reconnect preparation and a key-capable NSWindow subclass | Fixed the 500ms reconnect path and the E2E key window |
| Markdown-corrupted URLs and plist DOCTYPE | Literal URLs, checked-in installer templates, plutil-validated plists, and testable subcommands | Fixed the installer and documentation harness |
| Contract table named tests that did not exist | 19 contracts, 41 UT entries, 13 IT entries, 5 justified exceptions, and 19 @verifies test annotations | Completed contract-covering tests and Red coverage |

## Notes in Prior Implementation Rounds

### Plan overview
One Rust crate plus a macOS installer and a single-Mac E2E harness. TDD runs in eight phases. Every phase has Red tests, a minimal Green implementation, and a Refactor pass. No phase starts before the previous phase is Green. The 19 planTestCode entries are the Red basis and must pass without test weakening.

### Phase 0 — Baseline and Red harness
Files: Cargo.toml, build.rs, src/*.rs skeletons, tests/*.rs, installer/*.
Actions: create the module tree with [::STUB::] markers and todo!() for absent behavior; add the planTestCode tests; run cargo test and record the expected Red failures. Every temporary stub is resolved by Phase 7.
Exit: every contract test fails for absence of implementation or for the known compile defect; no accidental Green.

### Phase 1 — Build and pure contract helpers
Contracts: C001, C002, C005, C018.
Files: Cargo.toml, build.rs, src/installer_contract.rs, src/telemetry.rs.
Actions: pin font8x8 0.3.1; add log and env_logger; replace AES chunk.into() with Array::from_mut_slice; make the event-loop closure capture cloned fields; implement parse_display_id and paired_state_has_devices; add the documentation URL guard.
Tests: c001 build and dependency contract, c002 display parser, c005 state gate, c018 docs and script parse.
Exit: cargo check and the pure helper tests pass; the C001 regression matrix confirms the three original compile defects.

### Phase 2 — Identity, Sunshine API, pairing, and TLS pinning
Contracts: C006, C007, C011, C017.
Files: src/identity.rs, src/sunshine_api.rs, src/pairing.rs.
Actions: implement ClientIdentity and pinned server certificates; add HostEndpoint with injectable ports; add TlsTrust::Bootstrap and TlsTrust::Pinned; implement strict XML launch validation; implement the five pairing phases; parse GET /api/pin by id; spawn the PIN POST and join it after phase 5; add the rustls pinned-certificate verifier.
Tests: c006 crypto vectors, c007 id and concurrent POST, c011 launch validation, c017 pinned verifier; a local mock HTTP server and a local rustls mTLS server.
Exit: headless pairing completes without deadlock; a wrong certificate is rejected; no post-pairing request uses danger_accept_invalid_certs.

### Phase 3 — Discovery, CLI, and worker launch
Contracts: C008, C009.
Files: src/discovery.rs, src/cli.rs, src/main.rs.
Actions: add HostProbe and probe_candidates_with; keep merge, dedup, and label precedence; implement worker_arguments and the selected-host spawn loop; abort the spawn set on pairing failure.
Tests: c008 merge and production probe against a local mock; c009 exact worker command.
Exit: the production discovery path is exercised, not bypassed; one command per selected host.

### Phase 4 — Transport, frame queue, render, and input
Contracts: C012, C013, C015.
Files: src/limelight_ffi.rs, src/transport.rs, src/render.rs, src/input.rs.
Actions: build the FFI bindings; implement the ordered bounded FrameQueue with ResetNeedsIdr and DroppedUntilIdr; request an IDR on reset; keep atomic rx counters; implement full VK mapping including extended keys; implement scroll coalescing and HiDPI normalization; implement the BT.601 decoder and OSD.
Tests: c012 queue and property tests, c013 full input table, c015 golden decode and OSD pixels.
Exit: no P-frame is silently dropped; no buffer overrun; no input after stop.

### Phase 5 — Native fullscreen, occlusion, and non-blocking reconnect
Contracts: C010, C014.
Files: src/macos_window.rs, src/app.rs.
Actions: add FullscreenAdapter and AppKitFullscreenAdapter; set FullScreenPrimary and call toggleFullScreen once; add Clock, Connecting, and ReconnectBackoff; move HTTP and launch work off the winit thread; use a TransportRuntime actor thread for blocking LiStartConnection and LiStopConnection; wake the event loop with ControlFlow::WaitUntil.
Tests: c010 fake adapter, c014 fake clock and fake transport, a real winit Occluded integration test.
Exit: the UI thread never blocks on HTTP; 499ms does not attempt and 500ms attempts once; delta_rx_bytes is zero while occluded.

### Phase 6 — Installer, E2E target, harness, and docs
Contracts: C002 integration, C003, C004, C016, C018.
Files: install-sunshine.sh, installer/macstudio-vdisplay.m, installer/*.plist, tests/e2e_target.m, tests/run_e2e.sh, tests/test_installer_logic.sh, README.md, docs/NEW.md.
Actions: move the virtual display source out of a heredoc; restore the literal Apple DOCTYPE; add --write-conf-only, --write-plists-only, --build-vdisplay-only, --check-paired-json, and --lint-plists; wait for the virtual display before Sunshine; subclass NSWindow for canBecomeKeyWindow and canBecomeMainWindow; fix all URLs; add curl timeouts; add --e2e-restart-cmd and restart Sunshine under the same ConnectionController; update README and docs/NEW.md.
Tests: c003 idempotency, c004 plist lint, c016 loopback and same-controller restart, c018 docs and script parse.
Exit: installer logic tests pass without root; the E2E fails until all six behavioral assertions pass; C-03b remains an explicit hardware gate.

### Phase 7 — Full suite, quality gates, and refactor
Contracts: C019.
Actions: run cargo fmt, cargo clippy --all-targets -- -D warnings, cargo test, cargo build --release, scan-crimes.sh, find-all-stubs.js, and the no-unwrap and no-unmarked-allow checks. Refactor only in the Green state.
Exit: zero unmarked stubs, zero open crimes, zero weakened tests, and all gates pass.

### Module and signature plan
- src/installer_contract.rs: parse_display_id(stdout: &str) -> Option<u32>; paired_state_has_devices(json: &str) -> bool.
- src/identity.rs: ClientIdentity, load_or_create, combined_pem, extract_cert_signature, pinned_cert_der, IdentityError.
- src/sunshine_api.rs: HostEndpoint { ip, http_port, https_port, web_port }; TlsTrust { Bootstrap, Pinned(Vec<u8>) }; build_http_client; fetch_server_info; validate_launch_xml; launch_or_resume_desktop.
- src/pairing.rs: PendingPairing { id, name, address }; PairingHttp trait; pair_with_host; submit_pin_async; PairingError. The POST is spawned before phase 2 and joined after phase 5.
- src/discovery.rs: HostProbe trait; probe_candidates_with; merge_candidates; resolve_label; scan_mdns_sunshine.
- src/cli.rs: Cli; worker_arguments(exe, host, config_dir) -> Command.
- src/transport.rs: StreamTransport trait; LimelightTransport; FrameQueue; PushOutcome; VideoFramePacket. FrameQueue::push returns Accepted, ResetNeedsIdr, or DroppedUntilIdr.
- src/render.rs: VideoRenderer; decode_annex_b; yuv420_to_xrgb8888; draw_osd_badge.
- src/input.rs: keycode_to_win32_vk; modifiers_to_limelight; is_extended_key; normalize_cursor_position; ScrollCoalescer.
- src/macos_window.rs: FullscreenAdapter trait; AppKitFullscreenAdapter; enter_fullscreen_with.
- src/app.rs: Clock trait; ConnectionState { IdleOccluded, Connecting, ReconnectBackoff, Streaming }; ConnectionController; WorkerApp; TransportRuntime actor; run_window_worker.
- src/e2e.rs: run_e2e_verify; --e2e-restart-cmd execution.
- src/telemetry.rs: init; atomic counters; redaction.

### Test harness files
- tests/build_contract.rs, tests/installer_contract.rs, tests/pairing_mock.rs, tests/discovery_probe.rs, tests/transport_queue.rs, tests/input_mapping.rs, tests/app_state.rs, tests/app_occlusion.rs, tests/render_golden.rs, tests/tls_pinning.rs, tests/fullscreen_adapter.rs.
- tests/e2e_target.m, tests/run_e2e.sh, tests/test_installer_logic.sh, tests/test_no_markdown_corruption.sh.
- The planTestCode field holds the concrete Red code pattern for C001 through C019.

### Non-blocking reconnect design
WorkerApp::about_to_wait never awaits HTTP. It spawns build_stream_params on the Tokio runtime, receives the result on an mpsc channel, and sends Start to a TransportRuntime actor thread that serializes blocking LiStartConnection and LiStopConnection calls. Input commands use the same actor or the documented LiSend functions. The 500ms interval is measured from the attempt deadline on the injected Clock.

### Risks
- ScreenCaptureKit capture of a CGVirtualDisplay, LoginWindow TCC, Accessibility, and real Space swipe remain physical gates with explicit exceptions.
- The exact Sunshine release can change the /api/pin shape or the numeric output_name behavior; the local mock and the real E2E pin the observed contract.
- A rustls pinned verifier must validate the handshake signature as well as the certificate bytes; an incorrect verifier is a security defect.
- openh264 source builds and Xcode Command Line Tools availability must be confirmed on the host.
- Fullscreen timing after window creation must be verified on macOS; the adapter test proves the call sequence, not WindowServer timing.

### Boy Scout Improvements (translatability fixes outside scope)
- .claude/scripts/tickets/ensure-tickets-json.js: the generated template uses an empty source and fails schema validation; pass a non-empty source or a valid default. Required fix: non-empty metadata.source.
- .claude/scripts/tickets/show-ticket-locations.js: historical PX-1 annotations collide with this ticket and append unrelated locations; require exact ticket ownership or exclude .claude. Required fix: key-ownership filter.
- .claude/scripts/tickets/show-ticket-context.js: the appended locations section inherits the same collision; require explicit source paths or a --no-locations option. Required fix: deterministic location filter.
- docs/NEW.md: the corrupted URLs and the /api/pin field are in scope for this ticket, not left as outside-scope debt.

### Law, distribution, and provenance
- Law: not applicable. rust-interface-law applies exits 3 because no crates/** rest, websocket, cli, grpc, mcp, or a2a unit matched.
- Distribution: no units; verify-make-distribution skips with no-distribution.
- Provenance: docs/NEW.md, the audit evidence in Investigation, and local repository conventions. This plan is the downstream implementation contract.


Implementation summary:
- Changed files: Cargo.toml, build.rs, src/*.rs, install-sunshine.sh, installer/*, tests/*, README.md, docs/NEW.md.
- Key changes: five-phase pairing with concurrent PIN POST; TLS pinning via tls_certs_only; ordered frame queue; full VK/scroll mapping; native fullscreen adapter; non-blocking reconnect preparation; system plists; E2E target with key-capable NSWindow.
- Test results: cargo fmt --check passed; cargo clippy --all-targets -- -D warnings passed; cargo test --all-targets passed (29 passed, 1 ignored hardware E2E); cargo build --release passed; installer logic tests passed; scan-crimes 0; find-all-stubs 0; quality checks 0 issues.
- Hardware gate: the real loopback E2E and the C-03b LoginWindow TCC checklist are not executable in this environment because Sunshine is not installed and the physical TCC/Space gates are absent; they are recorded as justified testExceptions and an ignored hardware test.
Review report (PX-1, 2026-12-14):
- Status: reviewed. Contracts C001-C019 verified; final coverage 100%.
- Build/tests: cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, and cargo build --release passed; 2 ignored manual performance probes.
- Annotation fix: tests/tls_pinning.rs lost its PX-1 provenance when PX-2 rewrote the file; the PX-1 annotation was restored and no AMBIGUOUS markers remain.
- Quality findings: 55 advisory static-check findings (test .expect(), build.rs and CLI output, FFI unsafe blocks, long parameter lists). Production source passes the project quality_contract; the unsafe sites are the audited FFI/AppKit calls.
- Contract interaction: PX-2 deliberately supersedes C014's fixed 500ms retry with the C023 bounded exponential schedule. The behavior change is documented in PX-2 and the updated C014 test.
- External verification: physical TCC, LoginWindow capture, and real Space-swipe gates remain documented testExceptions.

## Additional Fields

### Instrumentation

- Logging: use log plus env_logger with English runtime messages; log worker start, pairing phase, HTTP status, launch result, transport state, reconnect attempt, rx bytes, rx units, decoded frames, display ID, and installer step; redact PIN, private key, and certificate material.
- Metrics: atomic counters for rx_bytes, rx_units, decoded_frames, reconnect_attempts, and active_workers; log a snapshot on every state transition and every five seconds while streaming.
- Error tracking: typed errors with operation and host context; no silent fallback; installer failures name the failing check and the remediation.
- Health check: worker heartbeat and transport state; E2E events log; installer writes a final summary with the paired device count and the TCC gate state.
Review instrumentation (2026-12-14):
- Contracts C001-C019 final coverage 100%; target stubs/crimes empty.
- cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --all-targets, and cargo build --release pass.
- PX-1 provenance restored on tests/tls_pinning.rs after PX-2 rewrote the file; no AMBIGUOUS markers remain.
- Quality checker reports 55 advisory findings, mostly test .expect() and intentional build/CLI println!/eprintln! output; the production quality_contract confirms no unmarked stubs or unwrap.
- Translatability: verb-phrase functions and domain nouns; generic info remains in a few ServerInfo bindings (advisory).
- C014 fixed 500ms reconnect is superseded by PX-2 C023 bounded exponential backoff (250ms initial), documented in PX-2 and the updated C014 test.
- Physical TCC/LoginWindow/Space-swipe gates remain documented testExceptions.

### Created At

2026-12-11

### Updated At

2026-12-11

### Made At

2026-12-11T17:10:07.837Z

### Planned At

2026-12-11T17:13:19.262Z

### Started At

2026-12-12

### Done At

2026-12-11T17:28:30.290Z

## PX-1 — implemented at 263 locations

### .claude/scripts/grill-me-for-rfc/guard-edit-surface.js

- Line 305
```javascript
function classifyPath(target, specification, write = { packageDir: null, evidencePath: null }) {
```

### .claude/scripts/spec-rename/migrate.mjs

- Line 85
```
function toPosix(path) {
```

- Line 90
```
function digestOfBytes(bytes) {
```

- Line 95
```
function digestOfFile(file) {
```

- Line 100
```
function atomicWrite(file, content) {
```

- Line 107
```
function isTextCandidate(relativePath) {
```

- Line 116
```
function isFrozen(relativePath) {
```

- Line 121
```
function isOwnerRegenerated(relativePath) {
```

- Line 126
```
function isTooling(relativePath) {
```

- Line 132
```
function isTicketPath(relativePath, ticketPaths) {
```

- Line 138
```
function walkTextFiles(root) {
```

- Line 141
```
  function walk(directory) {
```

- Line 234
```
function assertPreconditions(report, workspaceRoot, expectedSpecSha256) {
```

- Line 254
```
function renameDesignDocuments(root, report) {
```

- Line 261
```
function rewriteLiveReferences(root, report) {
```

- Line 278
```
function rewriteRenamedDocumentContents(root) {
```

- Line 288
```
async function resealTreeManifest({ root }) {
```

- Line 297
```
function replaceSeedReferenceBlock(seedText, block) {
```

- Line 307
```
async function resealSeeds({ root, tree, manifestPath }) {
```

- Line 341
```
async function resealAllocate({ root }) {
```

- Line 441
```
async function resealFormulaDigests(root) {
```

- Line 466
```
async function rebuildPackageDigests(root) {
```

- Line 624
```
function isOwnerArchive(relativePath) {
```

- Line 638
```
function frozenByteChanges(root) {
```

- Line 670
```
function parseCli(argv) {
```

- Line 678
```
async function main(argv) {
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

### .claude/scripts/workspacify-allocate/lib/allocate-manifest.mjs

- Line 168
```
  if (typeof workspaceRoot !== 'string' || workspaceRoot.length === 0) {
```

### .claude/tests/scripts/spec-rename/constants.test.mjs

- Line 11
```
function guard(target) {
```

### .claude/tests/scripts/spec-rename/migrate.test.mjs

- Line 37
```
function buildFixture() {
```

### build.rs

- Line 6
```rust
fn main() {
```

- Line 75
```rust
fn read_release_version(version_path: &Path) -> String {
```

- Line 105
```rust
fn find_openssl_root() -> String {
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

- Line 240
```rust
impl Clock for SystemClock {
```

- Line 242
```rust
    fn now(&self) -> Instant {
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

- Line 706
```rust
impl ApplicationHandler for WorkerApp {
```

- Line 708
```rust
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
```

- Line 734
```rust
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
```

- Line 844
```rust
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
```

- Line 909
```rust
    struct FakeClock {
```

- Line 914
```rust
    impl FakeClock {
```

- Line 916
```rust
        fn at(now: Instant) -> Self {
```

- Line 924
```rust
    impl Clock for FakeClock {
```

- Line 926
```rust
        fn now(&self) -> Instant {
```

- Line 936
```rust
    struct FakeTransport {
```

- Line 946
```rust
    impl StreamTransport for FakeTransport {
```

- Line 948
```rust
        fn start(&mut self, _params: &StreamParams) -> Result<(), TransportError> {
```

- Line 954
```rust
        fn stop(&mut self) {
```

- Line 959
```rust
        fn is_connected(&self) -> bool {
```

- Line 963
```rust
        fn rx_bytes(&self) -> u64 {
```

- Line 967
```rust
        fn rx_units(&self) -> u64 {
```

- Line 971
```rust
        fn take_frame(&self) -> Option<VideoFramePacket> {
```

- Line 978
```rust
        fn request_idr(&self) {
```

- Line 983
```rust
        fn discard_until_idr(&self) {
```

- Line 991
```rust
        fn send_mouse_position(&self, x: i16, y: i16, width: i16, height: i16) {
```

- Line 995
```rust
        fn send_mouse_button(&self, action: i8, button: i32) {
```

- Line 999
```rust
        fn send_scroll(&self, x: i16, y: i16) {
```

- Line 1003
```rust
        fn send_key(&self, key: i16, action: i8, modifiers: i8) {
```

- Line 1009
```rust
    fn params() -> StreamParams {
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

- Line 1210
```rust
    fn c014_idle_occluded_has_no_wake_deadline() {
```

- Line 1218
```rust
    fn encoded_frames(count: usize) -> Result<Vec<VideoFramePacket>, String> {
```

- Line 1246
```rust
    fn c014_decode_drains_every_queued_frame_in_order() -> Result<(), String> {
```

- Line 1272
```rust
    fn c014_decode_failure_requests_idr_at_most_once_per_interval() -> Result<(), String> {
```

- Line 1299
```rust
    fn c014_window_title_is_the_host_label_only() {
```

- Line 1311
```rust
    fn c014_stream_settings_carry_the_idr_refresh_interval() {
```

- Line 1320
```rust
    fn c014_static_content_is_refreshed_by_a_periodic_idr() {
```

- Line 1335
```rust
    fn c014_recovery_and_refresh_share_one_request_timer() {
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

- Line 359
```rust
    fn c009_short_and_long_version_flags_print_the_version() {
```

- Line 371
```rust
    fn c009_cli_rejects_out_of_range_stream_settings() {
```

### src/discovery.rs

- Line 21
```rust
    fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture;
```

- Line 30
```rust
impl HttpHostProbe {
```

- Line 37
```rust
impl HostProbe for HttpHostProbe {
```

- Line 39
```rust
    fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture {
```

- Line 86
```rust
impl ResolvedService {
```

- Line 119
```rust
    fn from_service_info(info: &mdns_sd::ResolvedService) -> Option<Self> {
```

- Line 146
```rust
impl fmt::Display for DiscoveredHost {
```

- Line 148
```rust
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
```

- Line 441
```rust
    fn c008_merge_and_label_precedence() {
```

- Line 465
```rust
        struct FakeProbe;
```

- Line 467
```rust
        impl HostProbe for FakeProbe {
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

- Line 1
```rust
use std::path::Path;
```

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

- Line 256
```rust
    fn c006_identity_signature_is_extractable() -> Result<(), IdentityError> {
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

### src/input.rs

- Line 469
```rust
impl TrackpadGestureRouter {
```

- Line 560
```rust
impl ScrollCoalescer {
```

- Line 627
```rust
    fn c013_vk_modifier_and_scroll_contract() {
```

- Line 670
```rust
    fn c013_japanese_keyboard_keys_map_to_their_windows_vk_codes() {
```

- Line 685
```rust
    fn c013_macos_jis_scancodes_map_to_kana_eisu_and_ro() {
```

- Line 757
```rust
    fn c013_two_finger_horizontal_swipe_maps_to_the_browser_back_and_forward() {
```

- Line 793
```rust
    fn c013_horizontal_swipe_navigates_once_and_swallows_the_rest_of_the_gesture() {
```

- Line 834
```rust
    fn c013_vertical_two_finger_scroll_still_scrolls() {
```

- Line 870
```rust
    fn c013_mouse_wheel_line_delta_never_navigates() {
```

- Line 894
```rust
    fn c013_short_or_diagonal_gesture_scrolls_instead_of_navigating() {
```

- Line 950
```rust
    fn c013_kana_key_is_forwarded_as_the_genuine_kana_virtual_key() {
```

- Line 1005
```rust
    fn c013_kana_tap_is_synthesized_from_the_key_up() {
```

- Line 1022
```rust
    fn c013_scroll_never_drops_a_trailing_event() {
```

### src/installer_contract.rs

- Line 33
```rust
    fn c002_display_id_is_positive_and_fails_closed() {
```

- Line 42
```rust
    fn c005_named_devices_gate() {
```

### src/lib.rs

- Line 2
```rust
pub mod cli;
```

### src/limelight_ffi.rs

- Line 2
```rust
#![allow(non_upper_case_globals)]
```

### src/macos_window.rs

- Line 40
```rust
    fn c010_stream_window_is_shown_as_a_window_without_auto_fullscreen() {
```

- Line 52
```rust
    fn c010_stream_window_disables_the_input_method() {
```

### src/main.rs

- Line 15
```rust
fn main() {
```

- Line 24
```rust
fn run() -> Result<(), String> {
```

- Line 120
```rust
fn pair_selected_hosts(
```

- Line 150
```rust
fn spawn_workers(
```

### src/pairing.rs

- Line 63
```rust
    fn get(&self, url: String) -> BoxFuture<Result<String, PairingError>>;
```

- Line 65
```rust
    fn post_json(
```

- Line 79
```rust
impl HttpPairingApi {
```

- Line 111
```rust
impl PairingApi for HttpPairingApi {
```

- Line 113
```rust
    fn get(&self, url: String) -> BoxFuture<Result<String, PairingError>> {
```

- Line 139
```rust
    fn post_json(
```

- Line 277
```rust
fn check_paired_flag(xml: &str, phase: &'static str) -> Result<(), PairingError> {
```

- Line 295
```rust
fn pairing_request(endpoint: &HostEndpoint, unique_id: &str, query: &str) -> String {
```

- Line 522
```rust
    fn c006_kdf_aes_and_der_signature() -> Result<(), PairingError> {
```

- Line 541
```rust
    fn c007_pairings_use_the_id_field() -> Result<(), PairingError> {
```

- Line 570
```rust
    struct BlockingPostApi {
```

- Line 575
```rust
    impl PairingApi for BlockingPostApi {
```

- Line 577
```rust
        fn get(&self, _url: String) -> BoxFuture<Result<String, PairingError>> {
```

- Line 582
```rust
        fn post_json(
```

### src/render.rs

- Line 37
```rust
impl VideoRenderer {
```

- Line 411
```rust
    fn c015_stream_color_matrix_is_bt709_and_matches_the_negotiated_stream() {
```

- Line 425
```rust
    fn c015_bt709_conversion_uses_rec709_coefficients() {
```

- Line 477
```rust
    fn c015_bt601_conversion_and_osd_pixels() {
```

- Line 505
```rust
    fn c015_corrupt_access_unit_reports_failure_but_empty_input_does_not() -> Result<(), String> {
```

- Line 521
```rust
    fn c015_composite_preserves_aspect_ratio_with_letterbox() -> Result<(), String> {
```

- Line 548
```rust
    fn c015_upscale_blends_neighbouring_source_pixels() -> Result<(), String> {
```

- Line 572
```rust
    fn c015_matching_surface_size_copies_pixels_unchanged() -> Result<(), String> {
```

- Line 587
```rust
    fn c015_retina_upscale_stays_within_a_frame_budget() -> Result<(), String> {
```

- Line 613
```rust
    fn c015_1080p_decode_and_convert_stays_within_a_frame_budget() -> Result<(), String> {
```

- Line 644
```rust
    fn c015_h264_roundtrip_produces_a_frame() -> Result<(), String> {
```

### src/sunshine_api.rs

- Line 26
```rust
impl HostEndpoint {
```

- Line 60
```rust
impl PinnedCertificates {
```

- Line 273
```rust
fn require_xml_ok(xml: &str) -> Result<(), ApiError> {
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

- Line 746
```rust
    fn c011_launch_validation_accepts_only_complete_sessions() {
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

### src/telemetry.rs

- Line 2
```rust

```

### src/transport.rs

- Line 68
```rust
impl FrameQueue {
```

- Line 132
```rust
    fn start(&mut self, params: &StreamParams) -> Result<(), TransportError>;
```

- Line 134
```rust
    fn stop(&mut self);
```

- Line 136
```rust
    fn is_connected(&self) -> bool;
```

- Line 138
```rust
    fn rx_bytes(&self) -> u64;
```

- Line 140
```rust
    fn rx_units(&self) -> u64;
```

- Line 142
```rust
    fn take_frame(&self) -> Option<VideoFramePacket>;
```

- Line 144
```rust
    fn request_idr(&self);
```

- Line 146
```rust
    fn discard_until_idr(&self);
```

- Line 148
```rust
    fn send_mouse_position(&self, x: i16, y: i16, reference_width: i16, reference_height: i16);
```

- Line 150
```rust
    fn send_mouse_button(&self, action: i8, button: i32);
```

- Line 152
```rust
    fn send_scroll(&self, delta_x: i16, delta_y: i16);
```

- Line 154
```rust
    fn send_key(&self, virtual_key: i16, action: i8, modifiers: i8);
```

- Line 158
```rust
struct GlobalCallbackSink {
```

- Line 169
```rust
fn sink_cell() -> &'static Mutex<Option<GlobalCallbackSink>> {
```

- Line 293
```rust
impl Default for LimelightTransport {
```

- Line 295
```rust
    fn default() -> Self {
```

- Line 301
```rust
impl LimelightTransport {
```

- Line 319
```rust
impl StreamTransport for LimelightTransport {
```

- Line 321
```rust
    fn start(&mut self, params: &StreamParams) -> Result<(), TransportError> {
```

- Line 414
```rust
    fn stop(&mut self) {
```

- Line 426
```rust
    fn is_connected(&self) -> bool {
```

- Line 431
```rust
    fn rx_bytes(&self) -> u64 {
```

- Line 436
```rust
    fn rx_units(&self) -> u64 {
```

- Line 441
```rust
    fn take_frame(&self) -> Option<VideoFramePacket> {
```

- Line 446
```rust
    fn request_idr(&self) {
```

- Line 454
```rust
    fn discard_until_idr(&self) {
```

- Line 461
```rust
    fn send_mouse_position(&self, x: i16, y: i16, reference_width: i16, reference_height: i16) {
```

- Line 468
```rust
    fn send_mouse_button(&self, action: i8, button: i32) {
```

- Line 475
```rust
    fn send_scroll(&self, delta_x: i16, delta_y: i16) {
```

- Line 489
```rust
    fn send_key(&self, virtual_key: i16, action: i8, modifiers: i8) {
```

- Line 497
```rust
impl Drop for LimelightTransport {
```

- Line 499
```rust
    fn drop(&mut self) {
```

- Line 509
```rust
    fn frame(sequence: u64, is_idr: bool) -> VideoFramePacket {
```

- Line 521
```rust
    fn c012_frame_queue_preserves_order_and_requests_idr_on_overflow() {
```

- Line 537
```rust
    fn c012_frame_queue_does_not_overwrite_an_unread_idr() {
```

- Line 549
```rust
    fn c012_reset_to_idr_drops_the_broken_reference_chain() {
```

### tests/build_contract.rs

- Line 6
```rust
fn c001_build_and_dependency_contract() {
```

### tests/docs_contract.rs

- Line 6
```rust
fn c018_documentation_and_scripts_have_no_markdown_autolinks() {
```

### tests/e2e_contract.rs

- Line 6
```rust
fn c016_e2e_harness_and_keyable_target_contract() {
```

- Line 69
```rust
fn c016_real_loopback_e2e() {
```

### tests/installer_contract.rs

- Line 7
```rust
fn c003_c004_installer_contract() {
```

- Line 18
```rust
fn c002_virtual_display_can_be_promoted_to_the_main_display() {
```

### tests/quality_contract.rs

- Line 6
```rust
fn c019_production_sources_have_no_unmarked_stubs_or_unwrap() {
```

### tests/session_resume.rs

- Line 10
```rust
// [::TICKET::] PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-2 --for-spec --no-implementation-order`.
```

### tests/setup_contract.rs

- Line 6
```rust
fn c018_client_setup_is_non_root_and_does_not_manage_sunshine() {
```

- Line 66
```rust
fn c018_client_setup_enables_japanese_and_abc_input_sources() {
```

- Line 89
```rust
fn c018_local_e2e_setup_is_separate_and_requires_explicit_virtualhid_sudo() {
```

- Line 177
```rust
fn c018_server_installer_verifies_sunshine_capture_after_tcc() {
```

- Line 278
```rust
fn c018_readme_documents_the_three_setup_paths() {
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

- Line 2
```rust
// [::TICKET::] PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-2 --for-spec --no-implementation-order`.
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
