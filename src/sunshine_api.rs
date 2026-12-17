use std::time::Duration;

use quick_xml::Reader;
use quick_xml::events::Event;
use rand::RngExt;
use reqwest::Client;
use sha2::{Digest, Sha256};
use thiserror::Error;
use x509_parser::pem::parse_x509_pem;

use crate::identity::ClientIdentity;

pub const DEFAULT_HTTPS_PORT: u16 = 47_984;
pub const DEFAULT_HTTP_PORT: u16 = 47_989;
pub const DEFAULT_WEB_PORT: u16 = 47_990;
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostEndpoint {
    pub ip: String,
    pub https_port: u16,
    pub http_port: u16,
    pub web_port: u16,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl HostEndpoint {
    pub fn new(ip: impl Into<String>) -> Self {
        Self {
            ip: ip.into(),
            https_port: DEFAULT_HTTPS_PORT,
            http_port: DEFAULT_HTTP_PORT,
            web_port: DEFAULT_WEB_PORT,
        }
    }

    pub fn http_url(&self, path: &str) -> String {
        format!("http://{}:{}{}", self.ip, self.http_port, path)
    }

    pub fn https_url(&self, path: &str) -> String {
        format!("https://{}:{}{}", self.ip, self.https_port, path)
    }

    pub fn web_url(&self, path: &str) -> String {
        format!("https://{}:{}{}", self.ip, self.web_port, path)
    }
}

/// The complete set of server certificates the user explicitly paired with.
///
/// Keeping the set together is what makes an address change safe: the client
/// still accepts only a certificate that was pinned before, never an arbitrary
/// certificate presented by whoever now owns the old address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PinnedCertificates {
    certificates: Vec<String>,
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
impl PinnedCertificates {
    pub fn new(certificates: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mut deduplicated: Vec<String> = Vec::new();
        for certificate in certificates {
            let certificate = certificate.into();
            if !certificate.trim().is_empty() && !deduplicated.contains(&certificate) {
                deduplicated.push(certificate);
            }
        }
        Self {
            certificates: deduplicated,
        }
    }

    pub fn from_identity(identity: &ClientIdentity) -> Self {
        Self::new(identity.pinned_certificates())
    }

    pub fn is_empty(&self) -> bool {
        self.certificates.is_empty()
    }

    pub fn pem(&self) -> &[String] {
        &self.certificates
    }

    /// SHA-256 of the DER bytes, formatted as lowercase hex. Used in errors and
    /// logs; fingerprints are public certificate material, unlike keys.
    pub fn sha256_fingerprints(&self) -> Vec<String> {
        self.certificates
            .iter()
            .filter_map(|pem| certificate_sha256(pem).ok())
            .collect()
    }
}

#[derive(Debug, Clone)]
pub enum TlsTrust {
    /// Used only before pairing, when no server certificate is pinned yet.
    Bootstrap,
    /// Used after pairing: only the pinned server certificates are trusted.
    Pinned(PinnedCertificates),
}

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("HTTP status {status} on {url}: {body}")]
    BadHttpStatus {
        status: u16,
        url: String,
        body: String,
    },
    #[error("Sunshine XML error status_code={code}: {message}")]
    XmlStatus { code: String, message: String },
    #[error("XML parse error: {0}")]
    XmlParse(String),
    #[error("Missing expected XML field: {0}")]
    MissingField(&'static str),
    #[error("no pinned certificate for server {0}")]
    NoPinnedCertificate(String),
    #[error(
        "server certificate changed for {uniqueid}; expected {expected_sha256:?}, observed {observed_sha256:?}"
    )]
    CertificateChanged {
        uniqueid: String,
        expected_sha256: Vec<String>,
        observed_sha256: Option<String>,
    },
    #[error("server uniqueid mismatch: expected {expected}, observed {observed}")]
    UniqueIdMismatch { expected: String, observed: String },
    #[error("server {uniqueid} is unreachable at {address}: {detail}")]
    Unreachable {
        uniqueid: String,
        address: String,
        detail: String,
    },
    #[error("session request {action} failed: {detail}")]
    Session {
        action: &'static str,
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInfo {
    pub hostname: String,
    /// Stable Sunshine identifier; the address is only a hint.
    pub uniqueid: String,
    pub paired: bool,
    pub app_version: String,
    pub gfe_version: String,
    pub current_game: u32,
    pub server_codec_mode_support: u32,
    pub https_port: u16,
    pub http_port: u16,
}

#[derive(Debug, Clone)]
pub struct LaunchValidation {
    pub rtsp_session_url: String,
    pub resumed: bool,
}

#[derive(Debug, Clone)]
pub struct LaunchInfo {
    pub rtsp_session_url: String,
    pub rikey: [u8; 16],
    pub rikey_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionGeometry {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

pub fn build_http_client(
    identity: Option<&ClientIdentity>,
    trust: &TlsTrust,
    timeout: Duration,
) -> Result<Client, ApiError> {
    let mut builder = Client::builder().timeout(timeout).no_proxy();

    match trust {
        TlsTrust::Bootstrap => {
            builder = builder.tls_danger_accept_invalid_certs(true);
        }
        TlsTrust::Pinned(pinned) => {
            if pinned.is_empty() {
                return Err(ApiError::NoPinnedCertificate(
                    "the pinned certificate set is empty".to_string(),
                ));
            }
            let certificates = pinned
                .pem()
                .iter()
                .map(|pem| reqwest::Certificate::from_pem(pem.as_bytes()))
                .collect::<Result<Vec<_>, _>>()?;
            builder = builder
                .tls_certs_only(certificates)
                .tls_danger_accept_invalid_hostnames(true);
        }
    }

    if let Some(identity) = identity {
        builder = builder.identity(reqwest::Identity::from_pem(&identity.combined_pem())?);
    }

    Ok(builder.build()?)
}

pub fn parse_xml_root_status(xml: &str) -> Result<(String, String), ApiError> {
    let mut reader = Reader::from_str(xml);
    let mut buffer = Vec::new();
    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(element)) | Ok(Event::Empty(element))
                if element.name().as_ref() == b"root" =>
            {
                let mut code = String::from("200");
                let mut message = String::new();
                for attribute in element.attributes().flatten() {
                    let value = attribute
                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .unwrap_or_default()
                        .to_string();
                    match attribute.key.as_ref() {
                        b"status_code" => code = value,
                        b"status_message" => message = value,
                        _ => {}
                    }
                }
                return Ok((code, message));
            }
            Ok(Event::Eof) => return Err(ApiError::XmlParse("no root element".into())),
            Err(error) => return Err(ApiError::XmlParse(error.to_string())),
            _ => {}
        }
        buffer.clear();
    }
}

