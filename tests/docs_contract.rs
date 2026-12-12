use std::fs;
use std::process::Command;

// @verifies C018
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c018_documentation_and_scripts_have_no_markdown_autolinks() {
    for path in [
        "README.md",
        "install-sunshine.sh",
        "setup-sunlight.sh",
        "setup-local-e2e.sh",
        "install-libvirtualhid.sh",
        "tests/run_e2e.sh",
        "tests/test_installer_logic.sh",
        "docs/NEW.md",
    ] {
        let content = fs::read_to_string(path).expect("documentation file");
        assert!(
            !content.contains("](http"),
            "{path} contains a Markdown autolink in a URL"
        );
    }

    for script in [
        "install-sunshine.sh",
        "setup-sunlight.sh",
        "setup-local-e2e.sh",
        "install-libvirtualhid.sh",
        "tests/run_e2e.sh",
        "tests/test_installer_logic.sh",
    ] {
        let status = Command::new("bash")
            .arg("-n")
            .arg(script)
            .status()
            .expect("bash syntax check");
        assert!(status.success(), "{script} failed bash -n");
    }

    let hosts_text = fs::read_to_string("hosts.example.json").expect("hosts example");
    let readme = fs::read_to_string("README.md").expect("README");
    assert!(
        !readme.contains("~/.local/bin/sunlight-client"),
        "README still documents the removed sunlight-client binary"
    );
    let hosts: serde_json::Value =
        serde_json::from_str(&hosts_text).expect("hosts.example.json must be valid JSON");
    let entries = hosts.as_array().expect("hosts example must be an array");
    assert!(!entries.is_empty(), "hosts example must not be empty");
    for entry in entries {
        assert!(
            entry
                .get("ip")
                .and_then(|value| value.as_str())
                .is_some_and(|ip| !ip.is_empty()),
            "every host entry must have a non-empty ip"
        );
        if let Some(name) = entry.get("name") {
            assert!(
                name.as_str().is_some_and(|value| !value.is_empty()),
                "host name must be a non-empty string when present"
            );
        }
    }
}

#[test]
fn c019_readmes_document_doubled_kana_eisu_fallback() {
    let readme = fs::read_to_string("README.md").expect("README");
    assert!(
        readme.contains("doubled"),
        "README must document the doubled-kana Eisu fallback"
    );
    assert!(readme.contains("ABC"));

    let readme_ja = fs::read_to_string("README-JA.md").expect("README-JA");
    assert!(readme_ja.contains("2回"));
    assert!(readme_ja.contains("ABC"));
}

#[test]
fn c020_readmes_document_idr_refresh_default_of_800ms() {
    let readme = fs::read_to_string("README.md").expect("README");
    assert!(
        readme.contains("default 800"),
        "README must document the 800 ms IDR refresh default"
    );

    let readme_ja = fs::read_to_string("README-JA.md").expect("README-JA");
    assert!(
        readme_ja.contains("初期値800"),
        "README-JA must document the 800 ms IDR refresh default"
    );
}

#[test]
fn c003_readmes_document_headless_jis_keyboard_forcing() {
    let readme = fs::read_to_string("README.md").expect("README");
    assert!(
        readme.contains("no keyboard is connected"),
        "README must document that the installer forces JIS without a keyboard"
    );
    assert!(readme.contains("JIS"));

    let readme_ja = fs::read_to_string("README-JA.md").expect("README-JA");
    assert!(
        readme_ja.contains("キーボードが接続されていなくても"),
        "README-JA must document that the installer forces JIS without a keyboard"
    );
    assert!(readme_ja.contains("JIS"));
}
