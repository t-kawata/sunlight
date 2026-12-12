use std::collections::VecDeque;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use thiserror::Error;

use crate::limelight_ffi::*;

pub const PACKET_SIZE: i32 = 1392;
pub const AUDIO_CONFIGURATION: i32 = 0x0003_02CA;
pub const VIDEO_FORMAT: i32 = VIDEO_FORMAT_H264 as i32;
pub const COLOR_SPACE: i32 = COLORSPACE_REC_709 as i32;
pub const COLOR_RANGE: i32 = COLOR_RANGE_LIMITED as i32;
pub use crate::limelight_ffi::COLORSPACE_REC_709;
pub const DEFAULT_FRAME_QUEUE_CAPACITY: usize = 120;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("Limelight LiStartConnection failed with code {0}")]
    StartFailed(i32),
    #[error("invalid C string: {0}")]
    NulError(#[from] std::ffi::NulError),
}

#[derive(Debug, Clone)]
pub struct StreamParams {
    pub host_ip: String,
    pub app_version: String,
    pub gfe_version: String,
    pub rtsp_session_url: String,
    pub server_codec_mode_support: i32,
    pub width: i32,
    pub height: i32,
    pub fps: i32,
    pub bitrate_kbps: i32,
    pub rikey: [u8; 16],
    pub rikey_id: i32,
}

#[derive(Debug, Clone)]
pub struct VideoFramePacket {
    pub seq: u64,
    pub data: Vec<u8>,
    pub is_idr: bool,
    pub color_space: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    Accepted,
    ResetNeedsIdr,
    DroppedUntilIdr,
}

/// Ordered, bounded decode-unit queue. When capacity is exhausted the queue is
/// cleared and the client requests an IDR; it never silently overwrites or drops
/// a P-frame while later P-frames are delivered.
#[derive(Debug)]
pub struct FrameQueue {
    capacity: usize,
    packets: VecDeque<VideoFramePacket>,
    needs_idr: bool,
    dropped_units: u64,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl FrameQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            packets: VecDeque::with_capacity(capacity.max(1)),
            needs_idr: false,
            dropped_units: 0,
        }
    }

    pub fn push(&mut self, packet: VideoFramePacket) -> PushOutcome {
        if self.needs_idr && !packet.is_idr {
            self.dropped_units += 1;
            return PushOutcome::DroppedUntilIdr;
        }
        if self.packets.len() >= self.capacity {
            self.packets.clear();
            self.needs_idr = true;
            self.dropped_units += 1;
            if !packet.is_idr {
                return PushOutcome::ResetNeedsIdr;
            }
        }
        if packet.is_idr {
            self.needs_idr = false;
        }
        self.packets.push_back(packet);
        PushOutcome::Accepted
    }

    pub fn pop(&mut self) -> Option<VideoFramePacket> {
        self.packets.pop_front()
    }

    pub fn is_empty(&self) -> bool {
        self.packets.is_empty()
    }

    pub fn len(&self) -> usize {
        self.packets.len()
    }

    pub fn needs_idr(&self) -> bool {
        self.needs_idr
    }

    pub fn dropped_units(&self) -> u64 {
        self.dropped_units
    }

    /// Drops everything queued and accepts only a fresh IDR.
    ///
    /// Used after a decode failure: every queued P-frame references the
    /// broken picture, so replaying them cannot recover. The host is asked
    /// for a new IDR separately.
    pub fn reset_to_idr(&mut self) {
        self.dropped_units += self.packets.len() as u64;
        self.packets.clear();
        self.needs_idr = true;
    }
}

pub trait StreamTransport: Send {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn start(&mut self, params: &StreamParams) -> Result<(), TransportError>;
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn stop(&mut self);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn is_connected(&self) -> bool;
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn rx_bytes(&self) -> u64;
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn rx_units(&self) -> u64;
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn take_frame(&self) -> Option<VideoFramePacket>;
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn request_idr(&self);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn discard_until_idr(&self);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_mouse_position(&self, x: i16, y: i16, reference_width: i16, reference_height: i16);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_mouse_button(&self, action: i8, button: i32);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_scroll(&self, delta_x: i16, delta_y: i16);
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_key(&self, virtual_key: i16, action: i8, modifiers: i8);
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
struct GlobalCallbackSink {
    queue: Arc<Mutex<FrameQueue>>,
    rx_bytes: Arc<AtomicU64>,
    rx_units: Arc<AtomicU64>,
    connected: Arc<AtomicBool>,
    next_sequence: Arc<AtomicU64>,
}

static GLOBAL_SINK: OnceLock<Mutex<Option<GlobalCallbackSink>>> = OnceLock::new();

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
fn sink_cell() -> &'static Mutex<Option<GlobalCallbackSink>> {
    GLOBAL_SINK.get_or_init(|| Mutex::new(None))
}

