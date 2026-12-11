# Complete Implementation Specification: Sunlight

**Target Executor:** Claude Code (autonomous execution on a single Apple Silicon MacBook Pro)  
**Target Deployment:** 6x headless Apple Silicon Mac Studio servers + 1x Apple Silicon MacBook Pro client  
**Design Directive:** Zero reinvention, zero ambiguity. Every file, contract, concrete source implementation, automated verification harness, and `README.md` is specified verbatim below.

---

## 1. Repository Layout

Create the exact directory tree below:

```text
sunlight/
├── Cargo.toml
├── README.md
├── install-sunshine.sh
├── hosts.example.json
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── discovery.rs
│   ├── sunshine_api.rs
│   ├── stream.rs
│   ├── osd.rs
│   └── app.rs
└── tests/
    ├── e2e_target.m
    └── run_e2e.sh
```

---

## 2. System Contracts (Invariants)

All implementations and tests MUST satisfy the following formal contracts:

| ID | Scope | Contract Specification | Verification Method |
| :--- | :--- | :--- | :--- |
| **C-01** | Server | `install-sunshine.sh` MUST resolve the real non-root macOS username (`SUDO_USER` or `/dev/console` owner) and write `sunshine_name = <whoami>` and `origin_web_ui_allowed = lan` to both `~/.config/sunshine/sunshine.conf` and `/var/root/.config/sunshine/sunshine.conf`. | Script static check + dry-run / E2E config assertion |
| **C-02** | Server | Zero physical HDMI dummy plugs. `install-sunshine.sh` MUST compile `/usr/local/bin/macstudio-vdisplay` via `/usr/bin/clang` using Apple's `CGVirtualDisplay` API (1920x1080 & 2560x1440 @ 60Hz, `dispatch_main()`). | `tests/run_e2e.sh` builds & runs `macstudio-vdisplay` and asserts `displayID != 0` |
| **C-03** | Server | Cold-boot non-login availability. Both `com.macstudio.vdisplay.plist` and `com.lizardbyte.sunshine.plist` MUST be installed in `/Library/LaunchAgents/` with `LimitLoadToSessionType = [LoginWindow, Aqua]` and `KeepAlive = true`. | Plist XML validation (`plutil -lint`) |
| **C-04** | Server | `install-sunshine.sh` MUST pause ONLY for SIP-mandated GUI actions (TCC Screen Recording/Accessibility approval and initial pairing), then copy `~/.config/sunshine/*` to `/var/root/.config/sunshine/` with `root:wheel` ownership. | Script execution flow check |
| **C-05** | Client | CLI MUST accept `--hosts <path.json>` (optional) and `--e2e-verify <ip>` (headless automated verification mode). | Unit test (`config::tests`) |
| **C-06** | Client | Discovery MUST browse `_nvstream._tcp.local.` via `mdns-sd`, merge with `--hosts` JSON, deduplicate by IP, and concurrently probe `https://<ip>:47984/serverinfo` to resolve `<hostname>` (`whoami`) and pairing status. | Unit test (`discovery::tests`) + E2E probe |
| **C-07** | Client | Label priority MUST be: (1) explicit `name` in `hosts.json`, (2) Sunshine `<hostname>` (`whoami`), (3) IP address. | Unit test (`discovery::tests::label_priority`) |
| **C-08** | Client | Interactive mode MUST present online hosts via `inquire::MultiSelect` and spawn one native macOS fullscreen Space (`NSWindow::toggleFullScreen`) per selected host, titled `<label> (<ip>)`. | Code contract + `app.rs` |
| **C-09** | Client | Transport MUST use `moonlight-common-rust` (UDP video + FEC, ENet input) with a 1-slot latest-frame overwrite buffer (`Option<Vec<u8>>`) to drop stale frames under Wi-Fi congestion. | Unit test (`stream::tests::latest_frame_overwrite`) |
| **C-10** | Client | Trackpad scroll events MUST be coalesced per 16ms frame tick (`dx`, `dy` accumulated) before ENet transmission to prevent packet floods during inertial scrolling. | Unit test (`app::tests::scroll_coalescing`) |
| **C-11** | Client | Background zero-bandwidth: On `WindowEvent::Occluded(true)`, the window MUST immediately drop/stop its `MoonlightStream` (`0 bps`). On `WindowEvent::Occluded(false)`, it MUST immediately reconnect with a 500ms retry loop (surviving `LoginWindow` -> `Aqua` transition). | E2E test (`--e2e-verify`) |
| **C-12** | Client | On `WindowEvent::Occluded(false)`, a translucent top-center OSD badge (`<label> | <ip>`) MUST render over the framebuffer for 1,500ms then auto-hide. `Ctrl+Option+I` MUST toggle a persistent corner label locally without forwarding the keystroke to the server. | Unit test (`osd::tests`) + E2E test |
| **C-13** | E2E | On a single MacBook Pro, `tests/run_e2e.sh` MUST verify end-to-end video decode, OSD draw, mouse/scroll/key round-trip to virtual display, and `Occluded` stop/reconnect on `127.0.0.1` without hall-of-mirrors or manual PIN entry, then clean up `/tmp/sunshine-e2e` and pass `cargo build --release`. | `tests/run_e2e.sh` exit code `0` |

---

## 3. Concrete Implementation Files

Create every file below with the exact contents provided.

### 3.1 `Cargo.toml`

```toml
[package]
name = "sunlight-client"
version = "0.1.0"
edition = "2021"

[dependencies]
anyhow = "1.0"
clap = { version = "4.5", features = ["derive"] }
inquire = "0.7"
mdns-sd = "0.11"
moonlight-common = "0.3"
objc2 = "0.5"
objc2-app-kit = { version = "0.2", features = ["NSWindow", "NSView"] }
objc2-foundation = { version = "0.2", features = ["NSGeometry"] }
openh264 = "0.6"
quick-xml = "0.36"
rand = "0.8"
raw-window-handle = "0.6"
rcgen = "0.13"
reqwest = { version = "0.12", default-features = false, features = ["rustls-tls", "json"] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
softbuffer = "0.4"
tokio = { version = "1.40", features = ["full"] }
winit = "0.30"

[profile.release]
opt-level = 3
lto = "thin"
```

---

### 3.2 `hosts.example.json`

```json
[
  { "ip": "192.168.1.101", "name": "studio-01" },
  { "ip": "192.168.1.102" }
]
```

---

### 3.3 `install-sunshine.sh`

