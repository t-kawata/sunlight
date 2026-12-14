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

    /// Periodic keyframe (IDR) refresh interval in milliseconds (100-60000)
    #[arg(short = 'i', long = "idr-refresh-ms", default_value_t = 500, value_parser = clap::value_parser!(u64).range(100..=60000))]
    pub idr_refresh_ms: u64,

    /// Show per-event debug logs (keyboard events, decoder callbacks)
    #[arg(long, default_value_t = false, action = ArgAction::SetTrue)]
    pub verbose: bool,

    /// Internal mode: spawn one window worker for one host
    #[arg(long, hide = true)]
    pub window_worker: bool,

    /// Stable Sunshine uniqueid (used with --window-worker)
    #[arg(long, hide = true)]
    pub server: Option<String>,

    /// Address hint (used with --window-worker)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerSettings {
    pub fps: u32,
    pub bitrate_mbps: u32,
    pub idr_refresh_ms: u64,
    pub verbose: bool,
}

pub fn worker_arguments(host: &DiscoveredHost, settings: WorkerSettings) -> Vec<String> {
    let mut arguments = vec![
        "--window-worker".to_string(),
        "--server".to_string(),
        host.uniqueid.clone(),
        "--name".to_string(),
        host.label.clone(),
        "--ip".to_string(),
        host.ip.clone(),
        "--fps".to_string(),
        settings.fps.to_string(),
        "--bitrate".to_string(),
        settings.bitrate_mbps.to_string(),
        "--idr-refresh-ms".to_string(),
        settings.idr_refresh_ms.to_string(),
    ];
    if settings.verbose {
        arguments.push("--verbose".to_string());
    }
    arguments
}

/// Path of the per-host executable link used to launch a worker.
///
/// macOS derives the process name shown in Mission Control from the invoked
/// executable name, not from the window title. Launching every worker through
/// a link named after its host label therefore makes each worker show that
/// label (for example `sh02`) instead of the shared binary name.
pub fn worker_link_path(link_dir: &Path, host: &DiscoveredHost) -> PathBuf {
    link_dir.join(&host.label)
}

/// Creates the per-host worker links, replacing any stale link or file.
///
/// Returns the link paths in selection order. A failed link creation aborts
/// the launch rather than silently falling back to the shared binary name,
/// which would show the wrong worker name.
pub fn ensure_worker_links(
    executable: &Path,
    link_dir: &Path,
    hosts: &[DiscoveredHost],
) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(link_dir)
        .map_err(|error| format!("failed to create worker link directory: {error}"))?;
    let mut link_paths = Vec::with_capacity(hosts.len());
    for host in hosts {
        let link_path = worker_link_path(link_dir, host);
        if link_path.symlink_metadata().is_ok() {
            std::fs::remove_file(&link_path).map_err(|error| {
                format!(
                    "failed to replace stale worker link {}: {error}",
                    link_path.display()
                )
            })?;
        }
        std::os::unix::fs::symlink(executable, &link_path).map_err(|error| {
            format!(
                "failed to create worker link {}: {error}",
                link_path.display()
            )
        })?;
        link_paths.push(link_path);
    }
    Ok(link_paths)
}