unsafe extern "C" fn decoder_setup(
    _video_format: c_int,
    _width: c_int,
    _height: c_int,
    _redraw_rate: c_int,
    _context: *mut c_void,
    _flags: c_int,
) -> c_int {
    DR_OK as c_int
}

unsafe extern "C" fn decoder_start() {
    log::debug!("decoder callback: start");
}

unsafe extern "C" fn decoder_stop() {
    log::debug!("decoder callback: stop");
}

unsafe extern "C" fn decoder_cleanup() {
    log::debug!("decoder callback: cleanup");
}

unsafe extern "C" fn decoder_submit(decode_unit: PDECODE_UNIT) -> c_int {
    if decode_unit.is_null() {
        return DR_OK as c_int;
    }
    // SAFETY: Limelight guarantees a valid DECODE_UNIT for the callback duration.
    let unit = unsafe { &*decode_unit };
    let mut assembled = Vec::with_capacity(unit.fullLength.max(0) as usize);
    let mut entry = unit.bufferList;
    while !entry.is_null() {
        // SAFETY: the buffer list entry is valid for the callback duration.
        let buffer = unsafe { &*entry };
        if !buffer.data.is_null() && buffer.length > 0 {
            // SAFETY: Limelight guarantees length bytes at the buffer pointer.
            let slice = unsafe {
                std::slice::from_raw_parts(buffer.data.cast::<u8>(), buffer.length as usize)
            };
            assembled.extend_from_slice(slice);
        }
        entry = buffer.next;
    }

    let is_idr = unit.frameType == FRAME_TYPE_IDR as c_int;
    if let Ok(guard) = sink_cell().lock()
        && let Some(sink) = guard.as_ref()
    {
        sink.rx_bytes
            .fetch_add(assembled.len() as u64, Ordering::Relaxed);
        sink.rx_units.fetch_add(1, Ordering::Relaxed);
        let sequence = sink.next_sequence.fetch_add(1, Ordering::Relaxed);
        let outcome = if let Ok(mut queue) = sink.queue.lock() {
            queue.push(VideoFramePacket {
                seq: sequence,
                data: assembled,
                is_idr,
                color_space: unit.colorspace,
            })
        } else {
            PushOutcome::DroppedUntilIdr
        };
        if outcome == PushOutcome::ResetNeedsIdr {
            // SAFETY: the connection is active while the callback is invoked.
            unsafe { LiRequestIdrFrame() };
        }
    }
    DR_OK as c_int
}

unsafe extern "C" fn listener_started() {
    if let Ok(guard) = sink_cell().lock()
        && let Some(sink) = guard.as_ref()
    {
        sink.connected.store(true, Ordering::SeqCst);
    }
}

unsafe extern "C" fn listener_terminated(_error_code: c_int) {
    if let Ok(guard) = sink_cell().lock()
        && let Some(sink) = guard.as_ref()
    {
        sink.connected.store(false, Ordering::SeqCst);
    }
}

unsafe extern "C" fn listener_stage_starting(stage: c_int) {
    log::trace!("connection stage starting: {stage}");
}

unsafe extern "C" fn listener_stage_complete(stage: c_int) {
    log::trace!("connection stage complete: {stage}");
}

unsafe extern "C" fn listener_stage_failed(stage: c_int, error_code: c_int) {
    log::warn!("connection stage {stage} failed: {error_code}");
}

unsafe extern "C" fn listener_rumble(controller: u16, low: u16, high: u16) {
    log::trace!("rumble controller={controller} low={low} high={high}");
}

unsafe extern "C" fn listener_status(status: c_int) {
    log::trace!("connection status: {status}");
}

unsafe extern "C" fn listener_hdr(enabled: bool) {
    log::trace!("HDR mode: {enabled}");
}

