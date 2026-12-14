use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use rand::RngExt;
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, PKCS_ECDSA_P256_SHA256};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use x509_parser::pem::parse_x509_pem;

const UNIQUE_ID_BYTES: usize = 8;
const IDENTITY_FILE_NAME: &str = "identity.json";

/// A server the client explicitly paired with.
///
/// The certificate is the cryptographic trust anchor; `uniqueid` is the stable
/// logical identity Sunshine reports in `/serverinfo`. The address is only a
/// volatile hint, so an address change must never invalidate the pairing.
#[derive(Debug, Clone, Copy)]
pub struct LegacyPinMigration<'a> {
    pub legacy_address: &'a str,
    pub current_address: &'a str,
    pub observed_cert_pem: &'a str,
    pub uniqueid: &'a str,
    pub hostname: &'a str,
    pub label: &'a str,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairedServerRecord {
    pub cert_pem: String,
    pub hostname: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_address: Option<String>,
}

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
    #[error("migration error: {0}")]
    Migration(String),
    #[error("no pinned server certificate for host {0}")]
    MissingPinnedCertificate(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientIdentity {
    pub unique_id: String,
    pub cert_pem: String,
    pub key_pem: String,
    /// Stable-identity pins keyed by the Sunshine `/serverinfo` uniqueid.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paired_servers: BTreeMap<String, PairedServerRecord>,
    /// Legacy address-keyed pins. Read only as a migration source; new code
    /// must never write this map.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub paired_server_certs: HashMap<String, String>,
}

// [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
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
            paired_servers: BTreeMap::new(),
            paired_server_certs: HashMap::new(),
        })
    }

    /// Writes the identity atomically so an interrupted save cannot truncate
    /// the only copy of the client key or the server pins.
    pub fn save(&self, config_dir: &Path) -> Result<(), IdentityError> {
        fs::create_dir_all(config_dir)?;
        let path = config_dir.join(IDENTITY_FILE_NAME);
        let temporary_path = config_dir.join(format!("{IDENTITY_FILE_NAME}.tmp"));
        let json = serde_json::to_string_pretty(self)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&temporary_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }
        #[cfg(not(unix))]
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&temporary_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }

        fs::rename(&temporary_path, &path)?;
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

    pub fn pin_server(&mut self, uniqueid: impl Into<String>, record: PairedServerRecord) {
        self.paired_servers.insert(uniqueid.into(), record);
    }

    pub fn pinned_server(&self, uniqueid: &str) -> Result<&PairedServerRecord, IdentityError> {
        self.paired_servers
            .get(uniqueid)
            .ok_or_else(|| IdentityError::MissingPinnedCertificate(uniqueid.to_string()))
    }

    /// Every certificate the user explicitly pinned, including legacy entries
    /// that have not migrated yet. Deduplicated so a migration window cannot
    /// make the same trust anchor appear twice.
    pub fn pinned_certificates(&self) -> Vec<&str> {
        let mut certificates: Vec<&str> = self
            .paired_servers
            .values()
            .map(|record| record.cert_pem.as_str())
            .collect();
        for certificate in self.paired_server_certs.values() {
            if !certificates.contains(&certificate.as_str()) {
                certificates.push(certificate);
            }
        }
        certificates
    }

    pub fn legacy_pins(&self) -> impl Iterator<Item = (&str, &str)> {
        self.paired_server_certs
            .iter()
            .map(|(address, certificate)| (address.as_str(), certificate.as_str()))
    }

    /// Migrates one legacy address-keyed pin after the caller has proved, with
    /// a pinned TLS handshake, that the observed server really presents that
    /// certificate and reports `uniqueid`.
    ///
    /// Returns `Ok(false)` when the legacy entry is absent or the certificate
    /// differs; neither case may alter the identity.
    pub fn migrate_legacy_pin(
        &mut self,
        migration: LegacyPinMigration<'_>,
    ) -> Result<bool, IdentityError> {
        let uniqueid = migration.uniqueid.trim();
        if uniqueid.is_empty() {
            return Err(IdentityError::Migration(
                "server uniqueid is empty".to_string(),
            ));
        }

        let Some(legacy_cert_pem) = self
            .paired_server_certs
            .get(migration.legacy_address)
            .cloned()
        else {
            return Ok(false);
        };
        if normalize_pem(&legacy_cert_pem) != normalize_pem(migration.observed_cert_pem) {
            return Ok(false);
        }

        self.paired_server_certs.remove(migration.legacy_address);
        self.paired_servers.insert(
            uniqueid.to_string(),
            PairedServerRecord {
                cert_pem: legacy_cert_pem,
                hostname: migration.hostname.to_string(),
                label: migration.label.to_string(),
                last_address: Some(migration.current_address.to_string()),
            },
        );
        Ok(true)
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

/// PEM comparison ignores line-ending and trailing-whitespace differences,
/// while still requiring the same encoded certificate bytes.
// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn normalize_pem(pem: &str) -> String {
    pem.replace("\r\n", "\n").trim().to_string()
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

    // @verifies C020
    #[test]
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn c020_migrates_legacy_pin_by_certificate_and_uniqueid() -> Result<(), IdentityError> {
        let legacy_cert = "-----BEGIN CERTIFICATE-----\nLEGACY\n-----END CERTIFICATE-----\n";
        let mut identity = ClientIdentity::generate_ephemeral()?;
        identity
            .paired_server_certs
            .insert("192.168.0.14".to_string(), legacy_cert.to_string());

        let migrated = identity.migrate_legacy_pin(LegacyPinMigration {
            legacy_address: "192.168.0.14",
            current_address: "192.168.0.7",
            observed_cert_pem: legacy_cert,
            uniqueid: "53E94256-E516-1B02-6698-D38135179A90",
            hostname: "sh02",
            label: "sh02",
        })?;

        assert!(migrated);
        let record = identity.pinned_server("53E94256-E516-1B02-6698-D38135179A90")?;
        assert_eq!(record.cert_pem, legacy_cert);
        assert_eq!(record.last_address.as_deref(), Some("192.168.0.7"));
        assert!(identity.paired_server_certs.is_empty());
        Ok(())
    }

    // @verifies C020
    #[test]
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn c020_mismatch_preserves_legacy_pin_and_save_is_private() -> Result<(), IdentityError> {
        let legacy_cert = "-----BEGIN CERTIFICATE-----\nLEGACY\n-----END CERTIFICATE-----\n";
        let other_cert = "-----BEGIN CERTIFICATE-----\nOTHER\n-----END CERTIFICATE-----\n";
        let mut identity = ClientIdentity::generate_ephemeral()?;
        identity
            .paired_server_certs
            .insert("192.168.0.14".to_string(), legacy_cert.to_string());

        let migrated = identity.migrate_legacy_pin(LegacyPinMigration {
            legacy_address: "192.168.0.14",
            current_address: "192.168.0.7",
            observed_cert_pem: other_cert,
            uniqueid: "server-1",
            hostname: "sh02",
            label: "sh02",
        })?;
        assert!(!migrated);
        assert!(identity.paired_server_certs.contains_key("192.168.0.14"));

        let unique = format!(
            "sunlight-identity-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|error| IdentityError::Migration(error.to_string()))?
                .as_nanos()
        );
        let directory = std::env::temp_dir().join(unique);
        identity.save(&directory)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(directory.join(IDENTITY_FILE_NAME))?
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        fs::remove_dir_all(&directory)?;
        Ok(())
    }

    // @verifies C020
    #[test]
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn c020_migration_is_idempotent_and_rejects_empty_uniqueid() -> Result<(), IdentityError> {
        let certificate = "-----BEGIN CERTIFICATE-----\nLEGACY\n-----END CERTIFICATE-----";
        let mut identity = ClientIdentity::generate_ephemeral()?;
        identity
            .paired_server_certs
            .insert("192.168.0.14".to_string(), certificate.to_string());

        assert!(identity.migrate_legacy_pin(LegacyPinMigration {
            legacy_address: "192.168.0.14",
            current_address: "192.168.0.7",
            observed_cert_pem: certificate,
            uniqueid: "server-1",
            hostname: "sh02",
            label: "sh02",
        })?);
        assert!(!identity.migrate_legacy_pin(LegacyPinMigration {
            legacy_address: "192.168.0.14",
            current_address: "192.168.0.7",
            observed_cert_pem: certificate,
            uniqueid: "server-1",
            hostname: "sh02",
            label: "sh02",
        })?);
        assert_eq!(identity.paired_servers.len(), 1);
        assert!(
            identity
                .migrate_legacy_pin(LegacyPinMigration {
                    legacy_address: "192.168.0.14",
                    current_address: "192.168.0.7",
                    observed_cert_pem: certificate,
                    uniqueid: "  ",
                    hostname: "sh02",
                    label: "sh02",
                })
                .is_err()
        );
        Ok(())
    }
}