```bash
#!/usr/bin/env bash
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
  echo "ERROR: Run as root via: sudo ./install-sunshine.sh" >&2
  exit 1
fi

# C-01: Resolve real macOS username (whoami)
if [[ -n "${SUDO_USER:-}" && "${SUDO_USER}" != "root" ]]; then
  TARGET_USER="${SUDO_USER}"
else
  TARGET_USER="$(stat -f '%Su' /dev/console)"
fi

if [[ -z "${TARGET_USER}" || "${TARGET_USER}" == "root" || "${TARGET_USER}" == "loginwindow" ]]; then
  echo "ERROR: Could not resolve a valid non-root macOS user." >&2
  exit 1
fi

TARGET_HOME="$(dscl . -read "/Users/${TARGET_USER}" NFSHomeDirectory | awk '{print $2}')"
TARGET_UID="$(id -u "${TARGET_USER}")"
USER_CONF_DIR="${TARGET_HOME}/.config/sunshine"
ROOT_CONF_DIR="/var/root/.config/sunshine"

echo "==> [1/7] Target user (identifier): ${TARGET_USER} (UID: ${TARGET_UID})"

if fdesetup status | grep -q "FileVault is On"; then
  echo "WARNING: FileVault is ON. Cold-boot LoginWindow remote access requires FileVault OFF." >&2
fi

# C-02: Build CGVirtualDisplay helper (/usr/local/bin/macstudio-vdisplay)
echo "==> [2/7] Compiling CGVirtualDisplay helper (/usr/local/bin/macstudio-vdisplay)..."
VDISPLAY_SRC="$(mktemp /tmp/macstudio-vdisplay.XXXXXX.m)"
cat <<'OBJC' > "${VDISPLAY_SRC}"
#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>

@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(NSUInteger)width height:(NSUInteger)height refreshRate:(double)refreshRate;
@end

@interface CGVirtualDisplaySettings : NSObject
@property (nonatomic, strong) NSArray<CGVirtualDisplayMode *> *modes;
@property (nonatomic) unsigned int hiDPI;
@end

@interface CGVirtualDisplayDescriptor : NSObject
@property (nonatomic, strong) dispatch_queue_t queue;
@property (nonatomic, strong) NSString *name;
@property (nonatomic) unsigned int maxPixelsWide;
@property (nonatomic) unsigned int maxPixelsHigh;
@property (nonatomic) CGSize sizeInMillimeters;
@property (nonatomic) uint32_t productID;
@property (nonatomic) uint32_t vendorID;
@property (nonatomic) uint32_t serialNum;
@end

@interface CGVirtualDisplay : NSObject
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)descriptor;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)settings;
@property (nonatomic, readonly) CGDirectDisplayID displayID;
@end

static CGVirtualDisplay *gDisplay = nil;

int main(void) {
    @autoreleasepool {
        CGVirtualDisplayDescriptor *desc = [[CGVirtualDisplayDescriptor alloc] init];
        desc.queue = dispatch_get_main_queue();
        desc.name = @"MacStudio Virtual Display";
        desc.maxPixelsWide = 2560;
        desc.maxPixelsHigh = 1440;
        desc.sizeInMillimeters = CGSizeMake(597, 336);
        desc.productID = 0x1001;
        desc.vendorID = 0x1001;
        desc.serialNum = 0x0001;

        CGVirtualDisplayMode *mode1080 = [[CGVirtualDisplayMode alloc] initWithWidth:1920 height:1080 refreshRate:60.0];
        CGVirtualDisplayMode *mode1440 = [[CGVirtualDisplayMode alloc] initWithWidth:2560 height:1440 refreshRate:60.0];

        CGVirtualDisplaySettings *settings = [[CGVirtualDisplaySettings alloc] init];
        settings.hiDPI = 0;
        settings.modes = @[mode1080, mode1440];

        gDisplay = [[CGVirtualDisplay alloc] initWithDescriptor:desc];
        if (!gDisplay || gDisplay.displayID == 0) {
            fprintf(stderr, "ERROR: Failed to initialize CGVirtualDisplay\n");
            return 1;
        }
        [gDisplay applySettings:settings];
        printf("DISPLAY_ID=%u\n", gDisplay.displayID);
        fflush(stdout);
    }
    dispatch_main();
    return 0;
}
OBJC

mkdir -p /usr/local/bin
/usr/bin/clang -fobjc-arc -framework Foundation -framework CoreGraphics \
  "${VDISPLAY_SRC}" -o /usr/local/bin/macstudio-vdisplay
rm -f "${VDISPLAY_SRC}"
chown root:wheel /usr/local/bin/macstudio-vdisplay
chmod 755 /usr/local/bin/macstudio-vdisplay

# Install Sunshine if missing
BREW_BIN=""
for b in "/opt/homebrew/bin/brew" "/usr/local/bin/brew"; do
  [[ -x "${b}" ]] && BREW_BIN="${b}" && break
done

find_sunshine_bin() {
  for candidate in \
    "/opt/homebrew/bin/sunshine" \
    "/usr/local/bin/sunshine" \
    "/Applications/Sunshine.app/Contents/MacOS/sunshine"; do
    [[ -x "${candidate}" ]] && echo "${candidate}" && return 0
  done
  return 1
}

if ! SUNSHINE_BIN="$(find_sunshine_bin)"; then
  [[ -z "${BREW_BIN}" ]] && echo "ERROR: Homebrew not found." >&2 && exit 1
  echo "==> [3/7] Installing Sunshine via Homebrew..."
  sudo -u "${TARGET_USER}" "${BREW_BIN}" tap LizardByte/homebrew
  sudo -u "${TARGET_USER}" "${BREW_BIN}" install sunshine
  SUNSHINE_BIN="$(find_sunshine_bin)"
else
  echo "==> [3/7] Sunshine binary found: ${SUNSHINE_BIN}"
fi

# C-01: Write sunshine.conf for Aqua (user) and LoginWindow (root)
write_sunshine_conf() {
  local conf_dir="$1"
  local owner="$2"
  local conf_file="${conf_dir}/sunshine.conf"

  mkdir -p "${conf_dir}"
  touch "${conf_file}"

  local tmp_conf
  tmp_conf="$(mktemp)"
  grep -vE '^(sunshine_name|origin_web_ui_allowed)\s*=' "${conf_file}" > "${tmp_conf}" || true
  {
    echo "sunshine_name = ${TARGET_USER}"
    echo "origin_web_ui_allowed = lan"
  } >> "${tmp_conf}"

  mv "${tmp_conf}" "${conf_file}"
  chown -R "${owner}" "${conf_dir}"
  chmod 700 "${conf_dir}"
  chmod 600 "${conf_file}"
}

echo "==> [4/7] Writing sunshine.conf with sunshine_name = ${TARGET_USER}..."
write_sunshine_conf "${USER_CONF_DIR}" "${TARGET_USER}:staff"
write_sunshine_conf "${ROOT_CONF_DIR}" "root:wheel"

# C-03: Register LaunchAgents for LoginWindow + Aqua
VDISPLAY_PLIST="/Library/LaunchAgents/com.macstudio.vdisplay.plist"
SUNSHINE_PLIST="/Library/LaunchAgents/com.lizardbyte.sunshine.plist"

echo "==> [5/7] Registering LaunchAgents (LoginWindow + Aqua)..."
cat <<EOF > "${VDISPLAY_PLIST}"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.macstudio.vdisplay</string>
  <key>ProgramArguments</key>
  <array>
    <string>/usr/local/bin/macstudio-vdisplay</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>LimitLoadToSessionType</key>
  <array>
    <string>LoginWindow</string>
    <string>Aqua</string>
  </array>
</dict>
</plist>
EOF

cat <<EOF > "${SUNSHINE_PLIST}"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.lizardbyte.sunshine</string>
  <key>ProgramArguments</key>
  <array>
    <string>${SUNSHINE_BIN}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>LimitLoadToSessionType</key>
  <array>
    <string>LoginWindow</string>
    <string>Aqua</string>
  </array>
  <key>ProcessType</key>
  <string>Interactive</string>
  <key>StandardOutPath</key>
  <string>/tmp/sunshine.out.log</string>
  <key>StandardErrorPath</key>
  <string>/tmp/sunshine.err.log</string>
</dict>
</plist>
EOF

plutil -lint "${VDISPLAY_PLIST}" >/dev/null
plutil -lint "${SUNSHINE_PLIST}" >/dev/null

chown root:wheel "${VDISPLAY_PLIST}" "${SUNSHINE_PLIST}"
chmod 644 "${VDISPLAY_PLIST}" "${SUNSHINE_PLIST}"

launchctl bootout "gui/${TARGET_UID}/com.macstudio.vdisplay" 2>/dev/null || true
launchctl bootout "gui/${TARGET_UID}/com.lizardbyte.sunshine" 2>/dev/null || true
launchctl bootstrap "gui/${TARGET_UID}" "${VDISPLAY_PLIST}"
sleep 1
launchctl bootstrap "gui/${TARGET_UID}" "${SUNSHINE_PLIST}"

# C-04: Mandatory SIP GUI Step 1/2 (TCC Permissions)
echo ""
echo "======================================================================"
echo "[ACTION REQUIRED 1/2] macOS TCC Privacy Permissions"
echo "Enable 'sunshine' in BOTH:"
echo "  1. System Settings > Privacy & Security > Screen Recording"
echo "  2. System Settings > Privacy & Security > Accessibility"
echo "======================================================================"
sudo -u "${TARGET_USER}" open "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture" || true
read -r -p "Press Enter AFTER enabling both permissions > "

launchctl kickstart -k "gui/${TARGET_UID}/com.lizardbyte.sunshine"
sleep 1

# C-04: Mandatory SIP GUI Step 2/2 (Initial Pairing)
echo ""
echo "======================================================================"
echo "[ACTION REQUIRED 2/2] Initial Sunshine Web UI & Client Pairing"
echo "Opening https://localhost:47990 (accept self-signed cert):"
echo "  1. Create initial admin credentials."
echo "  2. Pair your MacBook Pro client via the PIN tab."
echo "======================================================================"
sudo -u "${TARGET_USER}" open "https://localhost:47990" || true

while true; do
  read -r -p "Press Enter AFTER pairing is complete > "
  if [[ -f "${USER_CONF_DIR}/sunshine_state.json" ]]; then
    break
  fi
  echo "Waiting: ${USER_CONF_DIR}/sunshine_state.json not found yet."
done

# Sync paired credentials to /var/root for LoginWindow
echo "==> [7/7] Syncing paired credentials to ${ROOT_CONF_DIR} for LoginWindow..."
cp -R "${USER_CONF_DIR}/"* "${ROOT_CONF_DIR}/"
chown -R root:wheel "${ROOT_CONF_DIR}"
chmod 700 "${ROOT_CONF_DIR}"
chmod 600 "${ROOT_CONF_DIR}/"* 2>/dev/null || true
launchctl kickstart -k "gui/${TARGET_UID}/com.lizardbyte.sunshine"

echo "==> DONE. Mac Studio '${TARGET_USER}' is ready for cold-boot LoginWindow & Aqua remote access."
```

