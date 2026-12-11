use std::fs;
use std::path::Path;

// @verifies C019
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c019_production_sources_have_no_unmarked_stubs_or_unwrap() {
    let source_dir = Path::new("src");
    let mut checked = 0usize;
    for entry in fs::read_dir(source_dir).expect("src directory") {
        let entry = entry.expect("directory entry");
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).expect("source file");
        assert!(
            !content.contains(".unwrap()"),
            "{} contains unwrap()",
            path.display()
        );
        assert!(
            !content.contains("[::STUB::]"),
            "{} contains an unresolved stub marker",
            path.display()
        );
        if path.file_name().and_then(|name| name.to_str()) != Some("limelight_ffi.rs") {
            let attribute_allow = ["#[", "allow("].concat();
            let inner_attribute_allow = ["#![", "allow("].concat();
            assert!(
                !content.contains(&attribute_allow) && !content.contains(&inner_attribute_allow),
                "{} contains an allow suppression outside generated FFI",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(
        checked >= 10,
        "expected the full module tree, checked {checked}"
    );
}
