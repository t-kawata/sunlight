use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use aes::Aes128;
use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{DerSignature, SigningKey};
use p256::pkcs8::DecodePrivateKey;
use rand::RngExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::task::JoinHandle;

use crate::identity::{ClientIdentity, IdentityError, PairedServerRecord};
use crate::sunshine_api::{
    ApiError, DEFAULT_TIMEOUT, HostEndpoint, PinnedCertificates, TlsTrust, extract_xml_tag,
    fetch_server_info, parse_xml_root_status,
};

const PAIRING_ID_HEX_LENGTH: usize = 32;
const PIN_RANGE_END: u32 = 10_000;
const PIN_POLL_ATTEMPTS: usize = 40;
const PIN_POLL_INTERVAL: Duration = Duration::from_millis(250);
const AES_BLOCK_SIZE: usize = 16;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

#[derive(Debug, Error)]
pub enum PairingError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("API error: {0}")]
    Api(#[from] ApiError),
    #[error("identity error: {0}")]
    Identity(#[from] IdentityError),
    #[error("protocol error at {phase}: {detail}")]
    Protocol { phase: &'static str, detail: String },
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("join error: {0}")]
    Join(#[from] tokio::task::JoinError),
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct PendingPairing {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub address: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PendingPairings {
    #[serde(default)]
    pub pairings: Vec<PendingPairing>,
}

pub trait PairingApi: Send + Sync {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn get(&self, url: String) -> BoxFuture<Result<String, PairingError>>;
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn post_json(
        &self,
        url: String,
        payload: serde_json::Value,
    ) -> BoxFuture<Result<(u16, String), PairingError>>;
}

pub struct HttpPairingApi {
    plain_client: reqwest::Client,
    mtls_client: reqwest::Client,
    basic_auth: Option<(String, String)>,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl HttpPairingApi {
    pub fn new(
        plain_client: reqwest::Client,
        mtls_client: reqwest::Client,
        basic_auth: Option<(String, String)>,
    ) -> Self {
        Self {
            plain_client,
            mtls_client,
            basic_auth,
        }
    }

    pub fn from_identity(
        identity: &ClientIdentity,
        admin: Option<(String, String)>,
    ) -> Result<Self, PairingError> {
        let plain_client = crate::sunshine_api::build_http_client(
            None,
            &crate::sunshine_api::TlsTrust::Bootstrap,
            Duration::from_secs(120),
        )?;
        let mtls_client = crate::sunshine_api::build_http_client(
            Some(identity),
            &crate::sunshine_api::TlsTrust::Bootstrap,
            Duration::from_secs(120),
        )?;
        Ok(Self::new(plain_client, mtls_client, admin))
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl PairingApi for HttpPairingApi {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn get(&self, url: String) -> BoxFuture<Result<String, PairingError>> {
        let client = if url.starts_with("https://") {
            self.mtls_client.clone()
        } else {
            self.plain_client.clone()
        };
        let auth = self.basic_auth.clone();
        Box::pin(async move {
            let mut request = client.get(&url);
            if let Some((user, password)) = auth {
                request = request.basic_auth(user, Some(password));
            }
            let response = request.send().await?;
            let status = response.status().as_u16();
            let body = response.text().await?;
            if status != 200 {
                return Err(PairingError::Protocol {
                    phase: "http_get",
                    detail: format!("HTTP {status} on {url}: {body}"),
                });
            }
            Ok(body)
        })
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn post_json(
        &self,
        url: String,
        payload: serde_json::Value,
    ) -> BoxFuture<Result<(u16, String), PairingError>> {
        let client = if url.starts_with("https://") {
            self.mtls_client.clone()
        } else {
            self.plain_client.clone()
        };
        let auth = self.basic_auth.clone();
        Box::pin(async move {
            let mut request = client.post(&url).json(&payload);
            if let Some((user, password)) = auth {
                request = request.basic_auth(user, Some(password));
            }
            let response = request.send().await?;
            let status = response.status().as_u16();
            let body = response.text().await?;
            Ok((status, body))
        })
    }
}

pub fn derive_aes_key(salt: &[u8; 16], pin: &str) -> [u8; 16] {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(pin.as_bytes());
    let digest = hasher.finalize();
    let mut key = [0u8; 16];
    key.copy_from_slice(&digest[..AES_BLOCK_SIZE]);
    key
}

pub fn aes128_ecb_encrypt(key: &[u8; 16], plaintext: &[u8]) -> Result<Vec<u8>, PairingError> {
    if !plaintext.len().is_multiple_of(AES_BLOCK_SIZE) {
        return Err(PairingError::Crypto(
            "plaintext is not 16-byte aligned".into(),
        ));
    }
    let cipher = Aes128::new(key.into());
    let mut output = plaintext.to_vec();
    for chunk in output.chunks_exact_mut(AES_BLOCK_SIZE) {
        let block = <&mut aes::cipher::Block<Aes128>>::try_from(chunk)
            .map_err(|_| PairingError::Crypto("invalid AES block".into()))?;
        cipher.encrypt_block(block);
    }
    Ok(output)
}

pub fn aes128_ecb_decrypt(key: &[u8; 16], ciphertext: &[u8]) -> Result<Vec<u8>, PairingError> {
    if !ciphertext.len().is_multiple_of(AES_BLOCK_SIZE) {
        return Err(PairingError::Crypto(
            "ciphertext is not 16-byte aligned".into(),
        ));
    }
    let cipher = Aes128::new(key.into());
    let mut output = ciphertext.to_vec();
    for chunk in output.chunks_exact_mut(AES_BLOCK_SIZE) {
        let block = <&mut aes::cipher::Block<Aes128>>::try_from(chunk)
            .map_err(|_| PairingError::Crypto("invalid AES block".into()))?;
        cipher.decrypt_block(block);
    }
    Ok(output)
}

pub fn sign_p256_der(key_pem: &str, data: &[u8]) -> Result<Vec<u8>, PairingError> {
    let signing_key = SigningKey::from_pkcs8_pem(key_pem)
        .map_err(|error| PairingError::Crypto(format!("PKCS8 key load failed: {error}")))?;
    let signature: DerSignature = signing_key.sign(data);
    Ok(signature.as_bytes().to_vec())
}

pub fn generate_pin() -> String {
    let mut rng = rand::rng();
    format!("{:04}", rng.random_range(0..PIN_RANGE_END))
}

pub fn parse_pending_pairings(body: &str) -> Result<Vec<PendingPairing>, PairingError> {
    let parsed: PendingPairings =
        serde_json::from_str(body).map_err(|error| PairingError::Protocol {
            phase: "api_pin_poll",
            detail: format!("invalid pairings JSON: {error}"),
        })?;
    Ok(parsed.pairings)
}

pub fn validate_pairing_id(pairing_id: &str) -> Result<(), PairingError> {
    if pairing_id.len() == PAIRING_ID_HEX_LENGTH
        && pairing_id.chars().all(|ch| ch.is_ascii_hexdigit())
    {
        Ok(())
    } else {
        Err(PairingError::Protocol {
            phase: "api_pin_poll",
            detail: format!("pairing id must be 32 hex characters: {pairing_id}"),
        })
    }
}

pub fn pin_post_payload(pairing_id: &str, pin: &str, name: &str) -> serde_json::Value {
    serde_json::json!({
        "pairing_id": pairing_id,
        "pin": pin,
        "name": name,
    })
}

/// Spawns the Sunshine PIN POST so it can run while phases 2 through 5 proceed.
pub fn spawn_pin_submission(
    api: Arc<dyn PairingApi>,
    url: String,
    payload: serde_json::Value,
) -> JoinHandle<Result<(u16, String), PairingError>> {
    tokio::spawn(async move { api.post_json(url, payload).await })
}

async fn find_pending_pairing(
    api: &Arc<dyn PairingApi>,
    endpoint: &HostEndpoint,
) -> Result<PendingPairing, PairingError> {
    let url = endpoint.web_url("/api/pin");
    for _ in 0..PIN_POLL_ATTEMPTS {
        let body = api.get(url.clone()).await?;
        let pending = parse_pending_pairings(&body)?;
        if let Some(first) = pending.into_iter().next() {
            validate_pairing_id(&first.id)?;
            return Ok(first);
        }
        tokio::time::sleep(PIN_POLL_INTERVAL).await;
    }
    Err(PairingError::Protocol {
        phase: "api_pin_poll",
        detail: "no pending pairing appeared within the timeout".into(),
    })
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn check_paired_flag(xml: &str, phase: &'static str) -> Result<(), PairingError> {
    let (code, message) = parse_xml_root_status(xml)?;
    if code != "200" {
        return Err(PairingError::Protocol {
            phase,
            detail: format!("status_code={code} ({message})"),
        });
    }
    if extract_xml_tag(xml, "paired").as_deref() != Some("1") {
        return Err(PairingError::Protocol {
            phase,
            detail: "response did not report paired=1".into(),
        });
    }
    Ok(())
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn pairing_request(endpoint: &HostEndpoint, unique_id: &str, query: &str) -> String {
    endpoint.http_url(&format!(
        "/pair?uniqueid={unique_id}&devicename=sunlight-client&updateState=1&{query}"
    ))
}

pub enum PinApprovalMode<'a> {
    Interactive,
    Headless { client_name: &'a str },
}

/// Executes the five GameStream pairing phases. The headless PIN POST is spawned
/// before phase 2 and joined only after phase 5, avoiding the Sunshine deadlock.
pub async fn pair_with_host(
    // [::TICKET::] PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-2 --for-spec --no-implementation-order`.
    api: Arc<dyn PairingApi>,
    endpoint: &HostEndpoint,
    identity: &mut ClientIdentity,
    pin: &str,
    approval: PinApprovalMode<'_>,
) -> Result<String, PairingError> {
    let mut rng = rand::rng();
    let mut salt = [0u8; AES_BLOCK_SIZE];
    rng.fill(&mut salt);
    let client_cert_hex = hex::encode(identity.cert_pem.as_bytes());

    let phase1_url = pairing_request(
        endpoint,
        &identity.unique_id,
        &format!(
            "phrase=getservercert&salt={}&clientcert={client_cert_hex}",
            hex::encode(salt)
        ),
    );

    let phase1_api = api.clone();
    let phase1 = tokio::spawn(async move { phase1_api.get(phase1_url).await });

    let mut pin_post: Option<JoinHandle<Result<(u16, String), PairingError>>> = None;
    match approval {
        PinApprovalMode::Interactive => {
            println!(
                "Open https://{}:{} and enter PIN {pin}",
                endpoint.ip, endpoint.web_port
            );
        }
        PinApprovalMode::Headless { client_name } => {
            let pending = find_pending_pairing(&api, endpoint).await?;
            let payload = pin_post_payload(&pending.id, pin, client_name);
            pin_post = Some(spawn_pin_submission(
                api.clone(),
                endpoint.web_url("/api/pin"),
                payload,
            ));
        }
    }

    let phase1_xml = phase1.await??;
    check_paired_flag(&phase1_xml, "getservercert")?;
    let server_cert_hex =
        extract_xml_tag(&phase1_xml, "plaincert").ok_or(PairingError::Protocol {
            phase: "getservercert",
            detail: "missing plaincert".into(),
        })?;
    let server_cert_bytes =
        hex::decode(server_cert_hex).map_err(|error| PairingError::Protocol {
            phase: "getservercert",
            detail: format!("invalid plaincert hex: {error}"),
        })?;
    let server_cert_pem =
        String::from_utf8(server_cert_bytes).map_err(|error| PairingError::Protocol {
            phase: "getservercert",
            detail: format!("server certificate is not UTF-8: {error}"),
        })?;
    let server_cert_signature = ClientIdentity::extract_cert_signature(&server_cert_pem)?;
    let client_cert_signature = ClientIdentity::extract_cert_signature(&identity.cert_pem)?;
    let aes_key = derive_aes_key(&salt, pin);

    let mut client_challenge = [0u8; AES_BLOCK_SIZE];
    rng.fill(&mut client_challenge);
    let encrypted_client_challenge = aes128_ecb_encrypt(&aes_key, &client_challenge)?;
    let phase2_url = pairing_request(
        endpoint,
        &identity.unique_id,
        &format!(
            "clientchallenge={}",
            hex::encode(encrypted_client_challenge)
        ),
    );
    let phase2_xml = api.get(phase2_url).await?;
    check_paired_flag(&phase2_xml, "clientchallenge")?;
    let encrypted_response = hex::decode(extract_xml_tag(&phase2_xml, "challengeresponse").ok_or(
        PairingError::Protocol {
            phase: "clientchallenge",
            detail: "missing challengeresponse".into(),
        },
    )?)
    .map_err(|error| PairingError::Protocol {
        phase: "clientchallenge",
        detail: error.to_string(),
    })?;
    let decrypted_response = aes128_ecb_decrypt(&aes_key, &encrypted_response)?;
    if decrypted_response.len() < 48 {
        return Err(PairingError::Protocol {
            phase: "clientchallenge",
            detail: "challengeresponse shorter than 48 bytes".into(),
        });
    }
    let server_response_hash = &decrypted_response[..32];
    let server_challenge = &decrypted_response[32..48];

    let mut client_secret = [0u8; AES_BLOCK_SIZE];
    rng.fill(&mut client_secret);
    let client_hash = {
        let mut hasher = Sha256::new();
        hasher.update(server_challenge);
        hasher.update(&client_cert_signature);
        hasher.update(client_secret);
        hasher.finalize()
    };
    let encrypted_client_hash = aes128_ecb_encrypt(&aes_key, &client_hash)?;
    let phase3_url = pairing_request(
        endpoint,
        &identity.unique_id,
        &format!("serverchallengeresp={}", hex::encode(encrypted_client_hash)),
    );
    let phase3_xml = api.get(phase3_url).await?;
    check_paired_flag(&phase3_xml, "serverchallengeresp")?;
    let pairing_secret = hex::decode(extract_xml_tag(&phase3_xml, "pairingsecret").ok_or(
        PairingError::Protocol {
            phase: "serverchallengeresp",
            detail: "missing pairingsecret".into(),
        },
    )?)
    .map_err(|error| PairingError::Protocol {
        phase: "serverchallengeresp",
        detail: error.to_string(),
    })?;
    if pairing_secret.len() < 16 {
        return Err(PairingError::Protocol {
            phase: "serverchallengeresp",
            detail: "pairingsecret shorter than 16 bytes".into(),
        });
    }
    let server_secret = &pairing_secret[..16];
    let expected_server_response = {
        let mut hasher = Sha256::new();
        hasher.update(client_challenge);
        hasher.update(&server_cert_signature);
        hasher.update(server_secret);
        hasher.finalize()
    };
    if expected_server_response.as_slice() != server_response_hash {
        return Err(PairingError::Protocol {
            phase: "serverchallengeresp",
            detail: "server response hash mismatch".into(),
        });
    }

    let client_signature = sign_p256_der(&identity.key_pem, &client_secret)?;
    let mut client_pairing_secret = Vec::with_capacity(16 + client_signature.len());
    client_pairing_secret.extend_from_slice(&client_secret);
    client_pairing_secret.extend_from_slice(&client_signature);
    let phase4_url = pairing_request(
        endpoint,
        &identity.unique_id,
        &format!("clientpairingsecret={}", hex::encode(client_pairing_secret)),
    );
    let phase4_xml = api.get(phase4_url).await?;
    check_paired_flag(&phase4_xml, "clientpairingsecret")?;

    let phase5_url = format!(
        "{}&phrase=pairchallenge",
        endpoint.https_url(&format!(
            "/pair?uniqueid={}&devicename=sunlight-client&updateState=1",
            identity.unique_id
        ))
    );
    let phase5_xml = api.get(phase5_url).await?;
    check_paired_flag(&phase5_xml, "pairchallenge")?;

    if let Some(handle) = pin_post {
        let (status, body) = handle.await??;
        if status != 200 {
            return Err(PairingError::Protocol {
                phase: "api_pin_post",
                detail: format!("HTTP {status}: {body}"),
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&body).map_err(|error| PairingError::Protocol {
                phase: "api_pin_post",
                detail: format!("invalid JSON: {error}"),
            })?;
        if value.get("status").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(PairingError::Protocol {
                phase: "api_pin_post",
                detail: format!("Sunshine rejected PIN: {body}"),
            });
        }
    }

    // The stable uniqueid is read over the certificate we just paired with, so
    // the record can never be bound to a different server that happens to own
    // the same address later.
    let trust = TlsTrust::Pinned(PinnedCertificates::new([server_cert_pem.clone()]));
    let info = fetch_server_info(endpoint, identity, &trust, DEFAULT_TIMEOUT).await?;
    let hostname = info.hostname;
    identity.pin_server(
        info.uniqueid,
        PairedServerRecord {
            cert_pem: server_cert_pem.clone(),
            hostname: hostname.clone(),
            label: hostname,
            last_address: Some(endpoint.ip.clone()),
        },
    );
    Ok(server_cert_pem)
}

#[cfg(test)]
mod tests {
    use super::*;

    // @verifies C006
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c006_kdf_aes_and_der_signature() -> Result<(), PairingError> {
        let salt = [0x11u8; 16];
        let key = derive_aes_key(&salt, "1234");
        let digest = Sha256::digest([salt.as_slice(), b"1234"].concat());
        assert_eq!(&key[..], &digest[..16]);

        let plain = [0x42u8; 16];
        let ciphertext = aes128_ecb_encrypt(&key, &plain)?;
        assert_eq!(aes128_ecb_decrypt(&key, &ciphertext)?, plain);

        let identity = ClientIdentity::generate_ephemeral()?;
        let signature = sign_p256_der(&identity.key_pem, &[0xABu8; 16])?;
        assert_eq!(signature.first(), Some(&0x30));
        Ok(())
    }

    // @verifies C007
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c007_pairings_use_the_id_field() -> Result<(), PairingError> {
        let body = r#"{"pairings":[{"id":"0123456789abcdef0123456789abcdef","name":"x","address":"127.0.0.1"}]}"#;
        let pending = parse_pending_pairings(body)?;
        assert_eq!(pending[0].id.len(), 32);
        validate_pairing_id(&pending[0].id)?;
        assert!(validate_pairing_id("short").is_err());
        let payload = pin_post_payload(&pending[0].id, "1234", "sunlight-e2e");
        assert_eq!(payload["pairing_id"], pending[0].id);
        Ok(())
    }

    // @verifies C007
    #[tokio::test]
    async fn c007_pin_post_is_spawned_without_blocking_phase_chain() -> Result<(), PairingError> {
        let api = Arc::new(BlockingPostApi::default());
        let handle = spawn_pin_submission(
            api.clone(),
            "https://127.0.0.1:47990/api/pin".to_string(),
            serde_json::json!({"pairing_id":"0123456789abcdef0123456789abcdef","pin":"1234","name":"x"}),
        );
        assert!(!handle.is_finished());
        api.release.notify_one();
        let result = handle.await??;
        assert_eq!(result.0, 200);
        Ok(())
    }

    #[derive(Default)]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    struct BlockingPostApi {
        release: Arc<tokio::sync::Notify>,
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    impl PairingApi for BlockingPostApi {
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn get(&self, _url: String) -> BoxFuture<Result<String, PairingError>> {
            Box::pin(async { Ok(String::new()) })
        }

        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn post_json(
            &self,
            _url: String,
            _payload: serde_json::Value,
        ) -> BoxFuture<Result<(u16, String), PairingError>> {
            let release = Arc::clone(&self.release);
            Box::pin(async move {
                release.notified().await;
                Ok((200, r#"{"status":true}"#.to_string()))
            })
        }
    }
}