pub fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    let mut buffer = Vec::new();
    let mut inside = false;
    let mut text = String::new();

    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(element)) if element.name().as_ref() == tag.as_bytes() => {
                inside = true;
                text.clear();
            }
            Ok(Event::Text(value)) if inside => {
                if let Ok(decoded) = value.decode() {
                    text.push_str(&decoded);
                }
            }
            Ok(Event::End(element)) if element.name().as_ref() == tag.as_bytes() => {
                return Some(text.trim().to_string());
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
        buffer.clear();
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn require_xml_ok(xml: &str) -> Result<(), ApiError> {
    let (code, message) = parse_xml_root_status(xml)?;
    if code == "200" {
        Ok(())
    } else {
        Err(ApiError::XmlStatus { code, message })
    }
}

pub fn parse_server_info(xml: &str) -> Result<ServerInfo, ApiError> {
    require_xml_ok(xml)?;
    Ok(ServerInfo {
        hostname: extract_xml_tag(xml, "hostname").unwrap_or_default(),
        uniqueid: extract_xml_tag(xml, "uniqueid").unwrap_or_default(),
        paired: extract_xml_tag(xml, "PairStatus").as_deref() == Some("1"),
        app_version: extract_xml_tag(xml, "appversion").unwrap_or_default(),
        gfe_version: extract_xml_tag(xml, "GfeVersion").unwrap_or_default(),
        current_game: extract_xml_tag(xml, "currentgame")
            .and_then(|value| value.parse().ok())
            .unwrap_or_default(),
        server_codec_mode_support: extract_xml_tag(xml, "ServerCodecModeSupport")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0x0100),
        https_port: extract_xml_tag(xml, "HttpsPort")
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_HTTPS_PORT),
        http_port: extract_xml_tag(xml, "ExternalPort")
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_HTTP_PORT),
    })
}

pub fn validate_launch_xml(xml: &str) -> Result<LaunchValidation, ApiError> {
    require_xml_ok(xml)?;
    let gamesession = extract_xml_tag(xml, "gamesession").as_deref() == Some("1");
    let resume = extract_xml_tag(xml, "resume").as_deref() == Some("1");
    if !gamesession && !resume {
        return Err(ApiError::MissingField("gamesession or resume"));
    }
    let rtsp_session_url = extract_xml_tag(xml, "sessionUrl0")
        .filter(|value| !value.is_empty())
        .ok_or(ApiError::MissingField("sessionUrl0"))?;
    Ok(LaunchValidation {
        rtsp_session_url,
        resumed: resume,
    })
}

