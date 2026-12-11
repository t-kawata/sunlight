use serde_json::Value;

const DISPLAY_ID_PREFIX: &str = "DISPLAY_ID=";

/// Parses the helper stdout contract. Zero and malformed values fail closed.
pub fn parse_display_id(stdout: &str) -> Option<u32> {
    stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix(DISPLAY_ID_PREFIX))
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|value| *value > 0)
}

/// A signed-in Sunshine state file is not a paired state. Only a non-empty
/// named_devices array proves that at least one client completed pairing.
pub fn paired_state_has_devices(json: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(json) else {
        return false;
    };
    value
        .get("root")
        .and_then(|root| root.get("named_devices"))
        .and_then(Value::as_array)
        .is_some_and(|devices| !devices.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    // @verifies C002
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c002_display_id_is_positive_and_fails_closed() {
        assert_eq!(parse_display_id("DISPLAY_ID=42\n"), Some(42));
        assert_eq!(parse_display_id("DISPLAY_ID=0\n"), None);
        assert_eq!(parse_display_id("garbage\n"), None);
    }

    // @verifies C005
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c005_named_devices_gate() {
        assert!(!paired_state_has_devices(
            r#"{"root":{"named_devices":[]}}"#
        ));
        assert!(paired_state_has_devices(
            r#"{"root":{"named_devices":[{"name":"x"}]}}"#
        ));
        assert!(!paired_state_has_devices(
            r#"{"root":{"named_devices":""}}"#
        ));
        assert!(!paired_state_has_devices("not-json"));
    }
}
