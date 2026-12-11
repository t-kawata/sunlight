use aes::Aes128;
use aes::cipher::{BlockCipherEncrypt, KeyInit};

// @verifies C001
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c001_build_and_dependency_contract() {
    let manifest = include_str!("../Cargo.toml");
    let release_version = include_str!("../VERSION.json");
    let build_script = include_str!("../build.rs");
    let cli_source = include_str!("../src/cli.rs");
    assert!(manifest.contains("font8x8 = \"0.3.1\""));
    assert!(manifest.contains("edition = \"2024\""));
    assert!(manifest.contains("[[bin]]"));
    assert!(manifest.contains("name = \"sunlight\""));
    assert!(manifest.contains("path = \"src/main.rs\""));
    assert!(
        release_version.contains("\"version\": \"0.0.3\""),
        "VERSION.json must remain the source of the release version"
    );
    assert!(
        build_script.contains("cargo:rustc-env=SUNLIGHT_VERSION="),
        "build.rs must publish VERSION.json as SUNLIGHT_VERSION"
    );
    assert!(
        cli_source.contains("version = env!(\"SUNLIGHT_VERSION\")"),
        "the CLI version must come from build.rs and VERSION.json"
    );

    let key = [0x11u8; 16];
    let cipher = Aes128::new((&key).into());
    let mut block = aes::cipher::Array::from([0x42u8; 16]);
    let before = block;
    cipher.encrypt_block(&mut block);
    assert_ne!(block.as_slice(), before.as_slice());
}