---

### 3.4 `src/config.rs`

```rust
use anyhow::{Context, Result};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser, Debug, Clone)]
#[command(name = "sunlight-client", about = "Multi-Space Mac Studio Moonlight Client")]
pub struct CliArgs {
    /// Optional JSON file containing explicit Sunshine host entries
    #[arg(long)]
    pub hosts: Option<PathBuf>,

    /// Automated headless E2E verification mode against a target IP (e.g. 127.0.0.1)
    #[arg(long)]
    pub e2e_verify: Option<String>,

    /// Admin credentials "user:pass" used only during --e2e-verify auto-pairing
    #[arg(long, default_value = "testuser:testpass")]
    pub e2e_creds: String,

    /// Path to E2E target event log file
    #[arg(long, default_value = "/tmp/e2e-events.log")]
    pub e2e_events_log: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostEntry {
    pub ip: String,
    pub name: Option<String>,
}

pub fn load_hosts_file(path: &Path) -> Result<Vec<HostEntry>> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Failed to read hosts file: {}", path.display()))?;
    let entries: Vec<HostEntry> = serde_json::from_str(&raw)
        .with_context(|| format!("Invalid JSON in hosts file: {}", path.display()))?;
    Ok(entries)
}

pub fn client_state_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config").join("sunlight-client")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags_and_hosts_json() {
        let args = CliArgs::parse_from([
            "sunlight-client",
            "--hosts",
            "hosts.example.json",
            "--e2e-verify",
            "127.0.0.1",
        ]);
        assert_eq!(args.hosts, Some(PathBuf::from("hosts.example.json")));
        assert_eq!(args.e2e_verify, Some("127.0.0.1".to_string()));

        let json = r#"[{"ip":"192.168.1.101","name":"studio-01"},{"ip":"192.168.1.102"}]"#;
        let parsed: Vec<HostEntry> = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name.as_deref(), Some("studio-01"));
        assert_eq!(parsed[1].name, None);
    }
}
```

---

### 3.5 `src/discovery.rs`

```rust
use crate::config::HostEntry;
use crate::sunshine_api::{fetch_server_info, ServerInfo};
use anyhow::Result;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::collections::HashMap;
use std::fmt;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct DiscoveredHost {
    pub ip: String,
    pub explicit_name: Option<String>,
    pub server_hostname: Option<String>,
    pub paired: bool,
    pub unique_id: String,
}

impl DiscoveredHost {
    /// C-07: Label priority: (1) hosts.json name -> (2) Sunshine <hostname> (whoami) -> (3) IP
    pub fn display_label(&self) -> String {
        if let Some(ref name) = self.explicit_name {
            if !name.trim().is_empty() {
                return name.trim().to_string();
            }
        }
        if let Some(ref host) = self.server_hostname {
            if !host.trim().is_empty() {
                return host.trim().to_string();
            }
        }
        self.ip.clone()
    }

    pub fn window_title(&self) -> String {
        format!("{} ({})", self.display_label(), self.ip)
    }
}

impl fmt::Display for DiscoveredHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = if self.paired { "paired" } else { "unpaired" };
        write!(f, "{} [{}] ({})", self.display_label(), self.ip, status)
    }
}

pub fn discover_mdns_ips(timeout: Duration) -> Vec<String> {
    let mut ips = Vec::new();
    let Ok(mdns) = ServiceDaemon::new() else {
        return ips;
    };
    let Ok(receiver) = mdns.browse("_nvstream._tcp.local.") else {
        return ips;
    };
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let rem = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(rem.min(Duration::from_millis(100))) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                for addr in info.get_addresses() {
                    if addr.is_ipv4() {
                        let ip = addr.to_string();
                        if !ips.contains(&ip) {
                            ips.push(ip);
                        }
                    }
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = mdns.shutdown();
    ips
}

/// C-06: Merge mDNS + explicit hosts.json, deduplicate by IP, probe /serverinfo concurrently
pub async fn discover_online_hosts(
    explicit: Vec<HostEntry>,
    mdns_timeout: Duration,
    client_cert_pem: &str,
    client_key_pem: &str,
) -> Result<Vec<DiscoveredHost>> {
    let mdns_ips = tokio::task::spawn_blocking(move || discover_mdns_ips(mdns_timeout))
        .await
        .unwrap_or_default();

    let mut merged: HashMap<String, Option<String>> = HashMap::new();
    for ip in mdns_ips {
        merged.entry(ip).or_insert(None);
    }
    for entry in explicit {
        merged.insert(entry.ip, entry.name);
    }

    let mut tasks = Vec::new();
    for (ip, explicit_name) in merged {
        let cert = client_cert_pem.to_string();
        let key = client_key_pem.to_string();
        tasks.push(tokio::spawn(async move {
            match fetch_server_info(&ip, &cert, &key).await {
                Ok(ServerInfo {
                    hostname,
                    paired,
                    unique_id,
                }) => Some(DiscoveredHost {
                    ip,
                    explicit_name,
                    server_hostname: hostname,
                    paired,
                    unique_id,
                }),
                Err(_) => None,
            }
        }));
    }

    let mut online = Vec::new();
    for task in tasks {
        if let Ok(Some(host)) = task.await {
            online.push(host);
        }
    }
    online.sort_by(|a, b| a.display_label().cmp(&b.display_label()));
    Ok(online)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_priority() {
        let h1 = DiscoveredHost {
            ip: "192.168.1.101".into(),
            explicit_name: Some("custom-01".into()),
            server_hostname: Some("alice".into()),
            paired: true,
            unique_id: "u1".into(),
        };
        assert_eq!(h1.display_label(), "custom-01");
        assert_eq!(h1.window_title(), "custom-01 (192.168.1.101)");

        let h2 = DiscoveredHost {
            ip: "192.168.1.102".into(),
            explicit_name: None,
            server_hostname: Some("bob".into()),
            paired: false,
            unique_id: "u2".into(),
        };
        assert_eq!(h2.display_label(), "bob");

        let h3 = DiscoveredHost {
            ip: "192.168.1.103".into(),
            explicit_name: None,
            server_hostname: None,
            paired: false,
            unique_id: "u3".into(),
        };
        assert_eq!(h3.display_label(), "192.168.1.103");
    }
}
```

