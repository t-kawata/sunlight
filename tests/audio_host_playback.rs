mod support;

use sunlight_client::identity::ClientIdentity;
use sunlight_client::sunshine_api::{
    HostEndpoint, PinnedCertificates, SessionGeometry, TlsTrust, launch_or_resume_desktop,
    resume_or_launch_desktop,
};

fn query_value<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    let (_, query) = url.split_once('?')?;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then_some(value)
    })
}

fn session_urls(log: &[String]) -> Vec<&String> {
    log.iter()
        .filter(|entry| {
            let Some((path, _)) = entry.split_once('?') else {
                return false;
            };
            path == "/launch" || path == "/resume"
        })
        .collect()
}

fn assert_host_audio_stays_audible(urls: &[String]) -> Result<(), String> {
    let sessions = session_urls(urls);
    if sessions.is_empty() {
        return Err(format!(
            "no launch or resume request was recorded: {urls:?}"
        ));
    }
    for url in sessions {
        let mode = query_value(url, "localAudioPlayMode")
            .ok_or_else(|| format!("missing localAudioPlayMode in {url}"))?;
        if mode != "1" {
            return Err(format!(
                "localAudioPlayMode must keep host audio unmuted (1), got {mode} in {url}"
            ));
        }
    }
    Ok(())
}

#[tokio::test]
async fn launch_keeps_mac_studio_speakers_audible() -> Result<(), String> {
    let certificate = support::generate_cert("Sunshine Gamestream Host")?;
    let server = support::MockSunshine::start(&certificate, "server-1", 1, 0)?;
    let identity = ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
    let endpoint = HostEndpoint {
        ip: "127.0.0.1".to_string(),
        https_port: server.port,
        http_port: server.port,
        web_port: server.port,
    };
    let trust = TlsTrust::Pinned(PinnedCertificates::new([certificate.cert_pem.clone()]));

    launch_or_resume_desktop(
        &endpoint,
        &identity,
        &trust,
        SessionGeometry {
            width: 1920,
            height: 1080,
            fps: 30,
        },
        0,
    )
    .await
    .map_err(|error| error.to_string())?;

    let log = server.request_log();
    if !log.iter().any(|entry| entry == "/launch") {
        return Err(format!("expected a /launch request, got {log:?}"));
    }
    assert_host_audio_stays_audible(&log)
}

#[tokio::test]
async fn resume_and_fallback_launch_keep_mac_studio_speakers_audible() -> Result<(), String> {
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

    resume_or_launch_desktop(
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

    let log = server.request_log();
    assert_host_audio_stays_audible(&log)?;
    let session_paths: Vec<&str> = session_urls(&log)
        .iter()
        .filter_map(|url| url.split('?').next())
        .collect();
    if session_paths != vec!["/resume", "/launch"] {
        return Err(format!(
            "expected resume then fallback launch, got {session_paths:?}"
        ));
    }
    Ok(())
}
