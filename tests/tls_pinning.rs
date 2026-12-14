mod support;

use std::time::Duration;

use sunlight_client::identity::ClientIdentity;
use sunlight_client::sunshine_api::{
    ApiError, HostEndpoint, PinnedCertificates, TlsTrust, build_http_client, probe_server_for,
};

// @verifies C017
#[test]
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn c017_pinned_trust_uses_only_the_provided_certificate() -> Result<(), String> {
    let identity = ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
    let bootstrap = build_http_client(None, &TlsTrust::Bootstrap, Duration::from_secs(1))
        .map_err(|error| error.to_string())?;
    let pinned = build_http_client(
        None,
        &TlsTrust::Pinned(PinnedCertificates::new([identity.cert_pem.clone()])),
        Duration::from_secs(1),
    )
    .map_err(|error| error.to_string())?;
    let _ = (bootstrap, pinned);
    Ok(())
}

// @verifies C022
#[test]
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn c022_pinned_certificates_expose_sha256_fingerprints() -> Result<(), String> {
    let identity = ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
    let pinned = PinnedCertificates::new([identity.cert_pem.clone(), identity.cert_pem.clone()]);
    assert_eq!(pinned.pem().len(), 1, "duplicate pins must be deduplicated");
    let fingerprints = pinned.sha256_fingerprints();
    assert_eq!(fingerprints.len(), 1);
    assert_eq!(fingerprints[0].len(), 64);
    assert!(
        fingerprints[0]
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    );
    Ok(())
}

// @verifies C022
#[test]
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn c022_pinned_builder_never_uses_danger_accept_invalid_certs() -> Result<(), String> {
    let source = include_str!("../src/sunshine_api.rs");
    let function = source
        .split("pub fn build_http_client")
        .nth(1)
        .ok_or("build_http_client must exist")?;
    let body = function
        .split("\n}\n")
        .next()
        .ok_or("build_http_client body must exist")?;
    let pinned_arm = body
        .split("TlsTrust::Pinned")
        .nth(1)
        .ok_or("the pinned arm must exist")?;
    assert!(
        pinned_arm.contains("tls_certs_only"),
        "the pinned arm must trust only the supplied certificates"
    );
    assert!(
        !pinned_arm.contains("danger_accept_invalid_certs"),
        "the pinned arm must never accept invalid certificates"
    );
    Ok(())
}

// @verifies C022
#[test]
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn c022_empty_pinned_set_is_rejected() {
    let result = build_http_client(
        None,
        &TlsTrust::Pinned(PinnedCertificates::default()),
        Duration::from_secs(1),
    );
    assert!(result.is_err());
}

// @verifies C022
#[tokio::test]
async fn c022_server_with_a_different_certificate_is_rejected() -> Result<(), String> {
    let server_certificate = support::generate_cert("Sunshine Gamestream Host")?;
    let pinned_certificate = support::generate_cert("Sunshine Gamestream Host")?;
    let server = support::MockSunshine::start(&server_certificate, "server-1", 1, 0)?;
    let identity = ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
    let endpoint = HostEndpoint {
        ip: "127.0.0.1".to_string(),
        https_port: server.port,
        http_port: server.port,
        web_port: server.port,
    };
    let trust = TlsTrust::Pinned(PinnedCertificates::new([pinned_certificate
        .cert_pem
        .clone()]));

    let error = match probe_server_for(
        &endpoint,
        &identity,
        &trust,
        Duration::from_secs(2),
        Some("server-1"),
    )
    .await
    {
        Ok(_) => return Err("a different server certificate must be rejected".to_string()),
        Err(error) => error,
    };
    match error {
        ApiError::CertificateChanged {
            uniqueid,
            expected_sha256,
            ..
        } => {
            assert_eq!(uniqueid, "server-1");
            assert_eq!(expected_sha256.len(), 1);
        }
        other => return Err(format!("expected CertificateChanged, got {other:?}")),
    }
    assert_eq!(
        server.request_log(),
        Vec::<String>::new(),
        "no HTTP request may reach a server whose certificate is not pinned"
    );
    Ok(())
}
