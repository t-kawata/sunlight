use std::path::{Path, PathBuf};
use std::process::Command;

use clap::{ArgAction, Parser};

use crate::discovery::DiscoveredHost;

#[derive(Debug, Parser, Clone)]
#[command(
    name = "sunlight",
    version = env!("SUNLIGHT_VERSION"),
    disable_version_flag = true,
    about = "Zero-dongle multi-Space Moonlight client for headless Mac Studio fleets"
)]
pub struct Cli {
    /// Optional JSON file containing explicit hosts: [{"ip":"...","name":"..."}]
    #[arg(long)]
    pub hosts: Option<PathBuf>,

    /// mDNS discovery scan duration in milliseconds
    #[arg(long, default_value_t = 1800)]
    pub scan_ms: u64,

    /// Stream frame rate in frames per second (10-120)
    #[arg(short = 'f', long = "fps", default_value_t = 30, value_parser = clap::value_parser!(u32).range(10..=120))]
    pub fps: u32,

    /// Stream bitrate in megabits per second (1-50)
    #[arg(short = 'b', long = "bitrate", default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..=50))]
    pub bitrate_mbps: u32,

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

    /// Print the Sunlight version and exit
    #[arg(short = 'v', long = "version", action = ArgAction::Version, help = "Print version")]
    pub version_flag: Option<bool>,
}

pub fn worker_arguments(host: &DiscoveredHost, fps: u32, bitrate_mbps: u32) -> Vec<String> {
    vec![
        "--window-worker".to_string(),
        "--ip".to_string(),
        host.ip.clone(),
        "--name".to_string(),
        host.label.clone(),
        "--fps".to_string(),
        fps.to_string(),
        "--bitrate".to_string(),
        bitrate_mbps.to_string(),
    ]
}

pub fn build_worker_command(
    executable: &Path,
    host: &DiscoveredHost,
    config_dir: Option<&Path>,
    fps: u32,
    bitrate_mbps: u32,
) -> Command {
    let mut command = Command::new(executable);
    command.args(worker_arguments(host, fps, bitrate_mbps));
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
        let command = build_worker_command(Path::new("/tmp/sunlight"), &host, None, 30, 5);
        let arguments: Vec<String> = command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            arguments,
            vec![
                "--window-worker",
                "--ip",
                "10.0.0.2",
                "--name",
                "studio",
                "--fps",
                "30",
                "--bitrate",
                "5"
            ]
        );
    }

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c009_cli_parses_worker_and_launch_flags() {
        let cli = Cli::parse_from(["sunlight", "--hosts", "hosts.json", "--scan-ms", "500"]);
        assert_eq!(cli.hosts, Some(PathBuf::from("hosts.json")));
        assert_eq!(cli.scan_ms, 500);
        assert_eq!(cli.fps, 30);
        assert_eq!(cli.bitrate_mbps, 5);
        assert!(!cli.window_worker);

        let worker = Cli::parse_from([
            "sunlight",
            "--window-worker",
            "--ip",
            "10.0.0.2",
            "--name",
            "studio",
            "-f",
            "24",
            "-b",
            "3",
        ]);
        assert!(worker.window_worker);
        assert_eq!(worker.ip.as_deref(), Some("10.0.0.2"));
        assert_eq!(worker.fps, 24);
        assert_eq!(worker.bitrate_mbps, 3);
    }

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c009_short_and_long_version_flags_print_the_version() {
        for flag in ["-v", "--version"] {
            let result = Cli::try_parse_from(["sunlight", flag]);
            let error = result.expect_err("the version flag must stop parsing");
            assert_eq!(error.kind(), clap::error::ErrorKind::DisplayVersion);
            assert!(error.to_string().contains("sunlight "));
        }
    }

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c009_cli_rejects_out_of_range_stream_settings() {
        assert!(Cli::try_parse_from(["sunlight", "-f", "9"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "-f", "121"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "-b", "0"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "-b", "51"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "-f", "10", "-b", "1"]).is_ok());
        assert!(Cli::try_parse_from(["sunlight", "-f", "120", "-b", "50"]).is_ok());
    }
}
