// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::keyboard::KeyCode;

use crate::app::{ConnectionController, ConnectionState, SystemClock};
use crate::identity::ClientIdentity;
use crate::input::{WINDOWS_VK_KANA, keycode_to_win32_vk};
use crate::pairing::{HttpPairingApi, PinApprovalMode, generate_pin, pair_with_host};
use crate::render::VideoRenderer;
use crate::sunshine_api::{
    HostEndpoint, PinnedCertificates, SessionGeometry, TlsTrust, fetch_server_info,
    resume_or_launch_desktop,
};
use crate::transport::{LimelightTransport, StreamParams, StreamTransport};

const E2E_FRAME_TIMEOUT: Duration = Duration::from_secs(12);
const E2E_FRAME_POLL: Duration = Duration::from_millis(16);
const E2E_RESTART_TIMEOUT: Duration = Duration::from_secs(15);
const E2E_STREAM_WIDTH: u32 = 1920;
const E2E_STREAM_HEIGHT: u32 = 1080;
const E2E_BITRATE_KBPS: i32 = 10_000;
const E2E_FPS: u32 = 60;
const E2E_INPUT_SETTLE: Duration = Duration::from_millis(80);
const E2E_OCCLUSION_SETTLE: Duration = Duration::from_millis(300);
const E2E_OCCLUSION_WINDOW: Duration = Duration::from_secs(1);
const E2E_RECONNECT_DELAY: Duration = Duration::from_millis(500);
const BUTTON_ACTION_PRESS: i8 = 0x07;
const BUTTON_ACTION_RELEASE: i8 = 0x08;
const BUTTON_LEFT: i32 = 0x01;
const KEY_ACTION_DOWN: i8 = 0x03;
const KEY_ACTION_UP: i8 = 0x04;

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
fn trust_for(identity: &ClientIdentity, uniqueid: &str) -> TlsTrust {
    identity
        .pinned_server(uniqueid)
        .map(|record| TlsTrust::Pinned(PinnedCertificates::new([record.cert_pem.clone()])))
        .unwrap_or(TlsTrust::Bootstrap)
}

async fn launch_params(
    endpoint: &HostEndpoint,
    identity: &ClientIdentity,
) -> Result<StreamParams, String> {
    // The harness starts from a disposable target, so this discovery probe is
    // deliberately the pre-pairing Bootstrap path. The session request below
    // uses the pinned record whenever one exists.
    let info = fetch_server_info(
        endpoint,
        identity,
        &TlsTrust::Bootstrap,
        Duration::from_secs(3),
    )
    .await
    .map_err(|error| format!("serverinfo failed: {error}"))?;
    if !info.paired {
        return Err("PairStatus is still 0".to_string());
    }
    let trust = trust_for(identity, &info.uniqueid);
    let launch = resume_or_launch_desktop(
        endpoint,
        identity,
        &trust,
        SessionGeometry {
            width: E2E_STREAM_WIDTH,
            height: E2E_STREAM_HEIGHT,
            fps: E2E_FPS,
        },
        info.current_game,
    )
    .await
    .map_err(|error| format!("launch failed: {error}"))?;
    Ok(StreamParams {
        host_ip: endpoint.ip.clone(),
        app_version: info.app_version,
        gfe_version: info.gfe_version,
        rtsp_session_url: launch.rtsp_session_url,
        server_codec_mode_support: info.server_codec_mode_support as i32,
        width: E2E_STREAM_WIDTH as i32,
        height: E2E_STREAM_HEIGHT as i32,
        fps: E2E_FPS as i32,
        bitrate_kbps: E2E_BITRATE_KBPS,
        rikey: launch.rikey,
        rikey_id: launch.rikey_id as i32,
    })
}

fn wait_for_decoded_frames(
    renderer: &mut VideoRenderer,
    controller: &ConnectionController<LimelightTransport, SystemClock>,
    minimum_frames: u64,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(frame) = controller.transport.take_frame() {
            renderer.decode_annex_b_as(&frame.data, frame.color_space);
            if renderer.decoded_frames >= minimum_frames {
                return Ok(());
            }
        }
        std::thread::sleep(E2E_FRAME_POLL);
    }
    Err(format!(
        "decoded {} frames, expected at least {minimum_frames}",
        renderer.decoded_frames
    ))
}

