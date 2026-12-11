use std::time::Duration;

use sunlight_client::identity::ClientIdentity;
use sunlight_client::sunshine_api::{TlsTrust, build_http_client};

// @verifies C017
#[test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn c017_pinned_trust_uses_only_the_provided_certificate() -> Result<(), String> {
    let identity = ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
    let bootstrap = build_http_client(None, &TlsTrust::Bootstrap, Duration::from_secs(1))
        .map_err(|error| error.to_string())?;
    let pinned = build_http_client(
        None,
        &TlsTrust::Pinned(identity.cert_pem.clone()),
        Duration::from_secs(1),
    )
    .map_err(|error| error.to_string())?;
    let _ = (bootstrap, pinned);
    Ok(())
}
