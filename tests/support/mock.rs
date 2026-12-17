use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, PKCS_ECDSA_P256_SHA256};

static MOCK_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub struct TestCert {
    pub cert_pem: String,
    pub key_pem: String,
}

pub fn generate_cert(common_name: &str) -> Result<TestCert, String> {
    let key_pair =
        KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|error| error.to_string())?;
    let mut params = CertificateParams::default();
    let mut distinguished_name = DistinguishedName::new();
    distinguished_name.push(DnType::CommonName, common_name);
    params.distinguished_name = distinguished_name;
    let certificate = params
        .self_signed(&key_pair)
        .map_err(|error| error.to_string())?;
    Ok(TestCert {
        cert_pem: certificate.pem(),
        key_pem: key_pair.serialize_pem(),
    })
}

pub struct MockSunshine {
    child: Child,
    pub port: u16,
    request_log: PathBuf,
    temp_dir: PathBuf,
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
impl MockSunshine {
    pub fn start(
        cert: &TestCert,
        uniqueid: &str,
        pair_status: u8,
        current_game: u32,
    ) -> Result<Self, String> {
        // macOS rounds the system clock to microseconds, so parallel tests can
        // read the same timestamp and delete each other's shared temp directory.
        let sequence = MOCK_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let unique = format!(
            "sunlight-mock-{}-{}-{sequence}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|error| error.to_string())?
                .as_nanos()
        );
        let temp_dir = std::env::temp_dir().join(unique);
        fs::create_dir_all(&temp_dir).map_err(|error| error.to_string())?;
        let cert_path = temp_dir.join("cert.pem");
        let key_path = temp_dir.join("key.pem");
        fs::write(&cert_path, &cert.cert_pem).map_err(|error| error.to_string())?;
        fs::write(&key_path, &cert.key_pem).map_err(|error| error.to_string())?;
        let request_log = temp_dir.join("requests.log");
        fs::write(&request_log, "").map_err(|error| error.to_string())?;
        let ready_file = temp_dir.join("ready");
        let port = free_port()?;

        let mut child = Command::new("node")
            .arg("tests/support/mock_sunshine.mjs")
            .arg("--cert")
            .arg(&cert_path)
            .arg("--key")
            .arg(&key_path)
            .arg("--port")
            .arg(port.to_string())
            .arg("--uniqueid")
            .arg(uniqueid)
            .arg("--pair-status")
            .arg(pair_status.to_string())
            .arg("--current-game")
            .arg(current_game.to_string())
            .arg("--request-log")
            .arg(&request_log)
            .arg("--ready-file")
            .arg(&ready_file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("failed to start mock Sunshine: {error}"))?;

        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready_file.exists() {
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_dir_all(&temp_dir);
                return Err("mock Sunshine did not become ready".to_string());
            }
            std::thread::sleep(Duration::from_millis(20));
        }

        Ok(Self {
            child,
            port,
            request_log,
            temp_dir,
        })
    }

    pub fn request_log(&self) -> Vec<String> {
        match fs::read_to_string(&self.request_log) {
            Ok(contents) => contents.lines().map(ToString::to_string).collect(),
            Err(_) => Vec::new(),
        }
    }
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
impl Drop for MockSunshine {
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.temp_dir);
    }
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn free_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    drop(listener);
    Ok(port)
}