/// Writes the decoded frame to a 24-bit BMP when `SUNLIGHT_E2E_DUMP_FRAME`
/// names a path. This exists so a real E2E run can be inspected visually
/// without a WindowServer; it is inert unless the variable is set.
fn dump_decoded_frame_if_requested(renderer: &VideoRenderer) -> Result<(), String> {
    let Ok(path) = std::env::var("SUNLIGHT_E2E_DUMP_FRAME") else {
        return Ok(());
    };
    if renderer.frame_w == 0 || renderer.frame_h == 0 {
        return Err("no decoded frame to dump".to_string());
    }
    let width = renderer.frame_w;
    let height = renderer.frame_h;
    let row_stride = (width * 3).div_ceil(4) * 4;
    let pixel_bytes = row_stride
        .checked_mul(height)
        .and_then(|size| u32::try_from(size).ok())
        .ok_or_else(|| "frame too large for BMP".to_string())?;
    let file_size = 54u32
        .checked_add(pixel_bytes)
        .ok_or_else(|| "frame too large for BMP".to_string())?;

    let mut bmp = Vec::with_capacity(file_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    bmp.extend_from_slice(&(height as i32).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&24u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&pixel_bytes.to_le_bytes());
    bmp.extend_from_slice(&2835i32.to_le_bytes());
    bmp.extend_from_slice(&2835i32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());

    let padding = row_stride - width * 3;
    for y in (0..height).rev() {
        for x in 0..width {
            let pixel = renderer.frame_xrgb[y * width + x];
            bmp.push((pixel & 0xFF) as u8);
            bmp.push(((pixel >> 8) & 0xFF) as u8);
            bmp.push(((pixel >> 16) & 0xFF) as u8);
        }
        bmp.extend(std::iter::repeat_n(0u8, padding));
    }
    std::fs::write(&path, bmp).map_err(|error| format!("failed to write {path}: {error}"))
}

fn send_input_roundtrip(
    controller: &ConnectionController<LimelightTransport, SystemClock>,
    events_log: &Path,
) -> Result<(), String> {
    controller.transport.send_mouse_position(
        960,
        540,
        E2E_STREAM_WIDTH as i16,
        E2E_STREAM_HEIGHT as i16,
    );
    std::thread::sleep(E2E_INPUT_SETTLE);
    controller
        .transport
        .send_mouse_button(BUTTON_ACTION_PRESS, BUTTON_LEFT);
    std::thread::sleep(E2E_INPUT_SETTLE);
    controller
        .transport
        .send_mouse_button(BUTTON_ACTION_RELEASE, BUTTON_LEFT);
    std::thread::sleep(E2E_INPUT_SETTLE);
    controller.transport.send_scroll(0, 120);
    std::thread::sleep(E2E_INPUT_SETTLE);
    let key_a =
        keycode_to_win32_vk(KeyCode::KeyA).ok_or_else(|| "KeyA is not mapped".to_string())?;
    controller.transport.send_key(key_a, KEY_ACTION_DOWN, 0);
    std::thread::sleep(E2E_INPUT_SETTLE);
    controller.transport.send_key(key_a, KEY_ACTION_UP, 0);

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(log) = std::fs::read_to_string(events_log)
            && log.contains("MOUSE_DOWN")
            && log.contains("SCROLL")
            && log.contains("KEY_DOWN")
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if let Ok(log) = std::fs::read_to_string(events_log) {
        if !(log.contains("MOUSE_DOWN") && log.contains("SCROLL") && log.contains("KEY_DOWN")) {
            return Err("e2e_target did not observe MOUSE_DOWN, SCROLL, and KEY_DOWN".to_string());
        }
    } else {
        return Err("could not read the e2e_target event log".to_string());
    }

    // Forward the genuine JIS kana key (VK_KANA) and let the host decide what
    // it means. The harness starts on ABC and proves the host switched to a
    // Kotoeri source, which only happens when the host receives a real kana
    // key. Sent last so the switch cannot race the observations above.
    controller
        .transport
        .send_key(WINDOWS_VK_KANA, KEY_ACTION_DOWN, 0);
    std::thread::sleep(E2E_INPUT_SETTLE);
    controller
        .transport
        .send_key(WINDOWS_VK_KANA, KEY_ACTION_UP, 0);
    std::thread::sleep(E2E_INPUT_SETTLE);
    Ok(())
}

pub struct E2eConfig<'a> {
    pub ip: &'a str,
    pub admin_user: &'a str,
    pub admin_pass: &'a str,
    pub events_log_path: &'a Path,
    pub config_dir: &'a Path,
    pub restart_cmd: Option<&'a str>,
}

