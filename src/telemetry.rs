use std::sync::atomic::{AtomicU64, Ordering};
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.

use log::LevelFilter;

pub static RX_BYTES: AtomicU64 = AtomicU64::new(0);
pub static RX_UNITS: AtomicU64 = AtomicU64::new(0);
pub static DECODED_FRAMES: AtomicU64 = AtomicU64::new(0);
pub static RECONNECT_ATTEMPTS: AtomicU64 = AtomicU64::new(0);
pub static ACTIVE_WORKERS: AtomicU64 = AtomicU64::new(0);

/// Initializes the process logger once. A second call is a no-op.
pub fn init() {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .filter_level(LevelFilter::Info)
        .try_init();
}

/// Emits a periodic snapshot without exposing credentials or certificate material.
pub fn log_snapshot(state: &str) {
    log::info!(
        "state={state} rx_bytes={} rx_units={} decoded_frames={} reconnect_attempts={} active_workers={}",
        RX_BYTES.load(Ordering::Relaxed),
        RX_UNITS.load(Ordering::Relaxed),
        DECODED_FRAMES.load(Ordering::Relaxed),
        RECONNECT_ATTEMPTS.load(Ordering::Relaxed),
        ACTIVE_WORKERS.load(Ordering::Relaxed),
    );
}

/// Returns the current transport byte counter.
pub fn rx_bytes() -> u64 {
    RX_BYTES.load(Ordering::Relaxed)
}

/// Adds received bytes and returns the total.
pub fn add_rx_bytes(bytes: u64) -> u64 {
    RX_BYTES.fetch_add(bytes, Ordering::Relaxed) + bytes
}
