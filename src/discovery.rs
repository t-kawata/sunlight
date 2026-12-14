use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::net::Ipv4Addr;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent};
use serde::Deserialize;

use crate::identity::ClientIdentity;
use crate::sunshine_api::{
    HostEndpoint, PinnedCertificates, ServerInfo, TlsTrust, fetch_server_info, probe_server,
};

pub type ProbeFuture = Pin<Box<dyn Future<Output = Result<ServerInfo, String>> + Send + 'static>>;

pub trait HostProbe: Send + Sync {
    // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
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
    /// Stable Sunshine identity; an address change must not change this value.
    pub uniqueid: String,
    pub paired: bool,
}

/// One resolved `_nvstream._tcp` service.
///
/// The instance and target host survive parsing so a moved server can be
/// re-resolved after DHCP changes its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceName {
    pub instance: String,
    pub target_host: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedService {
    pub instance: String,
    pub target_host: String,
    pub addresses: Vec<Ipv4Addr>,
    pub port: u16,
    pub txt: BTreeMap<String, String>,
}

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
impl ResolvedService {
    pub fn new(
        name: ServiceName,
        port: u16,
        addresses: Vec<Ipv4Addr>,
        txt: BTreeMap<String, String>,
    ) -> Self {
        Self {
            instance: name.instance,
            target_host: name.target_host,
            addresses,
            port,
            txt,
        }
    }

    pub fn endpoints(&self) -> Vec<HostEndpoint> {
        self.addresses
            .iter()
            .map(|address| HostEndpoint::new(address.to_string()))
            .collect()
    }

    pub fn matches_hostname(&self, hostname: &str) -> bool {
        let hostname = hostname.trim().to_lowercase();
        if hostname.is_empty() {
            return false;
        }
        self.instance.to_lowercase().contains(&hostname)
            || self.target_host.to_lowercase().contains(&hostname)
    }

    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn from_service_info(info: &mdns_sd::ResolvedService) -> Option<Self> {
        let fullname = info.get_fullname();
        let instance = fullname
            .split("._nvstream._tcp")
            .next()
            .unwrap_or(fullname)
            .to_string();
        let addresses: Vec<Ipv4Addr> = info.get_addresses_v4().into_iter().collect();
        if addresses.is_empty() {
            return None;
        }
        let txt = info
            .get_properties()
            .iter()
            .map(|property| (property.key().to_string(), property.val_str().to_string()))
            .collect();
        Some(Self {
            instance,
            target_host: info.get_hostname().to_string(),
            addresses,
            port: info.get_port(),
            txt,
        })
    }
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

pub fn scan_mdns_services(duration: Duration) -> Vec<ResolvedService> {
    let mut services = Vec::new();
    let Ok(daemon) = ServiceDaemon::new() else {
        return services;
    };
    let Ok(receiver) = daemon.browse("_nvstream._tcp.local.") else {
        let _ = daemon.shutdown();
        return services;
    };

    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                if let Some(service) = ResolvedService::from_service_info(&info) {
                    services.push(service);
                }
            }
            Ok(_) => {}
            Err(_) => {}
        }
    }
    let _ = daemon.shutdown();
    services
}

pub fn scan_mdns_sunshine(duration: Duration) -> Vec<String> {
    scan_mdns_services(duration)
        .into_iter()
        .flat_map(|service| {
            service
                .addresses
                .into_iter()
                .map(|address| address.to_string())
        })
        .collect()
}

