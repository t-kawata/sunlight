pub mod app;
// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
pub mod cli;
pub mod discovery;
pub mod e2e;
pub mod identity;
pub mod input;
pub mod installer_contract;
pub mod limelight_ffi;
pub mod macos_window;
pub mod pairing;
pub mod render;
pub mod sunshine_api;
pub mod telemetry;
pub mod transport;
