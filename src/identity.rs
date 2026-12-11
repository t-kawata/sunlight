use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use rand::RngExt;
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, PKCS_ECDSA_P256_SHA256};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use x509_parser::pem::parse_x509_pem;

const UNIQUE_ID_BYTES: usize = 8;
const IDENTITY_FILE_NAME: &str = "identity.json";

#[derive(Debug, Error)]
pub enum IdentityError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("certificate generation error: {0}")]
    Rcgen(#[from] rcgen::Error),
    #[error("X.509 parse error: {0}")]
    X509(String),
    #[error("no pinned server certificate for host {0}")]
    MissingPinnedCertificate(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientIdentity {
    pub unique_id: String,
    pub cert_pem: String,
    pub key_pem: String,
    #[serde(default)]
    pub paired_server_certs: HashMap<String, String>,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl ClientIdentity {
    pub fn default_config_dir() -> PathBuf {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library/Application Support/sunlight-client")
    }

    pub fn load_or_create(config_dir: &Path) -> Result<Self, IdentityError> {
        fs::create_dir_all(config_dir)?;
        let path = config_dir.join(IDENTITY_FILE_NAME);
        if path.exists() {
            let text = fs::read_to_string(&path)?;
            return Ok(serde_json::from_str(&text)?);
        }

        let identity = Self::generate_ephemeral()?;
        identity.save(config_dir)?;
        Ok(identity)
    }

    pub fn generate_ephemeral() -> Result<Self, IdentityError> {
        let mut rng = rand::rng();
        let mut unique_id_bytes = [0u8; UNIQUE_ID_BYTES];
        rng.fill(&mut unique_id_bytes);

        let key_pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)?;
        let mut params = CertificateParams::default();
        let mut distinguished_name = DistinguishedName::new();
        distinguished_name.push(DnType::CommonName, "NVIDIA GameStream Client");
        params.distinguished_name = distinguished_name;
        let certificate = params.self_signed(&key_pair)?;

        Ok(Self {
            unique_id: hex::encode(unique_id_bytes),
            cert_pem: certificate.pem(),
            key_pem: key_pair.serialize_pem(),
            paired_server_certs: HashMap::new(),
        })
    }

    pub fn save(&self, config_dir: &Path) -> Result<(), IdentityError> {
        fs::create_dir_all(config_dir)?;
        let path = config_dir.join(IDENTITY_FILE_NAME);
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    /// PEM bundle used by reqwest for the client mTLS identity.
    pub fn combined_pem(&self) -> Vec<u8> {
        format!("{}\n{}", self.cert_pem, self.key_pem).into_bytes()
    }

    pub fn pin_server_certificate(&mut self, host: &str, cert_pem: String) {
        self.paired_server_certs.insert(host.to_string(), cert_pem);
    }

    pub fn pinned_server_certificate(&self, host: &str) -> Result<&str, IdentityError> {
        self.paired_server_certs
            .get(host)
            .map(String::as_str)
            .ok_or_else(|| IdentityError::MissingPinnedCertificate(host.to_string()))
    }

    /// Extracts the raw X.509 signatureValue bytes used by the GameStream pairing hash.
    pub fn extract_cert_signature(cert_pem: &str) -> Result<Vec<u8>, IdentityError> {
        let (_, pem) = parse_x509_pem(cert_pem.as_bytes())
            .map_err(|error| IdentityError::X509(format!("PEM parse failed: {error}")))?;
        let certificate = pem
            .parse_x509()
            .map_err(|error| IdentityError::X509(format!("X.509 parse failed: {error}")))?;
        Ok(certificate.signature_value.data.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @verifies C006
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c006_identity_signature_is_extractable() -> Result<(), IdentityError> {
        let identity = ClientIdentity::generate_ephemeral()?;
        assert_eq!(identity.unique_id.len(), 16);
        assert!(identity.cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(identity.key_pem.contains("BEGIN PRIVATE KEY"));
        let signature = ClientIdentity::extract_cert_signature(&identity.cert_pem)?;
        assert!(!signature.is_empty());
        Ok(())
    }
}
