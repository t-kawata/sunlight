use std::fs;
use std::process::Command;

// @verifies C016
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c016_e2e_harness_and_keyable_target_contract() {
    let target_source = fs::read_to_string("tests/e2e_target.m").expect("target source");
    assert!(target_source.contains("canBecomeKeyWindow"));
    assert!(target_source.contains("KEY_DOWN"));
    assert!(target_source.contains("MOUSE_DOWN"));
    assert!(target_source.contains("SCROLL"));

    let harness = fs::read_to_string("tests/run_e2e.sh").expect("e2e harness");
    assert!(harness.contains("--e2e-restart-cmd"));
    let e2e_source = fs::read_to_string("src/e2e.rs").expect("e2e client source");
    assert!(e2e_source.contains("japanese_input_switch_events"));
    // The kana chord must be proven end to end: the harness sets the host to
    // alphanumeric input, the client sends Control+Space through Sunshine,
    // and the harness asserts the host ended on the Japanese source.
    assert!(harness.contains("input_source_probe"));
    assert!(harness.contains("did not switch the host input source"));
    assert!(harness.contains("curl -sS -m 10"));
    assert!(harness.contains("output_name = ${DISPLAY_ID}"));
    assert!(harness.contains("/Applications/VirtualHIDBroker.app"));
    assert!(harness.contains("pgrep -f"));
    assert!(harness.contains("--make-main"));
    assert!(harness.contains("MAIN_DISPLAY"));
    assert!(harness.contains("SUNSHINE_RESTART_PID_FILE"));
    assert!(harness.contains("pkill -9 -f"));

    let syntax = Command::new("bash")
        .arg("-n")
        .arg("tests/run_e2e.sh")
        .status()
        .expect("bash syntax check");
    assert!(syntax.success());

    let compile = Command::new("/usr/bin/clang")
        .args([
            "-fobjc-arc",
            "-framework",
            "Cocoa",
            "-framework",
            "CoreGraphics",
            "-fsyntax-only",
            "tests/e2e_target.m",
        ])
        .status()
        .expect("clang syntax check");
    assert!(compile.success());

    let probe_compile = Command::new("/usr/bin/clang")
        .args([
            "-fobjc-arc",
            "-framework",
            "Carbon",
            "-fsyntax-only",
            "tests/input_source_probe.m",
        ])
        .status()
        .expect("input source probe syntax check");
    assert!(probe_compile.success());
}

// @verifies C016
#[test]
#[ignore = "requires Sunshine, a virtual display, and TCC Screen Recording plus Accessibility"]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c016_real_loopback_e2e() {
    let status = Command::new("bash")
        .arg("tests/run_e2e.sh")
        .status()
        .expect("e2e harness must start");
    assert!(status.success());
}