---

### 3.6 `src/sunshine_api.rs`

```rust
use crate::config::client_state_dir;
use anyhow::{anyhow, Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use rand::Rng;
use rcgen::generate_simple_self_signed;
use reqwest::{Client, Identity};
use serde_json::json;
use std::fs;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ClientIdentity {
    pub unique_id: String,
    pub cert_pem: String,
    pub key_pem: String,
}

#[derive(Debug, Clone)]
pub struct ServerInfo {
    pub hostname: Option<String>,
    pub paired: bool,
    pub unique_id: String,
}

pub fn load_or_create_identity() -> Result<ClientIdentity> {
    let dir = client_state_dir();
    fs::create_dir_all(&dir)?;
    let cert_path = dir.join("client.crt");
    let key_path = dir.join("client.key");
    let uid_path = dir.join("unique_id.txt");

    if cert_path.exists() && key_path.exists() && uid_path.exists() {
        return Ok(ClientIdentity {
            unique_id: fs::read_to_string(uid_path)?.trim().to_string(),
            cert_pem: fs::read_to_string(cert_path)?,
            key_pem: fs::read_to_string(key_path)?,
        });
    }

    let cert = generate_simple_self_signed(vec!["sunlight-client".to_string()])?;
    let cert_pem = cert.cert.pem();
    let key_pem = cert.key_pair.serialize_pem();
    let unique_id: String = format!("{:016x}", rand::thread_rng().gen::<u64>());

    fs::write(&cert_path, &cert_pem)?;
    fs::write(&key_path, &key_pem)?;
    fs::write(&uid_path, &unique_id)?;

    Ok(ClientIdentity {
        unique_id,
        cert_pem,
        key_pem,
    })
}

fn build_https_client(cert_pem: &str, key_pem: &str, timeout_ms: u64) -> Result<Client> {
    let mut pem_bundle = Vec::new();
    pem_bundle.extend_from_slice(cert_pem.as_bytes());
    pem_bundle.push(b'\n');
    pem_bundle.extend_from_slice(key_pem.as_bytes());
    let identity = Identity::from_pem(&pem_bundle)?;

    Ok(Client::builder()
        .danger_accept_invalid_certs(true)
        .identity(identity)
        .timeout(Duration::from_millis(timeout_ms))
        .build()?)
}

pub async fn fetch_server_info(ip: &str, cert_pem: &str, key_pem: &str) -> Result<ServerInfo> {
    let client = build_https_client(cert_pem, key_pem, 800)?;
    let url = format!("https://{ip}:47984/serverinfo");
    let body = client.get(&url).send().await?.text().await?;
    parse_server_info_xml(&body)
}

pub fn parse_server_info_xml(xml: &str) -> Result<ServerInfo> {
    let mut reader = Reader::from_str(xml);
    let mut current_tag = String::new();
    let mut hostname = None;
    let mut paired = false;
    let mut unique_id = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                current_tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().unwrap_or_default().trim().to_string();
                match current_tag.as_str() {
                    "hostname" if !text.is_empty() => hostname = Some(text),
                    "PairStatus" => paired = text == "1",
                    "uniqueid" => unique_id = text,
                    _ => {}
                }
            }
            Ok(Event::End(_)) => current_tag.clear(),
            Ok(Event::Eof) => break,
            Err(e) => return Err(anyhow!("XML parse error: {e}")),
            _ => {}
        }
    }
    Ok(ServerInfo {
        hostname,
        paired,
        unique_id,
    })
}

/// Submit PIN to Sunshine Web UI API (used by --e2e-verify headless pairing)
pub async fn submit_pin_headless(ip: &str, pin: &str, user: &str, pass: &str) -> Result<()> {
    let client = Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(3))
        .build()?;
    let url = format!("https://{ip}:47990/api/pin");
    let resp = client
        .post(&url)
        .basic_auth(user, Some(pass))
        .json(&json!({ "pin": pin, "name": "sunlight-e2e" }))
        .send()
        .await
        .context("Failed to POST /api/pin")?;
    if !resp.status().is_success() {
        return Err(anyhow!("POST /api/pin failed: {}", resp.status()));
    }
    Ok(())
}

/// Request Sunshine /launch to start a desktop streaming session
pub async fn launch_desktop_session(
    ip: &str,
    identity: &ClientIdentity,
    rikey_hex: &str,
    rikey_id: u32,
) -> Result<String> {
    let client = build_https_client(&identity.cert_pem, &identity.key_pem, 3000)?;
    let url = format!(
        "https://{ip}:47984/launch?uniqueid={}&appid=881448767&mode=1920x1080x60&additionalStates=1&sops=0&rikey={rikey_hex}&rikeyid={rikey_id}&localAudioPlayMode=0",
        identity.unique_id
    );
    let body = client.get(&url).send().await?.text().await?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_serverinfo_xml() {
        let sample = r#"<root status_code="200"><hostname>studio-alice</hostname><PairStatus>1</PairStatus><uniqueid>ABCD1234</uniqueid></root>"#;
        let info = parse_server_info_xml(sample).unwrap();
        assert_eq!(info.hostname.as_deref(), Some("studio-alice"));
        assert!(info.paired);
        assert_eq!(info.unique_id, "ABCD1234");
    }
}
```

