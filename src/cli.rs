use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Parser;

use crate::discovery::DiscoveredHost;

#[derive(Debug, Parser, Clone)]
#[command(
    name = "sunlight-client",
    version,
    about = "Zero-dongle multi-Space Moonlight client for headless Mac Studio fleets"
)]
pub struct Cli {
    /// Optional JSON file containing explicit hosts: [{"ip":"...","name":"..."}]
    #[arg(long)]
    pub hosts: Option<PathBuf>,

    /// mDNS discovery scan duration in milliseconds
    #[arg(long, default_value_t = 1800)]
    pub scan_ms: u64,

    /// Internal mode: spawn one native fullscreen Space worker for one host
    #[arg(long, hide = true)]
    pub window_worker: bool,

    /// Target host IP (used with --window-worker)
    #[arg(long, hide = true)]
    pub ip: Option<String>,

    /// Target display label (used with --window-worker)
    #[arg(long, hide = true)]
    pub name: Option<String>,

    /// Override identity store directory
    #[arg(long)]
    pub config_dir: Option<PathBuf>,

    /// Run automated single-machine E2E verification against a target IP
    #[arg(long)]
    pub e2e_verify: Option<String>,

    /// Sunshine Web UI admin username for headless E2E pairing
    #[arg(long, default_value = "testuser")]
    pub e2e_admin_user: String,

    /// Sunshine Web UI admin password for headless E2E pairing
    #[arg(long, default_value = "testpass")]
    pub e2e_admin_pass: String,

    /// Path to the e2e_target event log
    #[arg(long)]
    pub e2e_events_log: Option<PathBuf>,

    /// Command that restarts Sunshine while the E2E controller keeps running
    #[arg(long)]
    pub e2e_restart_cmd: Option<String>,
}

pub fn worker_arguments(host: &DiscoveredHost) -> Vec<String> {
    vec![
        "--window-worker".to_string(),
        "--ip".to_string(),
        host.ip.clone(),
        "--name".to_string(),
        host.label.clone(),
    ]
}

pub fn build_worker_command(
    executable: &Path,
    host: &DiscoveredHost,
    config_dir: Option<&Path>,
) -> Command {
    let mut command = Command::new(executable);
    command.args(worker_arguments(host));
    if let Some(config_dir) = config_dir {
        command.arg("--config-dir").arg(config_dir);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c009_worker_command_is_exactly_one_per_selection() {
        let host = DiscoveredHost {
            ip: "10.0.0.2".to_string(),
            label: "studio".to_string(),
            server_hostname: "studio".to_string(),
            paired: true,
        };
        let command = build_worker_command(Path::new("/tmp/sunlight-client"), &host, None);
        let arguments: Vec<String> = command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            arguments,
            vec!["--window-worker", "--ip", "10.0.0.2", "--name", "studio"]
        );
    }

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c009_cli_parses_worker_and_launch_flags() {
        let cli = Cli::parse_from([
            "sunlight-client",
            "--hosts",
            "hosts.json",
            "--scan-ms",
            "500",
        ]);
        assert_eq!(cli.hosts, Some(PathBuf::from("hosts.json")));
        assert_eq!(cli.scan_ms, 500);
        assert!(!cli.window_worker);

        let worker = Cli::parse_from([
            "sunlight-client",
            "--window-worker",
            "--ip",
            "10.0.0.2",
            "--name",
            "studio",
        ]);
        assert!(worker.window_worker);
        assert_eq!(worker.ip.as_deref(), Some("10.0.0.2"));
    }
}
