use std::fs;
use std::process::Command;

// @verifies C003
// @verifies C004
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c003_c004_installer_contract() {
    let status = Command::new("bash")
        .arg("tests/test_installer_logic.sh")
        .status()
        .expect("installer test script must start");
    assert!(status.success(), "installer logic script failed: {status}");
}

// @verifies C002
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c002_virtual_display_can_be_promoted_to_the_main_display() {
    let source =
        fs::read_to_string("installer/macstudio-vdisplay.m").expect("virtual display source");
    for required in [
        "CGConfigureDisplayOrigin",
        "kCGConfigureForAppOnly",
        "MAIN_DISPLAY=",
        "make_display_main",
    ] {
        assert!(
            source.contains(required),
            "virtual display helper is missing: {required}"
        );
    }
}
