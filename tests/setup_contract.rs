use std::fs;
use std::process::Command;

// @verifies C018
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c018_client_setup_is_non_root_and_does_not_manage_sunshine() {
    let script = fs::read_to_string("setup-sunlight.sh").expect("client setup script");
    for required in [
        "cargo build --release",
        "cargo test",
        "vendor/moonlight-common-c",
        "CLIENT_BINARY_NAME=\"sunlight\"",
        "Library/Application Support/sunlight-client",
        "--check",
    ] {
        assert!(
            script.contains(required),
            "missing client setup step: {required}"
        );
    }

    for forbidden in [
        "brew services",
        "launchctl bootstrap",
        "launchctl load",
        "launchctl unload",
    ] {
        assert!(
            !script.contains(forbidden),
            "client setup must not manage daemons: {forbidden}"
        );
    }
    // Restarting the per-user input-source agent is the only permitted
    // launchctl use: it reloads the enabled source list in place and never
    // registers or daemonizes anything.
    for line in script.lines() {
        if line.contains("launchctl") {
            assert!(
                line.contains("TextInputMenuAgent"),
                "client setup may only kickstart the input-source agent: {line}"
            );
        }
    }
    assert!(
        !script
            .lines()
            .any(|line| line.trim_start().starts_with("sudo ")),
        "client setup must run without sudo"
    );
    assert!(
        !script.contains("install-sunshine.sh"),
        "client setup must not invoke the server installer"
    );

    let syntax = Command::new("bash")
        .arg("-n")
        .arg("setup-sunlight.sh")
        .status()
        .expect("bash syntax check");
    assert!(syntax.success(), "setup-sunlight.sh failed bash -n");
}

// @verifies C018
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c018_client_setup_enables_japanese_and_abc_input_sources() {
    let script = fs::read_to_string("setup-sunlight.sh").expect("client setup script");
    for required in [
        "ensure_client_input_sources",
        "AppleEnabledInputSources",
        "Kotoeri.RomajiTyping",
        "com.apple.keylayout.ABC",
        "TextInputMenuAgent",
    ] {
        assert!(
            script.contains(required),
            "client setup is missing the input-source step: {required}"
        );
    }
    assert!(
        !script.contains("com.apple.symbolichotkeys"),
        "client setup must not rewrite input-source hotkeys"
    );
}

// @verifies C018
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c018_local_e2e_setup_is_separate_and_requires_explicit_virtualhid_sudo() {
    let script = fs::read_to_string("setup-local-e2e.sh").expect("local E2E setup script");
    let broker_script =
        fs::read_to_string("install-libvirtualhid.sh").expect("broker installer script");

    for required in [
        "install-libvirtualhid.sh",
        "libvirtualhid",
        "qtbase",
        "--check",
        "--no-run",
        "--request-tcc",
        "tests/tcc_probe.m",
    ] {
        assert!(
            script.contains(required),
            "missing local E2E setup step: {required}"
        );
    }
    for required in [
        "libvirtualhid",
        "VirtualHIDBroker",
        "sudo",
        "https://github.com/LizardByte/libvirtualhid/releases/download/",
        "ca7c5afecdc3109756376db3d980408d5c6ea7426ed8fa7be15f9d94441fc16e",
        "shasum -a 256",
        "curl --fail",
        "wait_for_virtualhid",
        "--sha256",
        "--download-only",
    ] {
        assert!(
            broker_script.contains(required),
            "missing broker installer step: {required}"
        );
    }
    let tcc_probe = fs::read_to_string("tests/tcc_probe.m").expect("TCC probe source");
    assert!(
        tcc_probe.contains("CGRequestScreenCaptureAccess"),
        "TCC probe must request Screen Recording permission"
    );
    assert!(
        tcc_probe.contains("AXIsProcessTrustedWithOptions"),
        "TCC probe must request Accessibility permission"
    );
    assert!(
        !script.contains("/tmp/libvirtualhid.dmg"),
        "local E2E setup must not depend on an undocumented DMG path"
    );
    for forbidden in ["brew services", "launchctl bootstrap gui"] {
        assert!(
            !script.contains(forbidden),
            "local E2E setup must not daemonize Sunshine: {forbidden}"
        );
    }

    for path in ["setup-local-e2e.sh", "install-libvirtualhid.sh"] {
        let syntax = Command::new("bash")
            .arg("-n")
            .arg(path)
            .status()
            .expect("bash syntax check");
        assert!(syntax.success(), "{path} failed bash -n");
    }

    let probe_syntax = Command::new("/usr/bin/clang")
        .args([
            "-fobjc-arc",
            "-framework",
            "Foundation",
            "-framework",
            "CoreGraphics",
            "-framework",
            "ApplicationServices",
            "-fsyntax-only",
            "tests/tcc_probe.m",
        ])
        .status()
        .expect("clang TCC probe syntax check");
    assert!(
        probe_syntax.success(),
        "tests/tcc_probe.m failed clang syntax"
    );
}