pub fn build_worker_command(
    executable: &Path,
    host: &DiscoveredHost,
    config_dir: Option<&Path>,
    settings: WorkerSettings,
) -> Command {
    let mut command = Command::new(executable);
    command.args(worker_arguments(host, settings));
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
    // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
    fn c009_worker_command_is_exactly_one_per_selection() {
        let host = DiscoveredHost {
            ip: "10.0.0.2".to_string(),
            label: "studio".to_string(),
            server_hostname: "studio".to_string(),
            uniqueid: "studio-uniqueid".to_string(),
            paired: true,
        };
        let command = build_worker_command(
            Path::new("/tmp/sunlight"),
            &host,
            None,
            WorkerSettings {
                fps: 30,
                bitrate_mbps: 5,
                idr_refresh_ms: 2500,
                verbose: false,
            },
        );
        let arguments: Vec<String> = command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            arguments,
            vec![
                "--window-worker",
                "--server",
                "studio-uniqueid",
                "--name",
                "studio",
                "--ip",
                "10.0.0.2",
                "--fps",
                "30",
                "--bitrate",
                "5",
                "--idr-refresh-ms",
                "2500"
            ]
        );

        let verbose_command = build_worker_command(
            Path::new("/tmp/sunlight"),
            &host,
            None,
            WorkerSettings {
                fps: 30,
                bitrate_mbps: 5,
                idr_refresh_ms: 2500,
                verbose: true,
            },
        );
        let verbose_arguments: Vec<String> = verbose_command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        assert!(
            verbose_arguments
                .iter()
                .any(|argument| argument == "--verbose"),
            "a verbose launcher must forward --verbose to its workers"
        );
    }

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
    fn c009_cli_parses_worker_and_launch_flags() {
        let cli = Cli::parse_from(["sunlight", "--hosts", "hosts.json", "--scan-ms", "500"]);
        assert_eq!(cli.hosts, Some(PathBuf::from("hosts.json")));
        assert_eq!(cli.scan_ms, 500);
        assert_eq!(cli.fps, 30);
        assert_eq!(cli.bitrate_mbps, 5);
        assert_eq!(cli.idr_refresh_ms, 500);
        assert!(!cli.verbose);
        assert!(!cli.window_worker);

        let worker = Cli::parse_from([
            "sunlight",
            "--window-worker",
            "--server",
            "studio-uniqueid",
            "--ip",
            "10.0.0.2",
            "--name",
            "studio",
            "-f",
            "24",
            "-b",
            "3",
            "--idr-refresh-ms",
            "1500",
        ]);
        assert!(worker.window_worker);
        assert_eq!(worker.server.as_deref(), Some("studio-uniqueid"));
        assert_eq!(worker.ip.as_deref(), Some("10.0.0.2"));
        assert_eq!(worker.fps, 24);
        assert_eq!(worker.bitrate_mbps, 3);
        assert_eq!(worker.idr_refresh_ms, 1500);

        let short_idr = Cli::parse_from(["sunlight", "-i", "1500"]);
        assert_eq!(short_idr.idr_refresh_ms, 1500);

        let verbose = Cli::parse_from(["sunlight", "--verbose"]);
        assert!(verbose.verbose);
    }

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
    fn c009_worker_link_names_the_process_after_the_host_label() {
        let link_dir = Path::new("/tmp/sunlight-workers");
        let host = DiscoveredHost {
            ip: "10.0.0.2".to_string(),
            label: "sh02".to_string(),
            server_hostname: "sh02".to_string(),
            uniqueid: "sh02-uniqueid".to_string(),
            paired: true,
        };
        let link_path = worker_link_path(link_dir, &host);
        assert_eq!(
            link_path.file_name().and_then(|name| name.to_str()),
            Some("sh02"),
            "macOS derives the worker name from the invoked executable \
             name, so the worker must be launched through a link named \
             after the host label"
        );
        assert!(
            link_path.parent() == Some(link_dir),
            "the worker link must live directly inside the workers directory"
        );
    }

    // @verifies C009
    #[test]
    // [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
    fn c009_worker_links_replace_stale_entries() -> Result<(), String> {
        let unique = format!(
            "sunlight-worker-link-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|error| error.to_string())?
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        let link_dir = root.join("workers");
        let executable = root.join("sunlight");
        let host = DiscoveredHost {
            ip: "10.0.0.2".to_string(),
            label: "sh02".to_string(),
            server_hostname: "sh02".to_string(),
            uniqueid: "sh02-uniqueid".to_string(),
            paired: true,
        };

        let first = ensure_worker_links(&executable, &link_dir, std::slice::from_ref(&host))?;
        assert_eq!(first.len(), 1);
        let link_path = first.into_iter().next().ok_or("one link expected")?;
        assert_eq!(
            std::fs::read_link(&link_path).map_err(|error| error.to_string())?,
            executable
        );

        let second = ensure_worker_links(&executable, &link_dir, std::slice::from_ref(&host))?;
        assert_eq!(second.len(), 1);
        assert_eq!(
            std::fs::read_link(&link_path).map_err(|error| error.to_string())?,
            executable,
            "a second launch must replace the stale link instead of failing"
        );

        std::fs::remove_dir_all(&root).map_err(|error| error.to_string())?;
        Ok(())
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
        assert!(Cli::try_parse_from(["sunlight", "--idr-refresh-ms", "0"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "--idr-refresh-ms", "99"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "--idr-refresh-ms", "60001"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "--idr-refresh-ms", "100"]).is_ok());
        assert!(Cli::try_parse_from(["sunlight", "--idr-refresh-ms", "60000"]).is_ok());
        assert!(Cli::try_parse_from(["sunlight", "-i", "99"]).is_err());
        assert!(Cli::try_parse_from(["sunlight", "-i", "100"]).is_ok());
    }
}
