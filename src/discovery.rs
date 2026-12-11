use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent};
use serde::Deserialize;

use crate::identity::ClientIdentity;
use crate::sunshine_api::{HostEndpoint, ServerInfo, TlsTrust, fetch_server_info};

pub type ProbeFuture = Pin<Box<dyn Future<Output = Result<ServerInfo, String>> + Send + 'static>>;

pub trait HostProbe: Send + Sync {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture;
}

pub struct HttpHostProbe {
    identity: ClientIdentity,
    trust: TlsTrust,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl HttpHostProbe {
    pub fn new(identity: ClientIdentity, trust: TlsTrust) -> Self {
        Self { identity, trust }
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl HostProbe for HttpHostProbe {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture {
        let identity = self.identity.clone();
        let trust = self.trust.clone();
        Box::pin(async move {
            fetch_server_info(&endpoint, &identity, &trust, Duration::from_millis(800))
                .await
                .map_err(|error| error.to_string())
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExplicitHost {
    pub ip: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredHost {
    pub ip: String,
    pub label: String,
    pub server_hostname: String,
    pub paired: bool,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl fmt::Display for DiscoveredHost {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = if self.paired { "paired" } else { "unpaired" };
        write!(formatter, "{} ({}) [{}]", self.label, self.ip, status)
    }
}

pub fn resolve_label(
    explicit_name: Option<&str>,
    server_hostname: Option<&str>,
    ip: &str,
) -> String {
    if let Some(name) = explicit_name
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return name.to_string();
    }
    if let Some(hostname) = server_hostname
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return hostname.to_string();
    }
    ip.to_string()
}

pub fn merge_candidates(
    mdns_ips: &[String],
    explicit: &[ExplicitHost],
) -> BTreeMap<String, Option<String>> {
    let mut merged = BTreeMap::new();
    for ip in mdns_ips {
        let trimmed = ip.trim();
        if !trimmed.is_empty() {
            merged.entry(trimmed.to_string()).or_insert(None);
        }
    }
    for host in explicit {
        let trimmed = host.ip.trim();
        if trimmed.is_empty() {
            continue;
        }
        let explicit_name = host
            .name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string);
        merged
            .entry(trimmed.to_string())
            .and_modify(|existing| {
                if explicit_name.is_some() {
                    *existing = explicit_name.clone();
                }
            })
            .or_insert(explicit_name);
    }
    merged
}

pub fn scan_mdns_sunshine(duration: Duration) -> Vec<String> {
    let mut addresses = Vec::new();
    let Ok(daemon) = ServiceDaemon::new() else {
        return addresses;
    };
    let Ok(receiver) = daemon.browse("_nvstream._tcp.local.") else {
        let _ = daemon.shutdown();
        return addresses;
    };

    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                addresses.extend(info.get_addresses_v4().iter().map(ToString::to_string));
            }
            Ok(_) => {}
            Err(_) => {}
        }
    }
    let _ = daemon.shutdown();
    addresses
}

pub fn load_explicit_hosts(path: &Path) -> Result<Vec<ExplicitHost>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("parse {}: {error}", path.display()))
}

pub async fn probe_candidates_with(
    candidates: BTreeMap<String, Option<String>>,
    probe: Arc<dyn HostProbe>,
    timeout: Duration,
) -> Vec<DiscoveredHost> {
    let mut handles = Vec::with_capacity(candidates.len());
    for (ip, explicit_name) in candidates {
        let probe = probe.clone();
        handles.push(tokio::spawn(async move {
            let endpoint = HostEndpoint::new(ip.clone());
            let info = tokio::time::timeout(timeout, probe.probe(endpoint))
                .await
                .ok()?
                .ok()?;
            let label = resolve_label(explicit_name.as_deref(), Some(&info.hostname), &ip);
            Some(DiscoveredHost {
                ip,
                label,
                server_hostname: info.hostname,
                paired: info.paired,
            })
        }));
    }

    let mut online = Vec::new();
    for handle in handles {
        if let Ok(Some(host)) = handle.await {
            online.push(host);
        }
    }
    online.sort_by(|left, right| left.label.cmp(&right.label).then(left.ip.cmp(&right.ip)));
    online
}

pub async fn discover_online_hosts(
    explicit_path: Option<&Path>,
    scan_duration: Duration,
    identity: &ClientIdentity,
    trust: &TlsTrust,
) -> Result<Vec<DiscoveredHost>, String> {
    let explicit = match explicit_path {
        Some(path) => load_explicit_hosts(path)?,
        None => Vec::new(),
    };
    let mdns_ips = tokio::task::spawn_blocking(move || scan_mdns_sunshine(scan_duration))
        .await
        .unwrap_or_default();
    let merged = merge_candidates(&mdns_ips, &explicit);
    let probe: Arc<dyn HostProbe> = Arc::new(HttpHostProbe::new(identity.clone(), trust.clone()));
    Ok(probe_candidates_with(merged, probe, Duration::from_millis(800)).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    // @verifies C008
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c008_merge_and_label_precedence() {
        let mdns = vec!["10.0.0.2".to_string(), "10.0.0.1".to_string()];
        let explicit = vec![ExplicitHost {
            ip: "10.0.0.2".to_string(),
            name: Some("studio".to_string()),
        }];
        let merged = merge_candidates(&mdns, &explicit);
        assert_eq!(merged.len(), 2);
        assert_eq!(
            merged.get("10.0.0.2").and_then(|name| name.as_deref()),
            Some("studio")
        );
        assert_eq!(
            resolve_label(Some("studio"), Some("host"), "10.0.0.2"),
            "studio"
        );
        assert_eq!(resolve_label(None, Some("host"), "10.0.0.2"), "host");
        assert_eq!(resolve_label(Some("  "), Some(""), "10.0.0.2"), "10.0.0.2");
    }

    // @verifies C008
    #[tokio::test]
    async fn c008_production_probe_returns_only_online_hosts() {
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        struct FakeProbe;
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        impl HostProbe for FakeProbe {
            // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
            fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture {
                Box::pin(async move {
                    if endpoint.ip == "10.0.0.2" {
                        Ok(ServerInfo {
                            hostname: "studio".to_string(),
                            paired: true,
                            app_version: "7.1.431.-1".to_string(),
                            gfe_version: "3.23.0.74".to_string(),
                            current_game: 0,
                            server_codec_mode_support: 0x0100,
                        })
                    } else {
                        Err("offline".to_string())
                    }
                })
            }
        }

        let mut candidates = BTreeMap::new();
        candidates.insert("10.0.0.2".to_string(), None);
        candidates.insert("10.0.0.3".to_string(), None);
        let hosts =
            probe_candidates_with(candidates, Arc::new(FakeProbe), Duration::from_millis(100))
                .await;
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].label, "studio");
        assert!(hosts[0].paired);
    }
}