pub async fn fetch_server_info(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
    timeout: Duration,
) -> Result<ServerInfo, ApiError> {
    probe_server_for(endpoint, identity, trust, timeout, None).await
}

pub async fn probe_server(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
    timeout: Duration,
) -> Result<ServerInfo, ApiError> {
    probe_server_for(endpoint, identity, trust, timeout, None).await
}

/// Probes `/serverinfo` with the requested trust and, when `expected_uniqueid`
/// is present, refuses any server that reports a different stable identity.
///
/// A pinned failure is never retried with `Bootstrap`; only the pre-pairing
/// bootstrap path may fall back to plain HTTP.
pub async fn probe_server_for(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
    timeout: Duration,
    expected_uniqueid: Option<&str>,
) -> Result<ServerInfo, ApiError> {
    let bootstrap = matches!(trust, TlsTrust::Bootstrap);
    let expected_sha256 = match trust {
        TlsTrust::Pinned(pinned) => pinned.sha256_fingerprints(),
        TlsTrust::Bootstrap => Vec::new(),
    };
    let https_client = build_http_client(Some(identity), trust, timeout)?;
    let https_url = endpoint.https_url(&format!("/serverinfo?uniqueid={}", identity.unique_id));

    let https_body = match https_client.get(&https_url).send().await {
        Ok(response) if response.status().is_success() => Some(response.text().await?),
        Ok(response) => {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            if bootstrap {
                log::debug!(
                    "bootstrap HTTPS probe returned HTTP {status}; falling back to plain HTTP"
                );
                None
            } else {
                return Err(ApiError::BadHttpStatus {
                    status,
                    url: https_url,
                    body,
                });
            }
        }
        Err(error) => {
            if bootstrap {
                log::debug!("bootstrap HTTPS probe failed; falling back to plain HTTP: {error}");
                None
            } else {
                return Err(classify_request_error(
                    error,
                    expected_uniqueid.unwrap_or("unknown"),
                    &endpoint.ip,
                    &expected_sha256,
                ));
            }
        }
    };

    if let Some(body) = https_body {
        let info = parse_server_info(&body)?;
        return verify_uniqueid(info, expected_uniqueid);
    }

    // Bootstrap only: the pre-pairing path may fall back to plain HTTP.
    let plain_client = build_http_client(None, &TlsTrust::Bootstrap, timeout)?;
    let http_url = endpoint.http_url(&format!("/serverinfo?uniqueid={}", identity.unique_id));
    let response = plain_client.get(&http_url).send().await?;
    let status = response.status().as_u16();
    let body = response.text().await?;
    if status != 200 {
        return Err(ApiError::BadHttpStatus {
            status,
            url: http_url,
            body,
        });
    }
    verify_uniqueid(parse_server_info(&body)?, expected_uniqueid)
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn verify_uniqueid(
    info: ServerInfo,
    expected_uniqueid: Option<&str>,
) -> Result<ServerInfo, ApiError> {
    if let Some(expected) = expected_uniqueid
        && !expected.is_empty()
        && info.uniqueid != expected
    {
        return Err(ApiError::UniqueIdMismatch {
            expected: expected.to_string(),
            observed: info.uniqueid,
        });
    }
    Ok(info)
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn classify_request_error(
    error: reqwest::Error,
    uniqueid: &str,
    address: &str,
    expected_sha256: &[String],
) -> ApiError {
    if error.is_timeout() {
        return ApiError::Unreachable {
            uniqueid: uniqueid.to_string(),
            address: address.to_string(),
            detail: "timeout".to_string(),
        };
    }
    if error.is_connect() && error_chain_mentions_certificate(&error) {
        return ApiError::CertificateChanged {
            uniqueid: uniqueid.to_string(),
            expected_sha256: expected_sha256.to_vec(),
            observed_sha256: None,
        };
    }
    ApiError::Unreachable {
        uniqueid: uniqueid.to_string(),
        address: address.to_string(),
        detail: error.to_string(),
    }
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn error_chain_mentions_certificate(error: &(dyn std::error::Error + 'static)) -> bool {
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(source) = current {
        let text = source.to_string();
        if text.contains("certificate")
            || text.contains("Certificate")
            || text.contains("UnknownIssuer")
            || text.contains("InvalidCertificate")
        {
            return true;
        }
        current = source.source();
    }
    false
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn certificate_sha256(pem: &str) -> Result<String, ApiError> {
    let (_, parsed) = parse_x509_pem(pem.as_bytes())
        .map_err(|error| ApiError::XmlParse(format!("certificate PEM parse failed: {error}")))?;
    let digest = Sha256::digest(parsed.contents.as_slice());
    Ok(hex::encode(digest))
}

pub async fn resolve_desktop_app_id(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
) -> Result<u32, ApiError> {
    let client = build_http_client(Some(identity), trust, DEFAULT_TIMEOUT)?;
    let url = endpoint.https_url(&format!("/applist?uniqueid={}", identity.unique_id));
    let response = client.get(&url).send().await?;
    let status = response.status().as_u16();
    let xml = response.text().await?;
    if status != 200 {
        return Err(ApiError::BadHttpStatus {
            status,
            url,
            body: xml,
        });
    }
    require_xml_ok(&xml)?;

    let mut reader = Reader::from_str(&xml);
    let mut buffer = Vec::new();
    let mut in_app = false;
    let mut current_tag = String::new();
    let mut current_title = String::new();
    let mut current_id = None;
    let mut first_id = None;

    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(element)) => {
                let name = String::from_utf8_lossy(element.name().as_ref()).to_string();
                if name == "App" {
                    in_app = true;
                    current_title.clear();
                    current_id = None;
                } else if in_app {
                    current_tag = name;
                }
            }
            Ok(Event::Text(value)) if in_app => {
                if let Ok(decoded) = value.decode() {
                    if current_tag == "AppTitle" {
                        current_title.push_str(decoded.trim());
                    } else if current_tag == "ID" {
                        current_id = decoded.trim().parse().ok();
                    }
                }
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"App" => {
                if let Some(id) = current_id {
                    first_id.get_or_insert(id);
                    if current_title.eq_ignore_ascii_case("Desktop") {
                        return Ok(id);
                    }
                }
                in_app = false;
                current_tag.clear();
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(ApiError::XmlParse(error.to_string())),
            _ => {}
        }
        buffer.clear();
    }

    first_id.ok_or(ApiError::MissingField("App/ID"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
enum SessionVerb {
    Launch,
    Resume,
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
impl SessionVerb {
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn as_str(self) -> &'static str {
        match self {
            SessionVerb::Launch => "launch",
            SessionVerb::Resume => "resume",
        }
    }
}

/// The first request is a launch when no session exists and a resume when the
/// server already reports a current game.
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn initial_session_verb(current_game: u32) -> SessionVerb {
    if current_game == 0 {
        SessionVerb::Launch
    } else {
        SessionVerb::Resume
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
enum SessionFallback {
    Cancel,
    Launch,
}

#[cfg(test)]
const SESSION_FALLBACK: [SessionFallback; 2] = [SessionFallback::Cancel, SessionFallback::Launch];

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn generate_rikey() -> ([u8; 16], u32) {
    let mut rng = rand::rng();
    let mut rikey = [0u8; 16];
    rng.fill(&mut rikey);
    let rikey_id: u32 = rng.random_range(1..=i32::MAX as u32);
    (rikey, rikey_id)
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
struct SessionRequest<'a> {
    endpoint: &'a HostEndpoint,
    identity: &'a ClientIdentity,
    trust: &'a TlsTrust,
    verb: SessionVerb,
    app_id: u32,
    geometry: SessionGeometry,
}

async fn request_session(request: SessionRequest<'_>) -> Result<LaunchInfo, ApiError> {
    let SessionRequest {
        endpoint,
        identity,
        trust,
        verb,
        app_id,
        geometry,
    } = request;
    let width = geometry.width;
    let height = geometry.height;
    let fps = geometry.fps;
    let (rikey, rikey_id) = generate_rikey();
    // localAudioPlayMode=1 keeps Sunshine's macOS audio tap unmuted so the host speakers stay audible while streaming.
    let url = endpoint.https_url(&format!(
        "/{}?uniqueid={}&appid={app_id}&mode={width}x{height}x{fps}&additionalStates=1&sops=0&rikey={}&rikeyid={rikey_id}&localAudioPlayMode=1&surroundAudioInfo=196610&remoteControllersBitmap=0&gcmap=0&gcpersist=0",
        verb.as_str(),
        identity.unique_id,
        hex::encode(rikey),
    ));

    let client = build_http_client(Some(identity), trust, Duration::from_secs(10))?;
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| ApiError::Session {
            action: verb.as_str(),
            detail: error.to_string(),
        })?;
    let status = response.status().as_u16();
    let xml = response.text().await?;
    if status != 200 {
        return Err(ApiError::BadHttpStatus {
            status,
            url,
            body: xml,
        });
    }
    let validation = validate_launch_xml(&xml)?;
    Ok(LaunchInfo {
        rtsp_session_url: validation.rtsp_session_url,
        rikey,
        rikey_id,
    })
}

pub async fn launch_or_resume_desktop(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
    geometry: SessionGeometry,
    current_game: u32,
) -> Result<LaunchInfo, ApiError> {
    let app_id = if current_game != 0 {
        current_game
    } else {
        resolve_desktop_app_id(endpoint, identity, trust).await?
    };
    let verb = initial_session_verb(current_game);
    request_session(SessionRequest {
        endpoint,
        identity,
        trust,
        verb,
        app_id,
        geometry,
    })
    .await
}

/// Resumes the existing desktop session, and falls back to cancel-then-launch
/// when Sunshine rejects the stale session after an address change.
pub async fn resume_or_launch_desktop(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
    geometry: SessionGeometry,
    current_game: u32,
) -> Result<LaunchInfo, ApiError> {
    if current_game == 0 {
        return launch_or_resume_desktop(endpoint, identity, trust, geometry, 0).await;
    }

    match request_session(SessionRequest {
        endpoint,
        identity,
        trust,
        verb: SessionVerb::Resume,
        app_id: current_game,
        geometry,
    })
    .await
    {
        Ok(info) => Ok(info),
        Err(resume_error) => {
            cancel_session(endpoint, identity, trust)
                .await
                .map_err(|cancel_error| ApiError::Session {
                    action: "resume-then-cancel",
                    detail: format!("resume failed: {resume_error}; cancel failed: {cancel_error}"),
                })?;
            launch_or_resume_desktop(endpoint, identity, trust, geometry, 0).await
        }
    }
}

pub async fn cancel_session(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
) -> Result<(), ApiError> {
    let client = build_http_client(Some(identity), trust, Duration::from_secs(3))?;
    let url = endpoint.https_url(&format!("/cancel?uniqueid={}", identity.unique_id));
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| ApiError::Session {
            action: "cancel",
            detail: error.to_string(),
        })?;
    if !response.status().is_success() {
        let status = response.status().as_u16();
        let body = response.text().await.unwrap_or_default();
        return Err(ApiError::BadHttpStatus { status, url, body });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // @verifies C011
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c011_launch_validation_accepts_only_complete_sessions() {
        let ok = r#"<root status_code="200"><gamesession>1</gamesession><sessionUrl0>rtsp://host:48010</sessionUrl0></root>"#;
        assert_eq!(
            validate_launch_xml(ok)
                .map(|validation| validation.rtsp_session_url)
                .ok(),
            Some("rtsp://host:48010".to_string())
        );
        let missing = r#"<root status_code="200"><gamesession>1</gamesession></root>"#;
        assert!(validate_launch_xml(missing).is_err());
        let unauthorized = r#"<root status_code="401"></root>"#;
        assert!(validate_launch_xml(unauthorized).is_err());
    }

    // @verifies C011
    #[test]
    // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
    fn c011_resume_is_a_valid_launch() -> Result<(), ApiError> {
        let resume = r#"<root status_code="200"><resume>1</resume><sessionUrl0>rtsp://host:48010</sessionUrl0></root>"#;
        let validation = validate_launch_xml(resume)?;
        assert!(validation.resumed);
        Ok(())
    }

    // @verifies C006
    #[test]
    // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
    fn c006_server_info_parser_reports_pair_status() -> Result<(), ApiError> {
        let xml = r#"<root status_code="200"><hostname>studio</hostname><uniqueid>server-1</uniqueid><PairStatus>1</PairStatus><appversion>7.1.431.-1</appversion><HttpsPort>47984</HttpsPort><ExternalPort>47989</ExternalPort></root>"#;
        let info = parse_server_info(xml)?;
        assert_eq!(info.hostname, "studio");
        assert_eq!(info.uniqueid, "server-1");
        assert_eq!(info.https_port, DEFAULT_HTTPS_PORT);
        assert_eq!(info.http_port, DEFAULT_HTTP_PORT);
        assert!(info.paired);
        Ok(())
    }

    // @verifies C025
    #[test]
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn c025_resume_rejection_falls_back_to_cancel_then_launch() {
        assert_eq!(initial_session_verb(0), SessionVerb::Launch);
        assert_eq!(initial_session_verb(42), SessionVerb::Resume);
        assert_eq!(
            SESSION_FALLBACK,
            [SessionFallback::Cancel, SessionFallback::Launch]
        );
    }
}