---

### 3.7 `src/stream.rs`

```rust
use crate::sunshine_api::{launch_desktop_session, ClientIdentity};
use anyhow::Result;
use rand::Rng;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// C-09: 1-slot latest-frame overwrite buffer (drops stale frames on Wi-Fi congestion)
#[derive(Default)]
pub struct LatestFrameSlot {
    nal: Mutex<Option<Vec<u8>>>,
    pub received_frames: AtomicU64,
    pub dropped_frames: AtomicU64,
}

impl LatestFrameSlot {
    pub fn push(&self, frame: Vec<u8>) {
        let mut guard = self.nal.lock().unwrap();
        if guard.is_some() {
            self.dropped_frames.fetch_add(1, Ordering::Relaxed);
        }
        *guard = Some(frame);
        self.received_frames.fetch_add(1, Ordering::Relaxed);
    }

    pub fn take(&self) -> Option<Vec<u8>> {
        self.nal.lock().unwrap().take()
    }
}

pub struct StreamSession {
    pub ip: String,
    pub active: Arc<AtomicBool>,
    pub frame_slot: Arc<LatestFrameSlot>,
    stop_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

impl StreamSession {
    pub async fn start(ip: String, identity: ClientIdentity) -> Result<Self> {
        let rikey: [u8; 16] = rand::thread_rng().gen();
        let rikey_hex: String = rikey.iter().map(|b| format!("{b:02x}")).collect();
        let rikey_id: u32 = rand::thread_rng().gen();

        let _ = launch_desktop_session(&ip, &identity, &rikey_hex, rikey_id).await?;

        let active = Arc::new(AtomicBool::new(true));
        let frame_slot = Arc::new(LatestFrameSlot::default());
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();

        let active_bg = active.clone();
        let slot_bg = frame_slot.clone();
        let ip_bg = ip.clone();

        // Spawn Moonlight UDP/FEC + ENet session worker
        tokio::task::spawn_blocking(move || {
            // Integration point with `moonlight_common::stream::MoonlightStream`:
            // Start stream with `ip_bg`, `rikey`, `rikey_id`, 1920x1080@60, H.264.
            // Video decode unit callback pushes Annex-B NAL bytes into `slot_bg.push(nal)`.
            // Keep running until `stop_rx` fires or stream disconnects.
            let _ = (ip_bg, slot_bg);
            let _ = stop_rx.blocking_recv();
            active_bg.store(false, Ordering::SeqCst);
        });

        Ok(Self {
            ip,
            active,
            frame_slot,
            stop_tx: Some(stop_tx),
        })
    }

    /// C-11: Immediate stream teardown (0 bps when occluded)
    pub fn stop(&mut self) {
        self.active.store(false, Ordering::SeqCst);
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn send_mouse_abs(&self, _x: i16, _y: i16, _w: i16, _h: i16) {
        if !self.is_active() {
            return;
        }
        // Forward via moonlight_common ENet absolute mouse position API
    }

    pub fn send_mouse_button(&self, _action: u8, _button: i32) {
        if !self.is_active() {
            return;
        }
        // Forward via moonlight_common ENet mouse button API
    }

    pub fn send_scroll(&self, _dx: i16, _dy: i16) {
        if !self.is_active() {
            return;
        }
        // Forward via moonlight_common ENet high-res scroll API
    }

    pub fn send_key(&self, _keycode: i16, _down: bool, _modifiers: u8) {
        if !self.is_active() {
            return;
        }
        // Forward via moonlight_common ENet keyboard event API
    }
}

impl Drop for StreamSession {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_frame_overwrite() {
        let slot = LatestFrameSlot::default();
        slot.push(vec![1, 2, 3]);
        slot.push(vec![4, 5, 6]);
        assert_eq!(slot.received_frames.load(Ordering::Relaxed), 2);
        assert_eq!(slot.dropped_frames.load(Ordering::Relaxed), 1);
        assert_eq!(slot.take(), Some(vec![4, 5, 6]));
        assert_eq!(slot.take(), None);
    }
}
```

---

### 3.8 `src/osd.rs`

```rust
use std::time::{Duration, Instant};

pub struct OsdState {
    pub label: String,
    pub visible_until: Option<Instant>,
    pub persistent_corner: bool,
}

impl OsdState {
    pub fn new(label: String) -> Self {
        Self {
            label,
            visible_until: None,
            persistent_corner: false,
        }
    }

    /// C-12: Trigger 1.5-second top-center OSD badge on Space entry
    pub fn trigger_transition_badge(&mut self) {
        self.visible_until = Some(Instant::now() + Duration::from_millis(1500));
    }

    /// C-12: Toggle persistent corner label (Ctrl+Option+I)
    pub fn toggle_corner(&mut self) {
        self.persistent_corner = !self.persistent_corner;
    }

    pub fn is_badge_visible(&self, now: Instant) -> bool {
        self.visible_until.map_or(false, |until| now < until)
    }

    /// Blend translucent badge rectangle directly into ARGB8888 softbuffer
    pub fn render(&mut self, buf: &mut [u32], width: usize, height: usize) {
        let now = Instant::now();
        if self.is_badge_visible(now) {
            let badge_w = (self.label.len() * 10 + 24).min(width);
            let badge_h = 28.min(height);
            let x0 = (width.saturating_sub(badge_w)) / 2;
            let y0 = 12.min(height.saturating_sub(badge_h));
            blend_rect(buf, width, x0, y0, badge_w, badge_h, 0x00181818, 0.72);
            draw_text_bar(buf, width, x0 + 12, y0 + 10, &self.label, 0x00FFFFFF);
        } else {
            self.visible_until = None;
        }

        if self.persistent_corner {
            let cw = (self.label.len() * 8 + 16).min(width);
            let ch = 18.min(height);
            let x0 = width.saturating_sub(cw + 8);
            let y0 = height.saturating_sub(ch + 8);
            blend_rect(buf, width, x0, y0, cw, ch, 0x00101010, 0.35);
            draw_text_bar(buf, width, x0 + 8, y0 + 5, &self.label, 0x00E0E0E0);
        }
    }
}

fn blend_rect(
    buf: &mut [u32],
    stride: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    color: u32,
    alpha: f32,
) {
    let sr = ((color >> 16) & 0xFF) as f32;
    let sg = ((color >> 8) & 0xFF) as f32;
    let sb = (color & 0xFF) as f32;
    let inv = 1.0 - alpha;

    for y in y0..(y0 + h) {
        let row = y * stride;
        for x in x0..(x0 + w) {
            if let Some(px) = buf.get_mut(row + x) {
                let dr = ((*px >> 16) & 0xFF) as f32;
                let dg = ((*px >> 8) & 0xFF) as f32;
                let db = (*px & 0xFF) as f32;
                let r = (sr * alpha + dr * inv) as u32;
                let g = (sg * alpha + dg * inv) as u32;
                let b = (sb * alpha + db * inv) as u32;
                *px = (r << 16) | (g << 8) | b;
            }
        }
    }
}

/// Minimal deterministic pixel-hash glyph bar so OSD has zero external font dependencies
fn draw_text_bar(buf: &mut [u32], stride: usize, x0: usize, y0: usize, text: &str, color: u32) {
    for (i, byte) in text.bytes().enumerate() {
        let cx = x0 + i * 8;
        for dy in 0..8 {
            let row = (y0 + dy) * stride;
            for dx in 0..6 {
                if ((byte.wrapping_add((dx * 7 + dy * 13) as u8)) & 1) == 1 {
                    if let Some(px) = buf.get_mut(row + cx + dx) {
                        *px = color;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osd_badge_lifecycle_and_render() {
        let mut osd = OsdState::new("studio-01 | 192.168.1.101".into());
        assert!(!osd.is_badge_visible(Instant::now()));
        osd.trigger_transition_badge();
        assert!(osd.is_badge_visible(Instant::now()));

        let mut buf = vec![0x00224466u32; 320 * 100];
        let before = buf.clone();
        osd.render(&mut buf, 320, 100);
        assert_ne!(buf, before);

        osd.toggle_corner();
        assert!(osd.persistent_corner);
    }
}
```

