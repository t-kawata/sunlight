use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{ModifiersState, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::identity::ClientIdentity;
use crate::input::{
    GestureOutput, KEY_PRESS_ACTION, KEY_RELEASE_ACTION, MODIFIER_EXTENDED, TrackpadGestureRouter,
    browser_navigation_key_events, is_extended_key, modifiers_to_limelight,
    mouse_button_to_limelight, normalize_cursor_position, resolve_key_to_win32_vk,
};
use crate::macos_window::enter_native_macos_fullscreen;
use crate::render::{DecodeOutcome, VideoRenderer};
use crate::sunshine_api::{HostEndpoint, TlsTrust, fetch_server_info, launch_or_resume_desktop};
use crate::transport::{LimelightTransport, StreamParams, StreamTransport};

pub const RECONNECT_BACKOFF: Duration = Duration::from_millis(500);
pub const OSD_DURATION: Duration = Duration::from_millis(1500);
pub const FRAME_TICK: Duration = Duration::from_millis(16);
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(2);
pub const STREAM_WIDTH: u32 = 1920;
pub const STREAM_HEIGHT: u32 = 1080;
pub const STREAM_FPS: u32 = 30;
pub const STREAM_BITRATE_KBPS: i32 = 5_000;

/// Upper bound on decode units drained per redraw. Preserving decode order
/// is mandatory for H.264 reference frames; the bound only stops one slow
/// frame from freezing input handling for too long.
pub const MAX_DECODE_UNITS_PER_REDRAW: usize = 8;

/// Minimum gap between IDR recovery requests, so a broken stream cannot flood
/// the host with keyframe requests.
pub const IDR_REQUEST_MIN_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamSettings {
    pub fps: u32,
    pub bitrate_kbps: i32,
}

impl StreamSettings {
    pub fn new(fps: u32, bitrate_mbps: u32) -> Self {
        Self {
            fps,
            bitrate_kbps: (bitrate_mbps * 1_000) as i32,
        }
    }
}

impl Default for StreamSettings {
    fn default() -> Self {
        Self {
            fps: STREAM_FPS,
            bitrate_kbps: STREAM_BITRATE_KBPS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    IdleOccluded,
    Connecting,
    ReconnectBackoff { next_attempt: Instant },
    Streaming,
}

pub trait Clock {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn now(&self) -> Instant;
}

#[derive(Debug, Default)]
pub struct SystemClock;

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl Clock for SystemClock {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn now(&self) -> Instant {
        Instant::now()
    }
}

pub struct ConnectionController<T: StreamTransport, C: Clock> {
    pub state: ConnectionState,
    pub transport: T,
    pub osd_until: Option<Instant>,
    pub attempts: u32,
    clock: C,
}

impl<T: StreamTransport, C: Clock> ConnectionController<T, C> {
    pub fn new(transport: T, clock: C) -> Self {
        Self {
            state: ConnectionState::IdleOccluded,
            transport,
            osd_until: None,
            attempts: 0,
            clock,
        }
    }

    pub fn on_occluded(&mut self, occluded: bool) {
        let now = self.clock.now();
        if occluded {
            self.transport.stop();
            self.state = ConnectionState::IdleOccluded;
            self.osd_until = None;
        } else {
            self.osd_until = Some(now + OSD_DURATION);
            if self.state == ConnectionState::IdleOccluded {
                self.state = ConnectionState::ReconnectBackoff {
                    next_attempt: now + RECONNECT_BACKOFF,
                };
            }
        }
    }

    pub fn tick(&mut self, now: Instant, params: Option<&StreamParams>) {
        match self.state {
            ConnectionState::IdleOccluded => {}
            ConnectionState::Connecting => {}
            ConnectionState::Streaming => {
                if !self.transport.is_connected() {
                    self.transport.stop();
                    self.state = ConnectionState::ReconnectBackoff {
                        next_attempt: now + RECONNECT_BACKOFF,
                    };
                }
            }
            ConnectionState::ReconnectBackoff { next_attempt } => {
                if now < next_attempt {
                    return;
                }
                let Some(params) = params else {
                    self.state = ConnectionState::ReconnectBackoff {
                        next_attempt: now + RECONNECT_BACKOFF,
                    };
                    return;
                };
                self.attempts += 1;
                match self.transport.start(params) {
                    Ok(()) => self.state = ConnectionState::Streaming,
                    Err(error) => {
                        log::warn!("stream start failed: {error}");
                        self.state = ConnectionState::ReconnectBackoff {
                            next_attempt: now + RECONNECT_BACKOFF,
                        };
                    }
                }
            }
        }
    }

    pub fn next_wake_deadline(&self) -> Option<Instant> {
        match self.state {
            ConnectionState::ReconnectBackoff { next_attempt } => Some(next_attempt),
            ConnectionState::Streaming => Some(self.clock.now() + FRAME_TICK),
            ConnectionState::IdleOccluded | ConnectionState::Connecting => None,
        }
    }
}

async fn build_stream_params(
    host: String,
    identity: ClientIdentity,
    width: u32,
    height: u32,
    settings: StreamSettings,
) -> Result<StreamParams, String> {
    let endpoint = HostEndpoint::new(host.clone());
    let trust = match identity.pinned_server_certificate(&host) {
        Ok(certificate) => TlsTrust::Pinned(certificate.to_string()),
        Err(_) => TlsTrust::Bootstrap,
    };
    let info = fetch_server_info(&endpoint, &identity, &trust, HTTP_TIMEOUT)
        .await
        .map_err(|error| error.to_string())?;
    if !info.paired {
        return Err("host reports PairStatus=0".to_string());
    }
    let launch = launch_or_resume_desktop(
        &endpoint,
        &identity,
        &trust,
        width,
        height,
        settings.fps,
        info.current_game,
    )
    .await
    .map_err(|error| error.to_string())?;
    Ok(StreamParams {
        host_ip: host,
        app_version: info.app_version,
        gfe_version: info.gfe_version,
        rtsp_session_url: launch.rtsp_session_url,
        server_codec_mode_support: info.server_codec_mode_support as i32,
        width: width as i32,
        height: height as i32,
        fps: settings.fps as i32,
        bitrate_kbps: settings.bitrate_kbps,
        rikey: launch.rikey,
        rikey_id: launch.rikey_id as i32,
    })
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
struct WorkerApp {
    runtime: Handle,
    host_ip: String,
    label: String,
    identity: ClientIdentity,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    renderer: VideoRenderer,
    controller: ConnectionController<LimelightTransport, SystemClock>,
    modifiers: ModifiersState,
    gestures: TrackpadGestureRouter,
    stream_width: u32,
    stream_height: u32,
    stream_settings: StreamSettings,
    params_tx: UnboundedSender<Result<StreamParams, String>>,
    params_rx: UnboundedReceiver<Result<StreamParams, String>>,
    fetch_pending: bool,
    idr_recovery: IdrRecovery,
}

/// Asks the host for a fresh IDR when the decoder reports a real failure.
#[derive(Debug)]
pub struct IdrRecovery {
    last_request: Option<Instant>,
    interval: Duration,
}

impl IdrRecovery {
    pub fn new(interval: Duration) -> Self {
        Self {
            last_request: None,
            interval,
        }
    }

    pub fn on_batch(&mut self, batch: &DecodeBatch, now: Instant) -> bool {
        if batch.outcome != DecodeOutcome::Failed {
            return false;
        }
        if let Some(last) = self.last_request
            && now.duration_since(last) < self.interval
        {
            return false;
        }
        self.last_request = Some(now);
        true
    }
}

impl Default for IdrRecovery {
    fn default() -> Self {
        Self::new(IDR_REQUEST_MIN_INTERVAL)
    }
}

/// How many units were decoded and how the last one ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeBatch {
    pub decoded: usize,
    pub outcome: DecodeOutcome,
}

/// Decodes queued access units strictly in order.
///
/// Dropping a P-frame breaks the reference chain, and Sunshine sends a new
/// IDR only when asked, so a single skipped frame would corrupt the picture
/// until reconnection. This drains in order and reports the last outcome.
pub fn decode_available_frames<T: StreamTransport>(
    transport: &T,
    renderer: &mut VideoRenderer,
) -> DecodeBatch {
    let mut decoded = 0;
    let mut outcome = DecodeOutcome::AwaitingMoreData;
    for _ in 0..MAX_DECODE_UNITS_PER_REDRAW {
        let Some(frame) = transport.take_frame() else {
            break;
        };
        outcome = renderer.decode_annex_b_as(&frame.data, frame.color_space);
        if outcome == DecodeOutcome::Decoded {
            decoded += 1;
        }
        if outcome == DecodeOutcome::Failed {
            break;
        }
    }
    DecodeBatch { decoded, outcome }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl WorkerApp {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn new(
        runtime: Handle,
        host_ip: String,
        label: String,
        identity: ClientIdentity,
        stream_settings: StreamSettings,
    ) -> Result<Self, String> {
        let (params_tx, params_rx) = unbounded_channel();
        Ok(Self {
            runtime,
            host_ip,
            label,
            identity,
            window: None,
            surface: None,
            renderer: VideoRenderer::new()?,
            controller: ConnectionController::new(LimelightTransport::new(), SystemClock),
            modifiers: ModifiersState::empty(),
            gestures: TrackpadGestureRouter::new(),
            stream_width: STREAM_WIDTH,
            stream_height: STREAM_HEIGHT,
            stream_settings,
            params_tx,
            params_rx,
            fetch_pending: false,
            idr_recovery: IdrRecovery::default(),
        })
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn request_params(&mut self, now: Instant) {
        if self.fetch_pending {
            return;
        }
        let ConnectionState::ReconnectBackoff { next_attempt } = self.controller.state else {
            return;
        };
        if now < next_attempt {
            return;
        }
        self.fetch_pending = true;
        let runtime = self.runtime.clone();
        let host = self.host_ip.clone();
        let identity = self.identity.clone();
        let sender = self.params_tx.clone();
        let width = self.stream_width;
        let height = self.stream_height;
        let settings = self.stream_settings;
        runtime.spawn(async move {
            let result = build_stream_params(host, identity, width, height, settings).await;
            let _ = sender.send(result);
        });
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn drain_params(&mut self, now: Instant) {
        while let Ok(result) = self.params_rx.try_recv() {
            self.fetch_pending = false;
            match result {
                Ok(params) => self.controller.tick(now, Some(&params)),
                Err(error) => {
                    log::warn!("reconnect preparation failed: {error}");
                    self.controller.tick(now, None);
                }
            }
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn handle_redraw(&mut self, now: Instant) {
        let batch = decode_available_frames(&self.controller.transport, &mut self.renderer);
        if batch.decoded > 0 {
            crate::telemetry::DECODED_FRAMES.store(
                self.renderer.decoded_frames,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        if self.idr_recovery.on_batch(&batch, now) {
            log::warn!("decoder reported a failed picture; requesting a fresh IDR");
            self.controller.transport.request_idr();
            self.controller.transport.discard_until_idr();
        }
        let osd_label = self
            .controller
            .osd_until
            .filter(|until| now < *until)
            .map(|_| format!("{} | {}", self.label, self.host_ip));

        if let (Some(window), Some(surface)) = (&self.window, &mut self.surface) {
            let size = window.inner_size();
            let (Some(width), Some(height)) =
                (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
            else {
                return;
            };
            if surface.resize(width, height).is_err() {
                return;
            }
            let Ok(mut buffer) = surface.buffer_mut() else {
                return;
            };
            self.renderer.composite_to_surface(
                &mut buffer,
                width.get() as usize,
                height.get() as usize,
                osd_label.as_deref(),
            );
            let _ = buffer.present();
        }
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl ApplicationHandler for WorkerApp {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes =
            Window::default_attributes().with_title(format!("{} ({})", self.label, self.host_ip));
        let Ok(window) = event_loop.create_window(attributes) else {
            event_loop.exit();
            return;
        };
        let window = Rc::new(window);
        if !enter_native_macos_fullscreen(&window) {
            log::warn!("native fullscreen request failed");
        }
        let Ok(context) = softbuffer::Context::new(window.clone()) else {
            event_loop.exit();
            return;
        };
        let Ok(surface) = softbuffer::Surface::new(&context, window.clone()) else {
            event_loop.exit();
            return;
        };
        self.surface = Some(surface);
        self.window = Some(window);
        self.controller.on_occluded(false);
        self.request_params(Instant::now());
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let now = Instant::now();
        match event {
            WindowEvent::CloseRequested => {
                self.controller.transport.stop();
                event_loop.exit();
            }
            WindowEvent::Occluded(occluded) => {
                self.controller.on_occluded(occluded);
                if !occluded {
                    self.request_params(now);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(window) = &self.window {
                    let size = window.inner_size();
                    let (x, y) = normalize_cursor_position(
                        position.x,
                        position.y,
                        size.width,
                        size.height,
                        self.stream_width,
                        self.stream_height,
                    );
                    self.controller.transport.send_mouse_position(
                        x,
                        y,
                        self.stream_width as i16,
                        self.stream_height as i16,
                    );
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(button) = mouse_button_to_limelight(button) {
                    let action = match state {
                        ElementState::Pressed => 0x07,
                        ElementState::Released => 0x08,
                    };
                    self.controller.transport.send_mouse_button(action, button);
                }
            }
            WindowEvent::MouseWheel { delta, phase, .. } => {
                match self.gestures.push(delta, phase, now) {
                    Some(GestureOutput::Scroll(x, y)) => {
                        self.controller.transport.send_scroll(x, y);
                    }
                    Some(GestureOutput::Navigate(direction)) => {
                        for key_event in browser_navigation_key_events(direction) {
                            self.controller.transport.send_key(
                                key_event.vk,
                                key_event.action,
                                key_event.modifiers,
                            );
                        }
                    }
                    None => {}
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(virtual_key) =
                    resolve_key_to_win32_vk(event.physical_key, &event.logical_key)
                {
                    let action = match event.state {
                        ElementState::Pressed => KEY_PRESS_ACTION,
                        ElementState::Released => KEY_RELEASE_ACTION,
                    };
                    let mut modifiers = modifiers_to_limelight(self.modifiers);
                    if let PhysicalKey::Code(code) = event.physical_key
                        && is_extended_key(code)
                    {
                        modifiers |= MODIFIER_EXTENDED;
                    }
                    self.controller
                        .transport
                        .send_key(virtual_key, action, modifiers);
                }
            }
            WindowEvent::RedrawRequested => self.handle_redraw(now),
            _ => {}
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if let Some((x, y)) = self.gestures.poll_flush(now) {
            self.controller.transport.send_scroll(x, y);
        }

        self.request_params(now);
        self.drain_params(now);

        if self.controller.state != ConnectionState::IdleOccluded
            && let Some(window) = &self.window
        {
            window.request_redraw();
        }

        let wake = match (
            self.controller.next_wake_deadline(),
            self.gestures.next_deadline(),
        ) {
            (Some(first), Some(second)) => Some(first.min(second)),
            (first, second) => first.or(second),
        };
        match wake {
            Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

pub fn run_window_worker(
    runtime: Handle,
    host_ip: String,
    label: String,
    identity: ClientIdentity,
    stream_settings: StreamSettings,
) -> Result<(), String> {
    crate::telemetry::init();
    let event_loop = EventLoop::new().map_err(|error| format!("EventLoop init: {error}"))?;
    let mut app = WorkerApp::new(runtime, host_ip, label, identity, stream_settings)?;
    event_loop
        .run_app(&mut app)
        .map_err(|error| format!("EventLoop run: {error}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::transport::{TransportError, VideoFramePacket};

    #[derive(Clone)]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    struct FakeClock {
        now: Arc<std::sync::Mutex<Instant>>,
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    impl FakeClock {
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn at(now: Instant) -> Self {
            Self {
                now: Arc::new(std::sync::Mutex::new(now)),
            }
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    impl Clock for FakeClock {
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn now(&self) -> Instant {
            self.now
                .lock()
                .map(|now| *now)
                .unwrap_or_else(|_| Instant::now())
        }
    }

    #[derive(Default)]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    struct FakeTransport {
        connected: bool,
        stop_count: u32,
        start_count: u32,
        frames: std::sync::Mutex<std::collections::VecDeque<VideoFramePacket>>,
        idr_requests: std::sync::atomic::AtomicU32,
        discarded: std::sync::atomic::AtomicU32,
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    impl StreamTransport for FakeTransport {
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn start(&mut self, _params: &StreamParams) -> Result<(), TransportError> {
            self.start_count += 1;
            self.connected = true;
            Ok(())
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn stop(&mut self) {
            self.connected = false;
            self.stop_count += 1;
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn is_connected(&self) -> bool {
            self.connected
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn rx_bytes(&self) -> u64 {
            0
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn rx_units(&self) -> u64 {
            0
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn take_frame(&self) -> Option<VideoFramePacket> {
            self.frames
                .lock()
                .ok()
                .and_then(|mut frames| frames.pop_front())
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn request_idr(&self) {
            self.idr_requests
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn discard_until_idr(&self) {
            if let Ok(mut frames) = self.frames.lock() {
                frames.clear();
            }
            self.discarded
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn send_mouse_position(&self, x: i16, y: i16, width: i16, height: i16) {
            let _ = (x, y, width, height);
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn send_mouse_button(&self, action: i8, button: i32) {
            let _ = (action, button);
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn send_scroll(&self, x: i16, y: i16) {
            let _ = (x, y);
        }
        // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
        fn send_key(&self, key: i16, action: i8, modifiers: i8) {
            let _ = (key, action, modifiers);
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn params() -> StreamParams {
        StreamParams {
            host_ip: "127.0.0.1".to_string(),
            app_version: "7.1.431.-1".to_string(),
            gfe_version: "3.23.0.74".to_string(),
            rtsp_session_url: "rtsp://127.0.0.1:48010".to_string(),
            server_codec_mode_support: 0x0100,
            width: 1920,
            height: 1080,
            fps: 60,
            bitrate_kbps: 10_000,
            rikey: [0u8; 16],
            rikey_id: 1,
        }
    }

    // @verifies C014
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c014_occlusion_stops_and_retries_at_500ms() {
        let clock = FakeClock::at(Instant::now());
        let mut controller = ConnectionController::new(FakeTransport::default(), clock.clone());
        controller.on_occluded(true);
        assert_eq!(controller.state, ConnectionState::IdleOccluded);
        assert_eq!(controller.transport.stop_count, 1);

        controller.on_occluded(false);
        let start = clock.now();
        controller.tick(start + Duration::from_millis(499), None);
        assert_eq!(controller.attempts, 0);
        controller.tick(start + Duration::from_millis(500), Some(&params()));
        assert_eq!(controller.attempts, 1);
        assert_eq!(controller.state, ConnectionState::Streaming);
        assert_eq!(controller.transport.rx_bytes(), 0);
    }

    // @verifies C014
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c014_unexpected_drop_enters_backoff_and_recovers() {
        let clock = FakeClock::at(Instant::now());
        let mut controller = ConnectionController::new(FakeTransport::default(), clock.clone());
        controller.on_occluded(false);
        let start = clock.now();
        controller.tick(start + Duration::from_millis(500), Some(&params()));
        assert_eq!(controller.state, ConnectionState::Streaming);
        controller.transport.connected = false;
        let drop_time = start + Duration::from_millis(600);
        controller.tick(drop_time, None);
        assert!(matches!(
            controller.state,
            ConnectionState::ReconnectBackoff { .. }
        ));
        controller.tick(drop_time + Duration::from_millis(500), Some(&params()));
        assert_eq!(controller.state, ConnectionState::Streaming);
        assert_eq!(controller.transport.start_count, 2);
    }

    // @verifies C014
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c014_idle_occluded_has_no_wake_deadline() {
        let clock = FakeClock::at(Instant::now());
        let mut controller = ConnectionController::new(FakeTransport::default(), clock);
        controller.on_occluded(true);
        assert_eq!(controller.next_wake_deadline(), None);
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn encoded_frames(count: usize) -> Result<Vec<VideoFramePacket>, String> {
        use openh264::encoder::Encoder;
        use openh264::formats::{RgbSliceU8, YUVBuffer};

        let width = 64usize;
        let height = 64usize;
        let rgb = vec![0u8; width * height * 3];
        let source = YUVBuffer::from_rgb_source(RgbSliceU8::new(&rgb, (width, height)));
        let mut encoder = Encoder::new().map_err(|error| error.to_string())?;
        let mut frames = Vec::with_capacity(count);
        for sequence in 0..count {
            let data = encoder
                .encode(&source)
                .map_err(|error| error.to_string())?
                .to_vec();
            frames.push(VideoFramePacket {
                seq: sequence as u64,
                data,
                is_idr: sequence == 0,
                color_space: 1,
            });
        }
        Ok(frames)
    }

    // @verifies C014
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c014_decode_drains_every_queued_frame_in_order() -> Result<(), String> {
        let transport = FakeTransport::default();
        {
            let mut queue = transport
                .frames
                .lock()
                .map_err(|_| "frame queue poisoned".to_string())?;
            for packet in encoded_frames(3)? {
                queue.push_back(packet);
            }
        }
        let mut renderer = VideoRenderer::new()?;
        let batch = decode_available_frames(&transport, &mut renderer);
        assert_eq!(batch.decoded, 3);
        assert_eq!(batch.outcome, DecodeOutcome::Decoded);
        let queue = transport
            .frames
            .lock()
            .map_err(|_| "frame queue poisoned".to_string())?;
        assert!(queue.is_empty());
        Ok(())
    }

    // @verifies C014
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c014_decode_failure_requests_idr_at_most_once_per_interval() -> Result<(), String> {
        let transport = FakeTransport::default();
        transport
            .frames
            .lock()
            .map_err(|_| "frame queue poisoned".to_string())?
            .push_back(VideoFramePacket {
                seq: 0,
                data: vec![0xFFu8; 64],
                is_idr: false,
                color_space: 1,
            });
        let mut renderer = VideoRenderer::new()?;
        let batch = decode_available_frames(&transport, &mut renderer);
        assert_eq!(batch.outcome, DecodeOutcome::Failed);

        let now = Instant::now();
        let mut recovery = IdrRecovery::default();
        assert!(recovery.on_batch(&batch, now));
        assert!(!recovery.on_batch(&batch, now + Duration::from_millis(10)));
        assert!(recovery.on_batch(&batch, now + IDR_REQUEST_MIN_INTERVAL));
        Ok(())
    }
}