/// Returns the last successful address first, then every address of the
/// matching mDNS service. When no service matches the hostname, all resolved
/// services are candidates so a renamed instance cannot strand the worker.
pub fn resolve_service_addresses(
    hostname: &str,
    last_address: Option<&str>,
    duration: Duration,
) -> Vec<HostEndpoint> {
    let services = scan_mdns_services(duration);
    let matching: Vec<&ResolvedService> = services
        .iter()
        .filter(|service| service.matches_hostname(hostname))
        .collect();
    let candidates: Vec<&ResolvedService> = if matching.is_empty() {
        services.iter().collect()
    } else {
        matching
    };

    let mut endpoints: Vec<HostEndpoint> = Vec::new();
    if let Some(last_address) = last_address {
        endpoints.push(HostEndpoint::new(last_address));
    }
    for service in candidates {
        for endpoint in service.endpoints() {
            if !endpoints.iter().any(|existing| existing.ip == endpoint.ip) {
                endpoints.push(endpoint);
            }
        }
    }
    endpoints
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationOutcome {
    pub address: String,
    pub uniqueid: String,
    pub migrated: bool,
}

#[derive(Debug, Clone, Default)]
pub struct MigrationReport {
    pub outcomes: Vec<MigrationOutcome>,
    pub migrated_any: bool,
}

/// Returns every legacy pin as a migration candidate for `host_ip`.
///
/// A DHCP move leaves the pin under the old address, so filtering by the
/// current address would strand exactly the servers this migration exists to
/// repair. The same-address pin is tried first, then the rest in a stable
/// order.
// [::TICKET::] PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-2 --for-spec --no-implementation-order`.
fn legacy_pin_candidates(identity: &ClientIdentity, host_ip: &str) -> Vec<(String, String)> {
    let mut candidates: Vec<(String, String)> = identity
        .legacy_pins()
        .map(|(address, certificate)| (address.to_string(), certificate.to_string()))
        .collect();
    candidates.sort_by(|left, right| {
        let left_priority = if left.0 == host_ip { 0 } else { 1 };
        let right_priority = if right.0 == host_ip { 0 } else { 1 };
        left_priority
            .cmp(&right_priority)
            .then_with(|| left.0.cmp(&right.0))
    });
    candidates
}

/// Moves legacy address-keyed pins to their stable `uniqueid` once the caller
/// has discovered the current address of each paired host.
///
/// The legacy certificate itself is used as the TLS trust anchor, so a host
/// whose certificate changed cannot be silently re-bound. Only a successful
/// pinned handshake that reports the discovered `uniqueid` migrates a pin.
pub async fn migrate_legacy_pins(
    identity: &mut ClientIdentity,
    hosts: &[DiscoveredHost],
    timeout: Duration,
) -> MigrationReport {
    let mut report = MigrationReport::default();
    for host in hosts {
        if identity.pinned_server(&host.uniqueid).is_ok() {
            continue;
        }
        for (address, certificate) in legacy_pin_candidates(identity, &host.ip) {
            let endpoint = HostEndpoint::new(host.ip.clone());
            let trust = TlsTrust::Pinned(PinnedCertificates::new([certificate.clone()]));
            match probe_server(&endpoint, identity, &trust, timeout).await {
                Ok(info) if info.uniqueid == host.uniqueid => {
                    let migrated = identity
                        .migrate_legacy_pin(crate::identity::LegacyPinMigration {
                            legacy_address: &address,
                            current_address: &host.ip,
                            observed_cert_pem: &certificate,
                            uniqueid: &info.uniqueid,
                            hostname: &info.hostname,
                            label: &host.label,
                        })
                        .unwrap_or_else(|error| {
                            log::warn!("legacy pin migration failed for {address}: {error}");
                            false
                        });
                    report.migrated_any |= migrated;
                    report.outcomes.push(MigrationOutcome {
                        address,
                        uniqueid: info.uniqueid,
                        migrated,
                    });
                    if migrated {
                        break;
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    log::debug!("legacy pin did not match {address}: {error}");
                }
            }
        }
    }
    report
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
                uniqueid: info.uniqueid,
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
    let mut by_identity: BTreeMap<String, DiscoveredHost> = BTreeMap::new();
    for host in online {
        let key = if host.uniqueid.is_empty() {
            host.ip.clone()
        } else {
            host.uniqueid.clone()
        };
        by_identity.entry(key).or_insert(host);
    }
    let mut online: Vec<DiscoveredHost> = by_identity.into_values().collect();
    online.sort_by(|left, right| left.label.cmp(&right.label).then(left.ip.cmp(&right.ip)));
    online
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedHost {
    pub uniqueid: String,
    pub endpoint: HostEndpoint,
}

pub fn dedupe_by_uniqueid(probed: Vec<ProbedHost>) -> BTreeMap<String, ProbedHost> {
    let mut deduplicated = BTreeMap::new();
    for host in probed {
        deduplicated.entry(host.uniqueid.clone()).or_insert(host);
    }
    deduplicated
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
        // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
        struct FakeProbe;
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        impl HostProbe for FakeProbe {
            // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
            fn probe(&self, endpoint: HostEndpoint) -> ProbeFuture {
                Box::pin(async move {
                    if endpoint.ip == "10.0.0.2" {
                        Ok(ServerInfo {
                            hostname: "studio".to_string(),
                            uniqueid: "studio-uniqueid".to_string(),
                            paired: true,
                            app_version: "7.1.431.-1".to_string(),
                            gfe_version: "3.23.0.74".to_string(),
                            current_game: 0,
                            server_codec_mode_support: 0x0100,
                            https_port: crate::sunshine_api::DEFAULT_HTTPS_PORT,
                            http_port: crate::sunshine_api::DEFAULT_HTTP_PORT,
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
        assert_eq!(hosts[0].uniqueid, "studio-uniqueid");
    }

    // @verifies C024
    #[test]
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn c024_resolved_service_keeps_instance_target_and_addresses() {
        let service = ResolvedService::new(
            ServiceName {
                instance: "sh03のMac Studio".to_string(),
                target_host: "sh03noMac-Studio.local.".to_string(),
            },
            47_989,
            vec![
                Ipv4Addr::new(192, 168, 0, 7),
                Ipv4Addr::new(192, 168, 0, 11),
            ],
            BTreeMap::new(),
        );
        assert_eq!(service.instance, "sh03のMac Studio");
        assert_eq!(service.target_host, "sh03noMac-Studio.local.");
        assert_eq!(service.addresses.len(), 2);
        assert_eq!(service.port, 47_989);
        assert!(service.matches_hostname("sh03"));
        assert!(!service.matches_hostname("sh02"));
        let endpoints = service.endpoints();
        assert_eq!(endpoints[0].ip, "192.168.0.7");
        assert_eq!(endpoints[1].ip, "192.168.0.11");
    }

    // @verifies C024
    #[test]
    // [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
    fn c024_probed_hosts_are_deduplicated_by_uniqueid() {
        let deduplicated = dedupe_by_uniqueid(vec![
            ProbedHost {
                uniqueid: "server-1".to_string(),
                endpoint: HostEndpoint::new("192.168.0.7"),
            },
            ProbedHost {
                uniqueid: "server-1".to_string(),
                endpoint: HostEndpoint::new("192.168.0.11"),
            },
            ProbedHost {
                uniqueid: "server-2".to_string(),
                endpoint: HostEndpoint::new("192.168.0.10"),
            },
        ]);
        assert_eq!(deduplicated.len(), 2);
        assert_eq!(deduplicated["server-1"].endpoint.ip, "192.168.0.7");
    }

    // @verifies C020
    #[test]
    // [::TICKET::] PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-2 --for-spec --no-implementation-order`.
    fn c020_migration_considers_legacy_pins_from_other_addresses() -> Result<(), String> {
        let mut identity =
            ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
        identity
            .paired_server_certs
            .insert("192.168.0.14".to_string(), "cert-sh02".to_string());

        let candidates = legacy_pin_candidates(&identity, "192.168.0.7");
        assert_eq!(
            candidates,
            vec![("192.168.0.14".to_string(), "cert-sh02".to_string())],
            "a legacy pin stored at an old address must remain a migration candidate"
        );
        Ok(())
    }

    // @verifies C020
    #[test]
    // [::TICKET::] PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-2 --for-spec --no-implementation-order`.
    fn c020_migration_prefers_same_address_but_keeps_the_rest() -> Result<(), String> {
        let mut identity =
            ClientIdentity::generate_ephemeral().map_err(|error| error.to_string())?;
        identity
            .paired_server_certs
            .insert("192.168.0.14".to_string(), "cert-sh02".to_string());
        identity
            .paired_server_certs
            .insert("192.168.0.7".to_string(), "cert-old-sh03".to_string());

        let candidates = legacy_pin_candidates(&identity, "192.168.0.7");
        assert_eq!(
            candidates,
            vec![
                ("192.168.0.7".to_string(), "cert-old-sh03".to_string()),
                ("192.168.0.14".to_string(), "cert-sh02".to_string()),
            ],
            "the current address should be tried first, then every other legacy pin"
        );
        Ok(())
    }
}
