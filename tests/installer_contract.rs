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

// @verifies C003
#[test]
fn c003_installer_forces_jis_keyboard_type_without_a_physical_keyboard() {
    let installer = fs::read_to_string("install-sunshine.sh").expect("server installer script");
    for required in [
        "sunlight-kbdtype.dylib",
        "--build-kbdtype-only",
        "--check-kbdtype-log",
        "--wait-kbdtype-only",
        "check_keyboard_type_log",
        "wait_for_keyboard_type_tap",
    ] {
        assert!(
            installer.contains(required),
            "installer is missing the keyboard-type contract: {required}"
        );
    }

    let plist =
        fs::read_to_string("installer/com.lizardbyte.sunshine.plist").expect("sunshine plist");
    assert!(plist.contains("<key>DYLD_INSERT_LIBRARIES</key>"));
    assert!(plist.contains("<string>/usr/local/lib/sunlight-kbdtype.dylib</string>"));

    let helper =
        fs::read_to_string("installer/sunlight-kbdtype.m").expect("keyboard-type helper source");
    for required in [
        "CGEventTapCreate",
        "kCGSessionEventTap",
        "sunlight_normalize_key_event",
        "kCGEventTapDisabledByTimeout",
        "sunlight_select_abc_input_source",
        "sunlight_classify_kana_press",
        "TISSelectInputSource",
    ] {
        assert!(
            helper.contains(required),
            "keyboard-type helper is missing: {required}"
        );
    }

    let header =
        fs::read_to_string("installer/sunlight-kbdtype.h").expect("keyboard-type helper header");
    for required in [
        "kSunlightJisKeyboardType = 42",
        "kSunlightYenSentinelVirtualKey = 0x7C",
        "kSunlightYenSentinelKeycode = 0x69",
        "kSunlightJisYenKeycode = 0x5D",
        "sunlight_force_jis_keyboard_type",
        "kSunlightJisKanaKeycode = 0x68",
        "kSunlightKanaDoublePressNanoseconds",
        "com.apple.keylayout.ABC",
        "sunlight_classify_kana_press",
    ] {
        assert!(
            header.contains(required),
            "keyboard-type header is missing: {required}"
        );
    }
}
