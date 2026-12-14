use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use inquire::MultiSelect;
use sunlight_client::cli::{Cli, WorkerSettings, build_worker_command};
use sunlight_client::discovery::{DiscoveredHost, discover_online_hosts, migrate_legacy_pins};
use sunlight_client::e2e::run_e2e_verify;
use sunlight_client::identity::ClientIdentity;
use sunlight_client::pairing::{HttpPairingApi, PinApprovalMode, generate_pin, pair_with_host};
use sunlight_client::sunshine_api::{HostEndpoint, TlsTrust};
use sunlight_client::{app, telemetry};

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn main() {
    telemetry::init();
    if let Err(error) = run() {
        eprintln!("sunlight: {error}");
        std::process::exit(1);
    }
}

// [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let config_dir = cli
        .config_dir
        .clone()
        .unwrap_or_else(ClientIdentity::default_config_dir);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("failed to create Tokio runtime: {error}"))?;

    if let Some(ip) = cli.e2e_verify.as_deref() {
        let events_log = cli
            .e2e_events_log
            .as_deref()
            .ok_or_else(|| "--e2e-events-log is required with --e2e-verify".to_string())?;
        return runtime.block_on(run_e2e_verify(sunlight_client::e2e::E2eConfig {
            ip,
            admin_user: &cli.e2e_admin_user,
            admin_pass: &cli.e2e_admin_pass,
            events_log_path: events_log,
            config_dir: &config_dir,
            restart_cmd: cli.e2e_restart_cmd.as_deref(),
        }));
    }

    let mut identity = ClientIdentity::load_or_create(&config_dir)
        .map_err(|error| format!("failed to load client identity: {error}"))?;

    if cli.window_worker {
        let server = cli
            .server
            .ok_or_else(|| "--server is required with --window-worker".to_string())?;
        let label = cli.name.unwrap_or_else(|| server.clone());
        let stream_settings =
            app::StreamSettings::new(cli.fps, cli.bitrate_mbps, cli.idr_refresh_ms);
        return app::run_window_worker(
            runtime.handle().clone(),
            identity,
            app::WorkerLaunch {
                server_uniqueid: server,
                label,
                address_hint: cli.ip,
                settings: stream_settings,
                verbose: cli.verbose,
            },
        );
    }

    println!("Scanning LAN and probing configured hosts...");
    let hosts = runtime
        .block_on(discover_online_hosts(
            cli.hosts.as_deref(),
            Duration::from_millis(cli.scan_ms),
            &identity,
            &TlsTrust::Bootstrap,
        ))
        .map_err(|error| format!("discovery failed: {error}"))?;
    if hosts.is_empty() {
        return Err("no online Sunshine servers found".to_string());
    }

    let migration = runtime.block_on(migrate_legacy_pins(
        &mut identity,
        &hosts,
        Duration::from_millis(800),
    ));
    if migration.migrated_any {
        identity
            .save(&config_dir)
            .map_err(|error| format!("failed to save migrated identity: {error}"))?;
    }

    let selected = MultiSelect::new("Select Mac Studio servers:", hosts)
        .prompt()
        .map_err(|error| format!("prompt cancelled: {error}"))?;
    if selected.is_empty() {
        println!("No servers selected.");
        return Ok(());
    }

    pair_selected_hosts(&runtime, &mut identity, &config_dir, &selected)?;
    spawn_workers(
        &selected,
        cli.config_dir.as_deref(),
        WorkerSettings {
            fps: cli.fps,
            bitrate_mbps: cli.bitrate_mbps,
            idr_refresh_ms: cli.idr_refresh_ms,
            verbose: cli.verbose,
        },
    )?;
    Ok(())
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn pair_selected_hosts(
    runtime: &tokio::runtime::Runtime,
    identity: &mut ClientIdentity,
    config_dir: &Path,
    hosts: &[DiscoveredHost],
) -> Result<(), String> {
    for host in hosts.iter().filter(|host| !host.paired) {
        println!("Pairing with {} ({})...", host.label, host.ip);
        let api = Arc::new(
            HttpPairingApi::from_identity(identity, None)
                .map_err(|error| format!("pairing client failed: {error}"))?,
        );
        let pin = generate_pin();
        runtime
            .block_on(pair_with_host(
                api,
                &HostEndpoint::new(host.ip.clone()),
                identity,
                &pin,
                PinApprovalMode::Interactive,
            ))
            .map_err(|error| format!("pairing failed for {}: {error}", host.ip))?;
        identity
            .save(config_dir)
            .map_err(|error| format!("failed to save identity: {error}"))?;
    }
    Ok(())
}

// [::TICKET::] PX-1, PX-2 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-1|PX-2)' --for-spec --no-implementation-order`.
fn spawn_workers(
    hosts: &[DiscoveredHost],
    config_dir: Option<&std::path::Path>,
    settings: WorkerSettings,
) -> Result<(), String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("failed to locate executable: {error}"))?;
    let link_dir = if let Some(config_dir) = config_dir {
        config_dir.join("workers")
    } else {
        ClientIdentity::default_config_dir().join("workers")
    };
    let link_paths = sunlight_client::cli::ensure_worker_links(&executable, &link_dir, hosts)?;
    for (host, link_path) in hosts.iter().zip(link_paths.iter()) {
        println!("Launching worker for {} ({})...", host.label, host.ip);
        let mut command = build_worker_command(link_path, host, config_dir, settings);
        command
            .spawn()
            .map_err(|error| format!("failed to spawn worker for {}: {error}", host.ip))?;
        std::thread::sleep(Duration::from_millis(700));
    }
    Ok(())
}