// @verifies C018
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c018_server_installer_verifies_sunshine_capture_after_tcc() {
    let script = fs::read_to_string("install-sunshine.sh").expect("server installer script");
    for required in [
        "check_sunshine_log",
        "check_sunshine_input_log",
        "judge_sunshine_boot_window",
        "SUNSHINE_BOOT_OFFSET",
        "ensure_input_broker",
        "wait_for_input_broker",
        "launchctl kickstart -k \"system/dev.lizardbyte.app.libvirtualhid\"",
        "keyboard = enabled",
        "mouse = enabled",
        "controller = enabled",
        "Privacy_Accessibility",
        "No screen capture permission",
        "Unable to find display or encoder",
        "SUNSHINE_INPUT_FAILURE_PATTERN",
        "create libvirtualhid (keyboard|mouse) failed",
        "wait_for_sunshine_capture_ready",
        "Sunshine capture is ready.",
        "Sunshine input is ready.",
        "--check-sunshine-log",
        "--check-sunshine-input-log",
        "--wait-capture-ready-only",
        "ensure_japanese_input",
        "Kotoeri.RomajiTyping",
        // A newly written input source only becomes selectable when the
        // per-user input source agent reloads it.
        "TextInputMenuAgent",
        "select-input-source.m",
        "sunlight-select-input",
        "select_jis_input",
        "Kotoeri.RomajiTyping.Japanese",
    ] {
        assert!(
            script.contains(required),
            "server installer is missing capture verification: {required}"
        );
    }

    let ordering = [
        "Press Enter after granting both permissions",
        "launchctl kickstart -k \"gui/${TARGET_UID}/com.lizardbyte.sunshine\"",
        "wait_for_sunshine_capture_ready",
        "Sunshine input is ready.",
        "Press Enter after pairing completes",
    ];
    for forbidden in [
        "install-libvirtualhid.sh --check",
        "sudo launchctl kickstart -k system/dev.lizardbyte.app.libvirtualhid",
        "Start it with:",
        "Restart it with:",
        // The whole appended launchd log must never be rescanned for input
        // failures: earlier boots' warnings are permanent and would fail
        // every healthy restart (2026-12-12 false failure).
        "check_sunshine_input_log \"${SUNSHINE_LOG}\"",
        // Gamepad warnings are logged by every healthy boot and Sunlight
        // never uses gamepads; treating them as input failures was the
        // 2026-12-12 Mac Studio false failure. The failure pattern must
        // therefore never contain these gamepad-only tokens.
        "No gamepad input is available|gamepads",
    ] {
        assert!(
            !script.contains("SUNSHINE_INPUT_FAILURE_PATTERN=")
                || !script
                    .split("SUNSHINE_INPUT_FAILURE_PATTERN=")
                    .nth(1)
                    .unwrap_or("")
                    .contains("No gamepad input is available|gamepads"),
            "input failure pattern must not contain gamepad warnings: {forbidden}"
        );
        continue;
    }
    for forbidden in [
        "install-libvirtualhid.sh --check",
        "sudo launchctl kickstart -k system/dev.lizardbyte.app.libvirtualhid",
        "Start it with:",
        "Restart it with:",
        "check_sunshine_input_log \"${SUNSHINE_LOG}\"",
        // The client forwards the kana key as itself, so the installer must
        // not rewrite the user's input-source hotkeys any more.
        "com.apple.symbolichotkeys",
    ] {
        assert!(
            !script.contains(forbidden),
            "server installer must repair input itself, not print: {forbidden}"
        );
    }
    let mut cursor = 0;
    for needle in ordering {
        let found = script[cursor..]
            .find(needle)
            .map(|offset| cursor + offset)
            .unwrap_or_else(|| panic!("server installer is missing in order: {needle}"));
        cursor = found + needle.len();
    }
}

// @verifies C018
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c018_readme_documents_the_three_setup_paths() {
    let readme = fs::read_to_string("README.md").expect("README");
    for required in [
        "setup-sunlight.sh",
        "setup-local-e2e.sh",
        "install-sunshine.sh",
        "libvirtualhid",
        "TCC",
        "MacBook Pro",
        "Mac Studio",
        "does not daemonize",
        "v2026.1209.17.19",
        "SHA-256",
        "--request-tcc",
        "Sunshine capture is ready.",
        "Sunshine input is ready.",
        "No screen capture permission",
        "/opt/homebrew/bin/sunshine",
        "VirtualHIDBroker",
        "single entry point",
        "keyboard = enabled",
        "mouse = enabled",
    ] {
        assert!(readme.contains(required), "README is missing: {required}");
    }
}