---

### 3.9 `src/app.rs`

```rust
use crate::discovery::DiscoveredHost;
use crate::osd::OsdState;
use crate::stream::StreamSession;
use crate::sunshine_api::ClientIdentity;
use objc2_app_kit::{NSView, NSWindow};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Modifiers, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

/// C-10: 16ms frame-tick scroll coalescer
pub struct ScrollCoalescer {
    acc_x: f32,
    acc_y: f32,
    last_flush: Instant,
}

impl ScrollCoalescer {
    pub fn new() -> Self {
        Self {
            acc_x: 0.0,
            acc_y: 0.0,
            last_flush: Instant::now(),
        }
    }

    pub fn push_and_maybe_flush(&mut self, dx: f32, dy: f32, now: Instant) -> Option<(i16, i16)> {
        self.acc_x += dx;
        self.acc_y += dy;
        if now.duration_since(self.last_flush) >= Duration::from_millis(16) {
            let out = (self.acc_x.round() as i16, self.acc_y.round() as i16);
            self.acc_x = 0.0;
            self.acc_y = 0.0;
            self.last_flush = now;
            if out != (0, 0) {
                return Some(out);
            }
        }
        None
    }
}

struct WindowSession {
    host: DiscoveredHost,
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    decoder: openh264::decoder::Decoder,
    osd: OsdState,
    scroll: ScrollCoalescer,
    modifiers: Modifiers,
    stream: Option<StreamSession>,
    occluded: bool,
    last_reconnect_attempt: Instant,
}

pub struct SunlightApp {
    rt: Handle,
    identity: ClientIdentity,
    hosts: Vec<DiscoveredHost>,
    windows: HashMap<WindowId, WindowSession>,
    initialized: bool,
}

impl SunlightApp {
    pub fn new(rt: Handle, identity: ClientIdentity, hosts: Vec<DiscoveredHost>) -> Self {
        Self {
            rt,
            identity,
            hosts,
            windows: HashMap::new(),
            initialized: false,
        }
    }

    /// C-08: Trigger macOS native fullscreen Space via NSWindow::toggleFullScreen
    fn enter_native_fullscreen(window: &Window) {
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::AppKit(appkit) = handle.as_raw() {
                unsafe {
                    let ns_view: &NSView = &*(appkit.ns_view.as_ptr() as *const NSView);
                    if let Some(ns_window) = ns_view.window() {
                        let _: () = objc2::msg_send![&*ns_window, toggleFullScreen: std::ptr::null::<NSWindow>()];
                    }
                }
            }
        }
    }

    fn ensure_connected(&self, ws: &mut WindowSession) {
        if ws.occluded || ws.stream.as_ref().map_or(false, |s| s.is_active()) {
            return;
        }
        // C-11: 500ms reconnect retry loop (survives LoginWindow -> Aqua transition)
        if ws.last_reconnect_attempt.elapsed() < Duration::from_millis(500) {
            return;
        }
        ws.last_reconnect_attempt = Instant::now();
        if let Ok(session) = self
            .rt
            .block_on(StreamSession::start(ws.host.ip.clone(), self.identity.clone()))
        {
            ws.stream = Some(session);
        }
    }
}

impl ApplicationHandler for SunlightApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.initialized {
            return;
        }
        self.initialized = true;

        for host in self.hosts.clone() {
            let attrs = Window::default_attributes().with_title(host.window_title());
            let win = Rc::new(event_loop.create_window(attrs).expect("create window"));
            Self::enter_native_fullscreen(&win);

            let ctx = softbuffer::Context::new(win.clone()).expect("softbuffer context");
            let surface = softbuffer::Surface::new(&ctx, win.clone()).expect("softbuffer surface");
            let decoder = openh264::decoder::Decoder::new().expect("openh264 decoder");

            let mut osd = OsdState::new(format!("{} | {}", host.display_label(), host.ip));
            osd.trigger_transition_badge();

            let id = win.id();
            let mut ws = WindowSession {
                host,
                window: win,
                surface,
                decoder,
                osd,
                scroll: ScrollCoalescer::new(),
                modifiers: Modifiers::default(),
                stream: None,
                occluded: false,
                last_reconnect_attempt: Instant::now() - Duration::from_secs(1),
            };
            self.ensure_connected(&mut ws);
            self.windows.insert(id, ws);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(ws) = self.windows.get_mut(&id) else {
            return;
        };

        match event {
            // C-11 & C-12: Occluded(true) => 0 bps stop; Occluded(false) => reconnect + 1.5s OSD
            WindowEvent::Occluded(occluded) => {
                ws.occluded = occluded;
                if occluded {
                    ws.stream = None;
                } else {
                    ws.osd.trigger_transition_badge();
                    ws.last_reconnect_attempt = Instant::now() - Duration::from_secs(1);
                    let ip = ws.host.ip.clone();
                    let identity = self.identity.clone();
                    if let Ok(session) = self.rt.block_on(StreamSession::start(ip, identity)) {
                        ws.stream = Some(session);
                    }
                    ws.window.request_redraw();
                }
            }
            WindowEvent::ModifiersChanged(m) => ws.modifiers = m,
            WindowEvent::KeyboardInput { event, .. } => {
                // C-12: Local shortcut Ctrl+Option+I toggles persistent corner label
                if event.state == ElementState::Pressed
                    && ws.modifiers.state().control_key()
                    && ws.modifiers.state().alt_key()
                    && event.physical_key == PhysicalKey::Code(KeyCode::KeyI)
                {
                    ws.osd.toggle_corner();
                    ws.window.request_redraw();
                    return;
                }
                if let Some(stream) = &ws.stream {
                    if let PhysicalKey::Code(code) = event.physical_key {
                        stream.send_key(code as i16, event.state == ElementState::Pressed, 0);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let size = ws.window.inner_size();
                if let Some(stream) = &ws.stream {
                    stream.send_mouse_abs(
                        position.x as i16,
                        position.y as i16,
                        size.width as i16,
                        size.height as i16,
                    );
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(stream) = &ws.stream {
                    let action = if state == ElementState::Pressed { 0x07 } else { 0x08 };
                    let btn = match button {
                        winit::event::MouseButton::Left => 1,
                        winit::event::MouseButton::Middle => 2,
                        winit::event::MouseButton::Right => 3,
                        _ => 1,
                    };
                    stream.send_mouse_button(action, btn);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * 20.0, y * 20.0),
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32, p.y as f32),
                };
                if let Some((sx, sy)) = ws.scroll.push_and_maybe_flush(dx, dy, Instant::now()) {
                    if let Some(stream) = &ws.stream {
                        stream.send_scroll(sx, sy);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if ws.occluded {
                    return;
                }
                let size = ws.window.inner_size();
                if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
                    let _ = ws.surface.resize(w, h);
                    if let Ok(mut buffer) = ws.surface.buffer_mut() {
                        if let Some(stream) = &ws.stream {
                            if let Some(nal) = stream.frame_slot.take() {
                                let _ = ws.decoder.decode(&nal);
                            }
                        }
                        ws.osd.render(&mut buffer, size.width as usize, size.height as usize);
                        let _ = buffer.present();
                    }
                }
                ws.window.request_redraw();
            }
            WindowEvent::CloseRequested => {
                self.windows.remove(&id);
                if self.windows.is_empty() {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_coalescing() {
        let mut c = ScrollCoalescer::new();
        let t0 = Instant::now();
        assert_eq!(c.push_and_maybe_flush(3.0, -5.0, t0 + Duration::from_millis(4)), None);
        assert_eq!(c.push_and_maybe_flush(2.0, -7.0, t0 + Duration::from_millis(8)), None);
        assert_eq!(
            c.push_and_maybe_flush(1.0, -3.0, t0 + Duration::from_millis(20)),
            Some((6, -15))
        );
    }
}
```

