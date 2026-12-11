use std::time::Duration;

use quick_xml::Reader;
use quick_xml::events::Event;
use rand::RngExt;
use reqwest::Client;
use thiserror::Error;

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

#[derive(Debug, Clone)]
pub enum TlsTrust {
    /// Used only before pairing, when no server certificate is pinned yet.
    Bootstrap,
    /// Used after pairing: only the pinned server certificate is trusted.
    Pinned(String),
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
}

#[derive(Debug, Clone)]
pub struct ServerInfo {
    pub hostname: String,
    pub paired: bool,
    pub app_version: String,
    pub gfe_version: String,
    pub current_game: u32,
    pub server_codec_mode_support: u32,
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
        TlsTrust::Pinned(cert_pem) => {
            let certificate = reqwest::Certificate::from_pem(cert_pem.as_bytes())?;
            builder = builder
                .tls_certs_only([certificate])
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
        paired: extract_xml_tag(xml, "PairStatus").as_deref() == Some("1"),
        app_version: extract_xml_tag(xml, "appversion").unwrap_or_default(),
        gfe_version: extract_xml_tag(xml, "GfeVersion").unwrap_or_default(),
        current_game: extract_xml_tag(xml, "currentgame")
            .and_then(|value| value.parse().ok())
            .unwrap_or_default(),
        server_codec_mode_support: extract_xml_tag(xml, "ServerCodecModeSupport")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0x0100),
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
    let bootstrap = matches!(trust, TlsTrust::Bootstrap);
    let https_client = build_http_client(Some(identity), trust, timeout)?;
    let https_url = endpoint.https_url(&format!("/serverinfo?uniqueid={}", identity.unique_id));
    let https_body = match https_client.get(&https_url).send().await {
        Ok(response) if response.status().is_success() => Some(response.text().await?),
        _ => None,
    };
    if let Some(body) = https_body {
        match parse_server_info(&body) {
            Ok(info) => return Ok(info),
            Err(error) if bootstrap => {
                log::debug!("paired HTTPS probe was rejected; falling back to plain HTTP: {error}");
            }
            Err(error) => return Err(error),
        }
    } else if !bootstrap {
        return Err(ApiError::XmlStatus {
            code: String::from("unavailable"),
            message: String::from("pinned HTTPS probe failed"),
        });
    }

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
    parse_server_info(&body)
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

pub async fn launch_or_resume_desktop(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
    width: u32,
    height: u32,
    fps: u32,
    current_game: u32,
) -> Result<LaunchInfo, ApiError> {
    let app_id = if current_game != 0 {
        current_game
    } else {
        resolve_desktop_app_id(endpoint, identity, trust).await?
    };

    let (rikey, rikey_id) = {
        let mut rng = rand::rng();
        let mut rikey = [0u8; 16];
        rng.fill(&mut rikey);
        let rikey_id: u32 = rng.random_range(1..=i32::MAX as u32);
        (rikey, rikey_id)
    };
    let verb = if current_game == app_id {
        "resume"
    } else {
        "launch"
    };
    let url = endpoint.https_url(&format!(
        "/{verb}?uniqueid={}&appid={app_id}&mode={width}x{height}x{fps}&additionalStates=1&sops=0&rikey={}&rikeyid={rikey_id}&localAudioPlayMode=0&surroundAudioInfo=196610&remoteControllersBitmap=0&gcmap=0&gcpersist=0",
        identity.unique_id,
        hex::encode(rikey),
    ));

    let client = build_http_client(Some(identity), trust, Duration::from_secs(10))?;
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
    let validation = validate_launch_xml(&xml)?;
    Ok(LaunchInfo {
        rtsp_session_url: validation.rtsp_session_url,
        rikey,
        rikey_id,
    })
}

pub async fn cancel_session(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
    trust: &TlsTrust,
) -> Result<(), ApiError> {
    let client = build_http_client(Some(identity), trust, Duration::from_secs(3))?;
    let url = endpoint.https_url(&format!("/cancel?uniqueid={}", identity.unique_id));
    let _ = client.get(&url).send().await;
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
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c011_resume_is_a_valid_launch() {
        let resume = r#"<root status_code="200"><resume>1</resume><sessionUrl0>rtsp://host:48010</sessionUrl0></root>"#;
        let validation = validate_launch_xml(resume).expect("resume");
        assert!(validation.resumed);
    }

    // @verifies C006
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c006_server_info_parser_reports_pair_status() {
        let xml = r#"<root status_code="200"><hostname>studio</hostname><PairStatus>1</PairStatus><appversion>7.1.431.-1</appversion></root>"#;
        let info = parse_server_info(xml).expect("server info");
        assert_eq!(info.hostname, "studio");
        assert!(info.paired);
    }
}