pub struct LimelightTransport {
    queue: Arc<Mutex<FrameQueue>>,
    rx_bytes: Arc<AtomicU64>,
    rx_units: Arc<AtomicU64>,
    connected: Arc<AtomicBool>,
    next_sequence: Arc<AtomicU64>,
    started: bool,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl Default for LimelightTransport {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn default() -> Self {
        Self::new()
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl LimelightTransport {
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_FRAME_QUEUE_CAPACITY)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            queue: Arc::new(Mutex::new(FrameQueue::new(capacity))),
            rx_bytes: Arc::new(AtomicU64::new(0)),
            rx_units: Arc::new(AtomicU64::new(0)),
            connected: Arc::new(AtomicBool::new(false)),
            next_sequence: Arc::new(AtomicU64::new(0)),
            started: false,
        }
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl StreamTransport for LimelightTransport {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn start(&mut self, params: &StreamParams) -> Result<(), TransportError> {
        if self.started {
            self.stop();
        }
        if let Ok(mut guard) = sink_cell().lock() {
            *guard = Some(GlobalCallbackSink {
                queue: self.queue.clone(),
                rx_bytes: self.rx_bytes.clone(),
                rx_units: self.rx_units.clone(),
                connected: self.connected.clone(),
                next_sequence: self.next_sequence.clone(),
            });
        }

        let address = CString::new(params.host_ip.as_str())?;
        let app_version = CString::new(params.app_version.as_str())?;
        let gfe_version = CString::new(params.gfe_version.as_str())?;
        let rtsp_url = CString::new(params.rtsp_session_url.as_str())?;

        let mut server_info = SERVER_INFORMATION {
            address: address.as_ptr(),
            serverInfoAppVersion: app_version.as_ptr(),
            serverInfoGfeVersion: gfe_version.as_ptr(),
            rtspSessionUrl: rtsp_url.as_ptr(),
            serverCodecModeSupport: params.server_codec_mode_support,
        };

        let mut remote_input_iv = [0 as c_char; 16];
        remote_input_iv[0] = ((params.rikey_id >> 24) & 0xFF) as c_char;
        remote_input_iv[1] = ((params.rikey_id >> 16) & 0xFF) as c_char;
        remote_input_iv[2] = ((params.rikey_id >> 8) & 0xFF) as c_char;
        remote_input_iv[3] = (params.rikey_id & 0xFF) as c_char;
        let mut stream_config = STREAM_CONFIGURATION {
            width: params.width,
            height: params.height,
            fps: params.fps,
            bitrate: params.bitrate_kbps,
            packetSize: PACKET_SIZE,
            streamingRemotely: 0,
            audioConfiguration: AUDIO_CONFIGURATION,
            supportedVideoFormats: VIDEO_FORMAT,
            colorSpace: COLOR_SPACE,
            colorRange: COLOR_RANGE,
            remoteInputAesKey: params.rikey.map(|byte| byte as c_char),
            remoteInputAesIv: remote_input_iv,
            ..Default::default()
        };

        let mut decoder_callbacks = DECODER_RENDERER_CALLBACKS {
            setup: Some(decoder_setup),
            start: Some(decoder_start),
            stop: Some(decoder_stop),
            cleanup: Some(decoder_cleanup),
            submitDecodeUnit: Some(decoder_submit),
            capabilities: CAPABILITY_DIRECT_SUBMIT as c_int,
        };

        let mut audio_callbacks = AUDIO_RENDERER_CALLBACKS::default();
        let mut listener_callbacks = CONNECTION_LISTENER_CALLBACKS {
            stageStarting: Some(listener_stage_starting),
            stageComplete: Some(listener_stage_complete),
            stageFailed: Some(listener_stage_failed),
            connectionStarted: Some(listener_started),
            connectionTerminated: Some(listener_terminated),
            rumble: Some(listener_rumble),
            connectionStatusUpdate: Some(listener_status),
            setHdrMode: Some(listener_hdr),
            ..Default::default()
        };

        let result = unsafe {
            LiStartConnection(
                &mut server_info,
                &mut stream_config,
                &mut listener_callbacks,
                &mut decoder_callbacks,
                &mut audio_callbacks,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                0,
            )
        };
        if result != 0 {
            self.connected.store(false, Ordering::SeqCst);
            return Err(TransportError::StartFailed(result));
        }
        self.started = true;
        self.connected.store(true, Ordering::SeqCst);
        Ok(())
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn stop(&mut self) {
        if self.started {
            unsafe { LiStopConnection() };
            self.started = false;
        }
        self.connected.store(false, Ordering::SeqCst);
        if let Ok(mut queue) = self.queue.lock() {
            while queue.pop().is_some() {}
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn is_connected(&self) -> bool {
        self.started && self.connected.load(Ordering::SeqCst)
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn rx_bytes(&self) -> u64 {
        self.rx_bytes.load(Ordering::Relaxed)
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn rx_units(&self) -> u64 {
        self.rx_units.load(Ordering::Relaxed)
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn take_frame(&self) -> Option<VideoFramePacket> {
        self.queue.lock().ok().and_then(|mut queue| queue.pop())
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn request_idr(&self) {
        if self.is_connected() {
            // SAFETY: LiRequestIdrFrame is safe to call while a connection is active.
            unsafe { LiRequestIdrFrame() };
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn discard_until_idr(&self) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.reset_to_idr();
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_mouse_position(&self, x: i16, y: i16, reference_width: i16, reference_height: i16) {
        if self.is_connected() {
            unsafe { LiSendMousePositionEvent(x, y, reference_width, reference_height) };
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_mouse_button(&self, action: i8, button: i32) {
        if self.is_connected() {
            unsafe { LiSendMouseButtonEvent(action as c_char, button) };
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_scroll(&self, delta_x: i16, delta_y: i16) {
        if self.is_connected() {
            unsafe {
                if delta_y != 0 {
                    LiSendHighResScrollEvent(delta_y);
                }
                if delta_x != 0 {
                    LiSendHighResHScrollEvent(delta_x);
                }
            }
        }
    }

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn send_key(&self, virtual_key: i16, action: i8, modifiers: i8) {
        if self.is_connected() {
            unsafe { LiSendKeyboardEvent(virtual_key, action as c_char, modifiers as c_char) };
        }
    }
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl Drop for LimelightTransport {
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn frame(sequence: u64, is_idr: bool) -> VideoFramePacket {
        VideoFramePacket {
            seq: sequence,
            data: vec![sequence as u8],
            is_idr,
            color_space: COLORSPACE_REC_709 as u8,
        }
    }

    // @verifies C012
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c012_frame_queue_preserves_order_and_requests_idr_on_overflow() {
        let mut queue = FrameQueue::new(2);
        assert_eq!(queue.push(frame(1, true)), PushOutcome::Accepted);
        assert_eq!(queue.push(frame(2, false)), PushOutcome::Accepted);
        assert_eq!(queue.push(frame(3, false)), PushOutcome::ResetNeedsIdr);
        assert!(queue.is_empty());
        assert!(queue.needs_idr());
        assert_eq!(queue.push(frame(4, false)), PushOutcome::DroppedUntilIdr);
        assert_eq!(queue.push(frame(5, true)), PushOutcome::Accepted);
        assert_eq!(queue.pop().map(|packet| packet.seq), Some(5));
        assert!(queue.pop().is_none());
    }

    // @verifies C012
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c012_frame_queue_does_not_overwrite_an_unread_idr() {
        let mut queue = FrameQueue::new(4);
        assert_eq!(queue.push(frame(1, true)), PushOutcome::Accepted);
        assert_eq!(queue.push(frame(2, false)), PushOutcome::Accepted);
        assert_eq!(queue.pop().map(|packet| packet.seq), Some(1));
        assert_eq!(queue.pop().map(|packet| packet.seq), Some(2));
        assert!(queue.pop().is_none());
    }

    // @verifies C012
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c012_reset_to_idr_drops_the_broken_reference_chain() {
        let mut queue = FrameQueue::new(8);
        assert_eq!(queue.push(frame(1, true)), PushOutcome::Accepted);
        assert_eq!(queue.push(frame(2, false)), PushOutcome::Accepted);
        assert_eq!(queue.push(frame(3, false)), PushOutcome::Accepted);
        queue.reset_to_idr();
        assert!(queue.is_empty());
        assert!(queue.needs_idr());
        assert_eq!(queue.dropped_units(), 3);
        assert_eq!(queue.push(frame(4, false)), PushOutcome::DroppedUntilIdr);
        assert_eq!(queue.push(frame(5, true)), PushOutcome::Accepted);
        assert_eq!(queue.pop().map(|packet| packet.seq), Some(5));
    }
}