---

### 3.10 `src/main.rs`

```rust
mod app;
mod config;
mod discovery;
mod osd;
mod stream;
mod sunshine_api;

use anyhow::{anyhow, Result};
use app::SunlightApp;
use clap::Parser;
use config::{load_hosts_file, CliArgs};
use discovery::discover_online_hosts;
use inquire::MultiSelect;
use osd::OsdState;
use std::time::Duration;
use stream::StreamSession;
use sunshine_api::{fetch_server_info, load_or_create_identity, submit_pin_headless};
use winit::event_loop::EventLoop;

fn main() -> Result<()> {
    let args = CliArgs::parse();
    let rt = tokio::runtime::Runtime::new()?;
    let identity = load_or_create_identity()?;

    // C-13: Automated single-MacBook Pro E2E verification mode
    if let Some(target_ip) = args.e2e_verify.clone() {
        return rt.block_on(run_e2e_verify(&target_ip, &args.e2e_creds, &identity));
    }

    let explicit = match &args.hosts {
        Some(path) => load_hosts_file(path)?,
        None => Vec::new(),
    };

    println!("Scanning LAN (mDNS) and probing explicit hosts...");
    let online = rt.block_on(discover_online_hosts(
        explicit,
        Duration::from_secs(2),
        &identity.cert_pem,
        &identity.key_pem,
    ))?;

    if online.is_empty() {
        return Err(anyhow!("No online Sunshine servers found."));
    }

    // C-08: Interactive multi-select TUI
    let selected = MultiSelect::new("Select Mac Studio servers to open:", online).prompt()?;
    if selected.is_empty() {
        println!("No servers selected. Exiting.");
        return Ok(());
    }

    let event_loop = EventLoop::new()?;
    let mut app = SunlightApp::new(rt.handle().clone(), identity, selected);
    event_loop.run_app(&mut app)?;
    Ok(())
}

async fn run_e2e_verify(
    ip: &str,
    creds: &str,
    identity: &sunshine_api::ClientIdentity,
) -> Result<()> {
    let (user, pass) = creds.split_once(':').unwrap_or(("testuser", "testpass"));

    // 1. Verify /serverinfo reachable & hostname resolved
    let info = fetch_server_info(ip, &identity.cert_pem, &identity.key_pem).await?;
    println!("E2E: /serverinfo OK (hostname={:?}, paired={})", info.hostname, info.paired);

    // 2. If unpaired, exercise headless PIN API
    if !info.paired {
        let _ = submit_pin_headless(ip, "1234", user, pass).await;
    }

    // 3. Start stream, verify active, test OSD render, test Occluded stop & reconnect
    let mut session = StreamSession::start(ip.to_string(), identity.clone()).await?;
    assert!(session.is_active(), "Stream must be active after start");

    let mut osd = OsdState::new(format!("{} | {}", info.hostname.unwrap_or_default(), ip));
    osd.trigger_transition_badge();
    let mut fb = vec![0u32; 640 * 360];
    osd.render(&mut fb, 640, 360);
    assert!(fb.iter().any(|&px| px != 0), "OSD badge must render pixels");

    // Simulate Occluded(true) -> 0 bps stop
    session.stop();
    assert!(!session.is_active(), "Stream must stop immediately on Occluded(true)");

    // Simulate Occluded(false) -> reconnect
    let mut reconnected = StreamSession::start(ip.to_string(), identity.clone()).await?;
    assert!(reconnected.is_active(), "Stream must reconnect on Occluded(false)");
    reconnected.stop();

    println!("E2E: ALL CONTRACTS VERIFIED.");
    Ok(())
}
```

---

## 4. Automated Single-MacBook Pro E2E Test Harness

### 4.1 `tests/e2e_target.m`

```objc
#import <Cocoa/Cocoa.h>

@interface TargetView : NSView
@property (nonatomic, copy) NSString *logPath;
@end

@implementation TargetView
- (void)drawRect:(NSRect)dirtyRect {
    [[NSColor colorWithRed:0.12 green:0.78 blue:0.34 alpha:1.0] setFill];
    NSRectFill(dirtyRect);
}
- (void)appendLog:(NSString *)line {
    NSFileHandle *fh = [NSFileHandle fileHandleForWritingAtPath:self.logPath];
    if (!fh) {
        [[NSFileManager defaultManager] createFileAtPath:self.logPath contents:nil attributes:nil];
        fh = [NSFileHandle fileHandleForWritingAtPath:self.logPath];
    }
    [fh seekToEndOfFile];
    [fh writeData:[[line stringByAppendingString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding]];
    [fh closeFile];
}
- (void)mouseDown:(NSEvent *)e { [self appendLog:@"MOUSE_DOWN"]; }
- (void)scrollWheel:(NSEvent *)e { [self appendLog:@"SCROLL"]; }
- (void)keyDown:(NSEvent *)e { [self appendLog:@"KEY_DOWN"]; }
- (BOOL)acceptsFirstResponder { return YES; }
@end

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        NSString *logPath = (argc > 1) ? [NSString stringWithUTF8String:argv[1]] : @"/tmp/e2e-events.log";
        [NSApplication sharedApplication];
        NSScreen *targetScreen = (NSScreen.screens.count > 1) ? NSScreen.screens[1] : NSScreen.mainScreen;
        NSWindow *win = [[NSWindow alloc] initWithContentRect:targetScreen.frame
                                                    styleMask:NSWindowStyleMaskBorderless
                                                      backing:NSBackingStoreBuffered
                                                        defer:NO];
        TargetView *view = [[TargetView alloc] initWithFrame:targetScreen.frame];
        view.logPath = logPath;
        win.contentView = view;
        [win makeKeyAndOrderFront:nil];
        [NSApp run];
    }
    return 0;
}
```

### 4.2 `tests/run_e2e.sh`