pub async fn run_e2e_verify(config: E2eConfig<'_>) -> Result<(), String> {
    let E2eConfig {
        ip,
        admin_user,
        admin_pass,
        events_log_path,
        config_dir,
        restart_cmd,
    } = config;
    crate::telemetry::init();
    let mut identity =
        ClientIdentity::load_or_create(config_dir).map_err(|error| error.to_string())?;
    let endpoint = HostEndpoint::new(ip);
    let initial_trust = TlsTrust::Bootstrap;
    let before = fetch_server_info(&endpoint, &identity, &initial_trust, Duration::from_secs(3))
        .await
        .map_err(|error| format!("pre-pair /serverinfo failed: {error}"))?;

    if !before.paired {
        let api = Arc::new(
            HttpPairingApi::from_identity(
                &identity,
                Some((admin_user.to_string(), admin_pass.to_string())),
            )
            .map_err(|error| error.to_string())?,
        );
        let pin = generate_pin();
        pair_with_host(
            api,
            &endpoint,
            &mut identity,
            &pin,
            PinApprovalMode::Headless {
                client_name: "sunlight-e2e",
            },
        )
        .await
        .map_err(|error| format!("headless pairing failed: {error}"))?;
        identity
            .save(config_dir)
            .map_err(|error| error.to_string())?;
    }

    let params = launch_params(&endpoint, &identity).await?;
    let transport = LimelightTransport::new();
    let mut controller = ConnectionController::new(transport, SystemClock);
    controller.on_occluded(false);
    controller.tick(Instant::now() + E2E_RECONNECT_DELAY, Some(&params));
    if controller.state != ConnectionState::Streaming {
        return Err("LimelightTransport did not enter Streaming".to_string());
    }

    let mut renderer = VideoRenderer::new()?;
    wait_for_decoded_frames(&mut renderer, &controller, 5, E2E_FRAME_TIMEOUT)?;
    dump_decoded_frame_if_requested(&renderer)?;
    send_input_roundtrip(&controller, events_log_path)?;

    controller.on_occluded(true);
    std::thread::sleep(E2E_OCCLUSION_SETTLE);
    let rx_before = controller.transport.rx_bytes();
    std::thread::sleep(E2E_OCCLUSION_WINDOW);
    let rx_after = controller.transport.rx_bytes();
    if rx_after != rx_before {
        return Err(format!(
            "occluded transport received {} bytes",
            rx_after.saturating_sub(rx_before)
        ));
    }

    if let Some(command) = restart_cmd {
        let status = std::process::Command::new("sh")
            .arg("-c")
            .arg(command)
            .status()
            .map_err(|error| format!("restart command failed: {error}"))?;
        if !status.success() {
            return Err(format!("restart command exited with {status}"));
        }

        let restart_deadline = Instant::now() + E2E_RESTART_TIMEOUT;
        let restarted_params = loop {
            if Instant::now() >= restart_deadline {
                return Err("Sunshine did not return after restart".to_string());
            }
            match launch_params(&endpoint, &identity).await {
                Ok(params) => break params,
                Err(_) => std::thread::sleep(Duration::from_millis(250)),
            }
        };
        controller.on_occluded(false);
        controller.tick(
            Instant::now() + E2E_RECONNECT_DELAY,
            Some(&restarted_params),
        );
        if controller.state != ConnectionState::Streaming {
            return Err("same controller did not recover after restart".to_string());
        }
        let frames_before = renderer.decoded_frames;
        wait_for_decoded_frames(
            &mut renderer,
            &controller,
            frames_before + 3,
            E2E_FRAME_TIMEOUT,
        )?;
    }

    controller.transport.stop();
    Ok(())
}
