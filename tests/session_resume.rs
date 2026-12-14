mod support;

use sunlight_client::identity::ClientIdentity;
use sunlight_client::sunshine_api::{
    HostEndpoint, PinnedCertificates, SessionGeometry, TlsTrust, resume_or_launch_desktop,
};

// @verifies C025
#[tokio::test]
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
// [::TICKET::] PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-2 --for-spec --no-implementation-order`.
async fn c025_resume_rejection_falls_back_to_cancel_then_launch() -> Result<(), String> {
    let certificate = support::generate_cert("Sunshine Gamestream Host")?;
    let server = support::MockSunshine::start(&certificate, "server-1", 1, 1)?;
    let identity = ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
    let endpoint = HostEndpoint {
        ip: "127.0.0.1".to_string(),
        https_port: server.port,
        http_port: server.port,
        web_port: server.port,
    };
    let trust = TlsTrust::Pinned(PinnedCertificates::new([certificate.cert_pem.clone()]));

    let launch = resume_or_launch_desktop(
        &endpoint,
        &identity,
        &trust,
        SessionGeometry {
            width: 1920,
            height: 1080,
            fps: 30,
        },
        1,
    )
    .await
    .map_err(|error| error.to_string())?;

    assert_eq!(launch.rtsp_session_url, "rtsp://127.0.0.1:48010");
    let log = server.request_log();
    let position = |path: &str| log.iter().position(|entry| entry == path);
    let resume = position("/resume").ok_or_else(|| format!("missing /resume in {log:?}"))?;
    let cancel = position("/cancel").ok_or_else(|| format!("missing /cancel in {log:?}"))?;
    let launch = position("/launch").ok_or_else(|| format!("missing /launch in {log:?}"))?;
    assert!(
        resume < cancel && cancel < launch,
        "resume, cancel, and launch must run in that order: {log:?}"
    );
    Ok(())
}