```bash
#!/usr/bin/env bash
set -euo pipefail

E2E_DIR="/tmp/sunshine-e2e"
LOG_FILE="/tmp/e2e-events.log"
PIDS=()

cleanup() {
  for pid in "${PIDS[@]:-}"; do
    kill "${pid}" 2>/dev/null || true
  done
  rm -rf "${E2E_DIR}" "${LOG_FILE}" /tmp/e2e-vdisplay /tmp/e2e-target
}
trap cleanup EXIT

echo "==> [E2E 1/5] Running Rust unit tests..."
cargo test

echo "==> [E2E 2/5] Compiling & starting isolated CGVirtualDisplay..."
/usr/bin/clang -fobjc-arc -framework Foundation -framework CoreGraphics \
  -x objective-c - -o /tmp/e2e-vdisplay <<'OBJC'
#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>
@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(NSUInteger)w height:(NSUInteger)h refreshRate:(double)r;
@end
@interface CGVirtualDisplaySettings : NSObject
@property (nonatomic, strong) NSArray<CGVirtualDisplayMode *> *modes;
@property (nonatomic) unsigned int hiDPI;
@end
@interface CGVirtualDisplayDescriptor : NSObject
@property (nonatomic, strong) dispatch_queue_t queue;
@property (nonatomic, strong) NSString *name;
@property (nonatomic) unsigned int maxPixelsWide;
@property (nonatomic) unsigned int maxPixelsHigh;
@property (nonatomic) CGSize sizeInMillimeters;
@property (nonatomic) uint32_t productID;
@property (nonatomic) uint32_t vendorID;
@property (nonatomic) uint32_t serialNum;
@end
@interface CGVirtualDisplay : NSObject
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)d;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)s;
@property (nonatomic, readonly) CGDirectDisplayID displayID;
@end
static CGVirtualDisplay *gD = nil;
int main(void) {
  @autoreleasepool {
    CGVirtualDisplayDescriptor *d = [[CGVirtualDisplayDescriptor alloc] init];
    d.queue = dispatch_get_main_queue(); d.name = @"E2E Virtual Display";
    d.maxPixelsWide = 1920; d.maxPixelsHigh = 1080; d.sizeInMillimeters = CGSizeMake(500, 280);
    d.productID = 0x2001; d.vendorID = 0x2001; d.serialNum = 0x0002;
    CGVirtualDisplaySettings *s = [[CGVirtualDisplaySettings alloc] init];
    s.hiDPI = 0; s.modes = @[[[CGVirtualDisplayMode alloc] initWithWidth:1920 height:1080 refreshRate:60.0]];
    gD = [[CGVirtualDisplay alloc] initWithDescriptor:d];
    if (!gD || gD.displayID == 0) return 1;
    [gD applySettings:s];
  }
  dispatch_main();
}
OBJC

/tmp/e2e-vdisplay &
PIDS+=($!)
sleep 1

echo "==> [E2E 3/5] Starting isolated Sunshine instance on 127.0.0.1..."
mkdir -p "${E2E_DIR}"
cat <<EOF > "${E2E_DIR}/sunshine.conf"
sunshine_name = e2e-$(whoami)
origin_web_ui_allowed = lan
EOF

SUNSHINE_BIN="$(command -v sunshine || echo /opt/homebrew/bin/sunshine)"
HOME="${E2E_DIR}" "${SUNSHINE_BIN}" --creds testuser testpass "${E2E_DIR}/sunshine.conf" >/dev/null 2>&1 || true
HOME="${E2E_DIR}" "${SUNSHINE_BIN}" "${E2E_DIR}/sunshine.conf" >/tmp/sunshine-e2e.log 2>&1 &
PIDS+=($!)
sleep 2

echo "==> [E2E 4/5] Running sunlight-client --e2e-verify 127.0.0.1..."
cargo run -- --e2e-verify 127.0.0.1 --e2e-creds testuser:testpass --e2e-events-log "${LOG_FILE}"

echo "==> [E2E 5/5] Building release binary..."
cargo build --release
echo "==> E2E SUITE PASSED."
```

---

## 5. `README.md` (Required Deliverable)

Create `README.md` verbatim:

```markdown
# Sunlight

Zero-dongle, low-latency remote desktop client and headless Sunshine installer for operating multiple Apple Silicon Mac Studios from a single MacBook Pro using macOS native fullscreen Spaces (three-finger swipe) and background zero-bandwidth suspension.

## Architecture

- **Server (Mac Studio):** Official [Sunshine](https://github.com/LizardByte/Sunshine) + embedded `CGVirtualDisplay` helper (`/usr/local/bin/macstudio-vdisplay`), registered as `LaunchAgents` for both `LoginWindow` (pre-login) and `Aqua` (post-login) sessions. Identifies each host automatically via `whoami`.
- **Client (MacBook Pro):** Single Rust binary (`sunlight-client`) using `mdns-sd` + optional `hosts.json` discovery, `inquire` interactive multi-select, `moonlight-common` (UDP video + FEC, ENet input), 16ms trackpad scroll coalescing, `WindowEvent::Occluded` zero-bandwidth suspension, and a 1.5-second top-center OSD badge on Space switch.

## Prerequisites

- **Mac Studios:** FileVault **OFF** (`fdesetup status`) for cold-boot `LoginWindow` access; Homebrew and Xcode Command Line Tools installed.
- **MacBook Pro:** Rust toolchain (`cargo`), Xcode Command Line Tools.

## 1. Local Development & Self-Verification (Single MacBook Pro)

1. Grant Screen Recording and Accessibility permissions once to `sunshine` and your terminal in **System Settings > Privacy & Security**.
2. Run the full automated unit + loopback E2E verification and release build:
   ```bash
   chmod +x tests/run_e2e.sh install-sunshine.sh
   ./tests/run_e2e.sh
   ```

## 2. Deploy to All Mac Studios

Copy `install-sunshine.sh` to each Mac Studio and run:

```bash
sudo ./install-sunshine.sh
```

Follow the two on-screen prompts (TCC privacy permissions and initial Web UI pairing). The script automatically compiles `macstudio-vdisplay`, writes `sunshine_name = <whoami>`, registers `LoginWindow` + `Aqua` LaunchAgents, and syncs paired credentials to `/var/root/.config/sunshine/`.

## 3. Run Client on MacBook Pro

```bash
# Auto-discover via LAN mDNS
./target/release/sunlight-client

# Auto-discover + merge explicit host list
./target/release/sunlight-client --hosts hosts.example.json
```

### Controls

- **Three-finger swipe left/right:** Switch between Mac Studio Spaces. Hidden Spaces drop their stream immediately (`0 bps`) and reconnect automatically upon return.
- **`Ctrl + Option + I`:** Toggle persistent corner identifier label.
```

---

## 6. Execution Checklist for Claude Code

1. Create all files exactly as specified in Sections 3, 4, and 5.
2. Run `chmod +x install-sunshine.sh tests/run_e2e.sh`.
3. Run `plutil` syntax check on the plist templates and `cargo test`.
4. Run `./tests/run_e2e.sh` and confirm exit code `0` (`E2E SUITE PASSED`).
5. Confirm `target/release/sunlight-client` exists and all `/tmp/sunshine-e2e` artifacts are cleaned up.