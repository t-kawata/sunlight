use font8x8::{BASIC_FONTS, UnicodeFonts};
use openh264::decoder::Decoder;
use openh264::formats::YUVSource;

const BACKGROUND_COLOR: u32 = 0x0010_1418;
const OSD_BACKGROUND_DIVISOR: u32 = 4;
const OSD_TINT_RED: u32 = 12;
const OSD_TINT_GREEN: u32 = 14;
const OSD_TINT_BLUE: u32 = 18;
const OSD_BORDER_COLOR: u32 = 0x004A_9EFF;
const OSD_TEXT_COLOR: u32 = 0x00FF_FFFF;
const OSD_SCALE: usize = 2;
const GLYPH_WIDTH: usize = 8;
const OSD_PADDING_X: usize = 16;
const OSD_PADDING_Y: usize = 10;
const OSD_TOP_MARGIN: usize = 20;

/// Result of submitting one access unit to the decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeOutcome {
    Decoded,
    AwaitingMoreData,
    Failed,
}

pub struct VideoRenderer {
    decoder: Decoder,
    pub frame_xrgb: Vec<u32>,
    pub frame_w: usize,
    pub frame_h: usize,
    pub decoded_frames: u64,
    scaled_row: Vec<u32>,
    horizontal_map: ScaleMap,
    vertical_map: ScaleMap,
}

// [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
impl VideoRenderer {
    pub fn new() -> Result<Self, String> {
        let decoder = Decoder::new().map_err(|error| format!("OpenH264 init failed: {error}"))?;
        Ok(Self {
            decoder,
            frame_xrgb: Vec::new(),
            frame_w: 0,
            frame_h: 0,
            decoded_frames: 0,
            scaled_row: Vec::new(),
            horizontal_map: ScaleMap::default(),
            vertical_map: ScaleMap::default(),
        })
    }

    pub fn decode_annex_b(&mut self, nal_bytes: &[u8]) -> DecodeOutcome {
        self.decode_annex_b_as(nal_bytes, 1)
    }

    /// Decodes one access unit and converts it with the matrix the host
    /// declared for that frame.
    ///
    /// The three outcomes are distinct because only a real decode failure
    /// justifies asking the host for a fresh IDR: "no picture yet" is the
    /// normal result while SPS/PPS-only data is being parsed.
    pub fn decode_annex_b_as(&mut self, nal_bytes: &[u8], color_space_byte: u8) -> DecodeOutcome {
        let yuv = match self.decoder.decode(nal_bytes) {
            Ok(Some(yuv)) => yuv,
            Ok(None) => return DecodeOutcome::AwaitingMoreData,
            Err(_) => return DecodeOutcome::Failed,
        };
        let (width, height) = yuv.dimensions();
        let (y_stride, u_stride, v_stride) = yuv.strides();
        self.frame_w = width;
        self.frame_h = height;
        self.frame_xrgb.resize(width * height, 0);
        yuv420_to_xrgb8888_as(
            Yuv420Frame {
                y: yuv.y(),
                u: yuv.u(),
                v: yuv.v(),
                width,
                height,
                y_stride,
                u_stride,
                v_stride,
            },
            &mut self.frame_xrgb,
            stream_color_space_for(color_space_byte),
        );
        self.decoded_frames += 1;
        DecodeOutcome::Decoded
    }

    /// Draws the latest decoded frame into the surface, letterboxing to keep
    /// the stream's aspect ratio instead of stretching it to the window.
    ///
    /// The 1:1 fast path is used when the surfaces already match.
    pub fn composite_to_surface(
        &mut self,
        destination: &mut [u32],
        destination_width: usize,
        destination_height: usize,
        osd_text: Option<&str>,
    ) {
        if destination_width == 0 || destination_height == 0 {
            return;
        }
        if destination.len() < destination_width * destination_height {
            return;
        }
        if self.frame_w == 0 || self.frame_h == 0 || self.frame_xrgb.is_empty() {
            destination.fill(BACKGROUND_COLOR);
        } else if self.frame_w == destination_width && self.frame_h == destination_height {
            destination[..self.frame_xrgb.len()].copy_from_slice(&self.frame_xrgb);
        } else {
            self.draw_letterboxed(destination, destination_width, destination_height);
        }

        if let Some(text) = osd_text {
            draw_osd_badge(destination, destination_width, destination_height, text);
        }
    }

    fn draw_letterboxed(
        &mut self,
        destination: &mut [u32],
        destination_width: usize,
        destination_height: usize,
    ) {
        destination.fill(BACKGROUND_COLOR);
        let viewport = fit_viewport(
            self.frame_w,
            self.frame_h,
            destination_width,
            destination_height,
        );
        if viewport.width == 0 || viewport.height == 0 {
            return;
        }

        self.horizontal_map = ScaleMap::build(self.frame_w, viewport.width);
        self.vertical_map = ScaleMap::build(self.frame_h, viewport.height);
        self.scaled_row
            .resize(viewport.width * self.frame_h, BACKGROUND_COLOR);

        for source_row_index in 0..self.frame_h {
            let source_row = &self.frame_xrgb[source_row_index * self.frame_w..][..self.frame_w];
            let destination_row =
                &mut self.scaled_row[source_row_index * viewport.width..][..viewport.width];
            self.horizontal_map.resize_row(source_row, destination_row);
        }

        for destination_row_index in 0..viewport.height {
            let y0 = self.vertical_map.first[destination_row_index];
            let y1 = self.vertical_map.second[destination_row_index];
            let weight = u32::from(self.vertical_map.weight[destination_row_index]);
            let row0 = &self.scaled_row[y0 * viewport.width..][..viewport.width];
            let row1 = &self.scaled_row[y1 * viewport.width..][..viewport.width];
            let output_start =
                (viewport.y + destination_row_index) * destination_width + viewport.x;
            let output = &mut destination[output_start..][..viewport.width];
            for (x, pixel) in output.iter_mut().enumerate() {
                *pixel = blend_xrgb(row0[x], row1[x], weight);
            }
        }
    }
}

/// Destination rectangle that keeps the source aspect ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

/// Centers the source inside the destination without stretching it.
pub fn fit_viewport(
    source_width: usize,
    source_height: usize,
    destination_width: usize,
    destination_height: usize,
) -> Viewport {
    if source_width == 0 || source_height == 0 || destination_width == 0 || destination_height == 0
    {
        return Viewport {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
    }
    let width_limited = destination_width * source_height <= destination_height * source_width;
    if width_limited {
        let height =
            (source_height * destination_width / source_width).clamp(1, destination_height);
        Viewport {
            x: 0,
            y: (destination_height - height) / 2,
            width: destination_width,
            height,
        }
    } else {
        let width = (source_width * destination_height / source_height).clamp(1, destination_width);
        Viewport {
            x: (destination_width - width) / 2,
            y: 0,
            width,
            height: destination_height,
        }
    }
}

/// Precomputed linear sampling positions for one axis.
#[derive(Debug, Default)]
struct ScaleMap {
    first: Vec<usize>,
    second: Vec<usize>,
    weight: Vec<u16>,
}

impl ScaleMap {
    fn build(source_len: usize, destination_len: usize) -> Self {
        if source_len == 0 || destination_len == 0 {
            return Self::default();
        }
        let mut map = Self {
            first: Vec::with_capacity(destination_len),
            second: Vec::with_capacity(destination_len),
            weight: Vec::with_capacity(destination_len),
        };
        let max_fixed = (source_len as u64 - 1) * 256;
        for index in 0..destination_len {
            let centered = ((index as u64 * 2 + 1) * source_len as u64 * 256
                / (destination_len as u64 * 2))
                .saturating_sub(128);
            let fixed = centered.min(max_fixed);
            let first = (fixed >> 8) as usize;
            map.first.push(first);
            map.second.push((first + 1).min(source_len - 1));
            map.weight.push((fixed & 0xFF) as u16);
        }
        map
    }

    fn resize_row(&self, source: &[u32], destination: &mut [u32]) {
        for (index, pixel) in destination.iter_mut().enumerate() {
            let first = source[self.first[index]];
            let second = source[self.second[index]];
            *pixel = blend_xrgb(first, second, u32::from(self.weight[index]));
        }
    }
}

/// Linear blend of two 0x00RRGGBB pixels; `weight_second` runs 0..=256.
fn blend_xrgb(first: u32, second: u32, weight_second: u32) -> u32 {
    let weight_first = 256 - weight_second;
    let rb = ((((first & 0x00FF_00FF) as u64 * u64::from(weight_first))
        + ((second & 0x00FF_00FF) as u64 * u64::from(weight_second)))
        >> 8) as u32
        & 0x00FF_00FF;
    let green = ((((first >> 8) & 0xFF) * weight_first + (((second >> 8) & 0xFF) * weight_second))
        >> 8)
        & 0xFF;
    rb | (green << 8)
}

pub struct Yuv420Frame<'a> {
    pub y: &'a [u8],
    pub u: &'a [u8],
    pub v: &'a [u8],
    pub width: usize,
    pub height: usize,
    pub y_stride: usize,
    pub u_stride: usize,
    pub v_stride: usize,
}

/// Color matrix declared by the negotiated stream.
///
/// Sunshine encodes SDR with BT.709 by default. Only an explicit BT.601
/// declaration from the host switches the conversion to BT.601; every other
/// value, including unknown ones, is treated as BT.709 so the picture matches
/// the host encoder instead of being silently sheared in color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    Bt601,
    Bt709,
}

/// Maps the Limelight `DECODE_UNIT.colorspace` byte to a conversion matrix.
pub fn stream_color_space_for(color_space_byte: u8) -> ColorSpace {
    if color_space_byte == 0 {
        ColorSpace::Bt601
    } else {
        ColorSpace::Bt709
    }
}

/// BT.601 limited-range YUV420p to 0x00RRGGBB.
pub fn yuv420_to_xrgb8888(frame: Yuv420Frame<'_>, output: &mut [u32]) {
    yuv420_to_xrgb8888_as(frame, output, ColorSpace::Bt601);
}

/// Limited-range YUV420p to 0x00RRGGBB using the requested color matrix.
pub fn yuv420_to_xrgb8888_as(frame: Yuv420Frame<'_>, output: &mut [u32], color_space: ColorSpace) {
    let Yuv420Frame {
        y: y_plane,
        u: u_plane,
        v: v_plane,
        width,
        height,
        y_stride,
        u_stride,
        v_stride,
    } = frame;
    if output.len() < width * height {
        return;
    }
    for row in 0..height {
        let y_row = row * y_stride;
        let chroma_row = row / 2;
        let u_row = chroma_row * u_stride;
        let v_row = chroma_row * v_stride;
        let output_row = row * width;
        for column in 0..width {
            let y_value = i32::from(y_plane[y_row + column]);
            let u_value = i32::from(u_plane[u_row + column / 2]) - 128;
            let v_value = i32::from(v_plane[v_row + column / 2]) - 128;
            let c = (y_value - 16).max(0);
            // Limited-range coefficients in 8-bit fixed point (>>8 rounding):
            //   BT.601: R 1.596, G -0.391/-0.813, B 2.017
            //   BT.709: R 1.793, G -0.213/-0.533, B 2.112
            let (r_coeff, g_u_coeff, g_v_coeff, b_coeff) = match color_space {
                ColorSpace::Bt601 => (409, -100, -208, 516),
                ColorSpace::Bt709 => (459, -55, -136, 541),
            };
            let r = ((298 * c + r_coeff * v_value + 128) >> 8).clamp(0, 255) as u32;
            let g = ((298 * c + g_u_coeff * u_value + g_v_coeff * v_value + 128) >> 8).clamp(0, 255)
                as u32;
            let b = ((298 * c + b_coeff * u_value + 128) >> 8).clamp(0, 255) as u32;
            output[output_row + column] = (r << 16) | (g << 8) | b;
        }
    }
}

pub fn draw_osd_badge(buffer: &mut [u32], width: usize, height: usize, label: &str) {
    if width < 64 || height < 48 || label.is_empty() || buffer.len() < width * height {
        return;
    }
    let character_width = GLYPH_WIDTH * OSD_SCALE;
    let character_height = GLYPH_WIDTH * OSD_SCALE;
    let text_width = label.chars().count() * character_width;
    let box_width = (text_width + OSD_PADDING_X * 2).min(width.saturating_sub(16));
    let box_height = (character_height + OSD_PADDING_Y * 2).min(height.saturating_sub(16));
    let start_x = (width - box_width) / 2;
    let start_y = OSD_TOP_MARGIN.min(height.saturating_sub(box_height));

    for y in start_y..(start_y + box_height) {
        for x in start_x..(start_x + box_width) {
            let index = y * width + x;
            let is_border = y == start_y
                || y == start_y + box_height - 1
                || x == start_x
                || x == start_x + box_width - 1;
            if is_border {
                buffer[index] = OSD_BORDER_COLOR;
            } else {
                let background = buffer[index];
                let red = ((background >> 16) & 0xFF) / OSD_BACKGROUND_DIVISOR + OSD_TINT_RED;
                let green = ((background >> 8) & 0xFF) / OSD_BACKGROUND_DIVISOR + OSD_TINT_GREEN;
                let blue = (background & 0xFF) / OSD_BACKGROUND_DIVISOR + OSD_TINT_BLUE;
                buffer[index] = (red << 16) | (green << 8) | blue;
            }
        }
    }

    let mut cursor_x = start_x + OSD_PADDING_X;
    let cursor_y = start_y + OSD_PADDING_Y;
    for character in label.chars() {
        if cursor_x + character_width > start_x + box_width - OSD_PADDING_X {
            break;
        }
        let glyph = BASIC_FONTS.get(character).unwrap_or([0u8; GLYPH_WIDTH]);
        for (glyph_y, row_bits) in glyph.iter().enumerate() {
            for glyph_x in 0..GLYPH_WIDTH {
                if (row_bits >> glyph_x) & 1 == 1 {
                    for scale_y in 0..OSD_SCALE {
                        for scale_x in 0..OSD_SCALE {
                            let pixel_x = cursor_x + glyph_x * OSD_SCALE + scale_x;
                            let pixel_y = cursor_y + glyph_y * OSD_SCALE + scale_y;
                            if pixel_x < width && pixel_y < height {
                                buffer[pixel_y * width + pixel_x] = OSD_TEXT_COLOR;
                            }
                        }
                    }
                }
            }
        }
        cursor_x += character_width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openh264::encoder::Encoder;
    use openh264::formats::{RgbSliceU8, YUVBuffer};

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_stream_color_matrix_is_bt709_and_matches_the_negotiated_stream() {
        assert_eq!(
            crate::transport::COLOR_SPACE,
            crate::transport::COLORSPACE_REC_709 as i32
        );
        assert_eq!(stream_color_space_for(0), ColorSpace::Bt601);
        assert_eq!(stream_color_space_for(1), ColorSpace::Bt709);
        assert_eq!(stream_color_space_for(2), ColorSpace::Bt709);
        assert_eq!(stream_color_space_for(255), ColorSpace::Bt709);
    }

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_bt709_conversion_uses_rec709_coefficients() {
        // Pure red encoded in BT.709 limited range must round-trip stronger than
        // the same luma/chroma decoded with BT.601 coefficients.
        let mut output = vec![0u32; 4];
        yuv420_to_xrgb8888_as(
            Yuv420Frame {
                y: &[63u8; 4],
                u: &[90u8; 1],
                v: &[240u8; 1],
                width: 2,
                height: 2,
                y_stride: 2,
                u_stride: 1,
                v_stride: 1,
            },
            &mut output,
            ColorSpace::Bt709,
        );
        let pixel = output[0];
        let red = (pixel >> 16) & 0xFF;
        let green = (pixel >> 8) & 0xFF;
        let blue = pixel & 0xFF;
        assert_eq!(red, 255, "BT.709 red must saturate");
        assert!(green < 16, "BT.709 red must stay near zero green");
        assert!(blue < 16, "BT.709 red must stay near zero blue");

        // A warm neutral pins the green coefficient: -0.533 for BT.709,
        // which differs clearly from BT.601's -0.813.
        let mut warm = vec![0u32; 4];
        yuv420_to_xrgb8888_as(
            Yuv420Frame {
                y: &[100u8; 4],
                u: &[128u8; 1],
                v: &[200u8; 1],
                width: 2,
                height: 2,
                y_stride: 2,
                u_stride: 1,
                v_stride: 1,
            },
            &mut warm,
            ColorSpace::Bt709,
        );
        let warm_pixel = warm[0];
        assert_eq!((warm_pixel >> 16) & 0xFF, 227);
        assert_eq!((warm_pixel >> 8) & 0xFF, 60);
        assert_eq!(warm_pixel & 0xFF, 98);
    }

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_bt601_conversion_and_osd_pixels() {
        let mut output = vec![0u32; 4];
        yuv420_to_xrgb8888(
            Yuv420Frame {
                y: &[255u8; 4],
                u: &[128u8; 1],
                v: &[128u8; 1],
                width: 2,
                height: 2,
                y_stride: 2,
                u_stride: 1,
                v_stride: 1,
            },
            &mut output,
        );
        for pixel in &output {
            assert_eq!(*pixel & 0x00FF_FFFF, 0x00FF_FFFF);
        }

        let mut badge = vec![0u32; 640 * 360];
        draw_osd_badge(&mut badge, 640, 360, "alice | 127.0.0.1");
        assert!(badge.contains(&OSD_TEXT_COLOR));
        assert!(badge.contains(&OSD_BORDER_COLOR));
    }

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_corrupt_access_unit_reports_failure_but_empty_input_does_not() -> Result<(), String> {
        let mut renderer = VideoRenderer::new()?;
        assert_ne!(
            renderer.decode_annex_b(&[0xFFu8; 64]),
            DecodeOutcome::Decoded
        );
        assert_eq!(
            renderer.decode_annex_b(&[]),
            DecodeOutcome::AwaitingMoreData
        );
        Ok(())
    }

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_composite_preserves_aspect_ratio_with_letterbox() -> Result<(), String> {
        let mut renderer = VideoRenderer::new()?;
        renderer.frame_w = 1920;
        renderer.frame_h = 1080;
        renderer.frame_xrgb = vec![0x00FF_0000; 1920 * 1080];

        let viewport = fit_viewport(1920, 1080, 800, 600);
        assert_eq!(
            viewport,
            Viewport {
                x: 0,
                y: 75,
                width: 800,
                height: 450
            }
        );

        let mut surface = vec![0u32; 800 * 600];
        renderer.composite_to_surface(&mut surface, 800, 600, None);
        assert_eq!(surface[0], BACKGROUND_COLOR);
        assert_eq!(surface[300 * 800 + 400], 0x00FF_0000);
        Ok(())
    }

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_upscale_blends_neighbouring_source_pixels() -> Result<(), String> {
        let mut renderer = VideoRenderer::new()?;
        renderer.frame_w = 2;
        renderer.frame_h = 1;
        renderer.frame_xrgb = vec![0x00FF_0000, 0x0000_00FF];

        let mut surface = vec![0u32; 4 * 2];
        renderer.composite_to_surface(&mut surface, 4, 2, None);
        let row = &surface[0..4];
        assert_eq!(row[0], 0x00FF_0000);
        let blended = row[1];
        let red = (blended >> 16) & 0xFF;
        let blue = blended & 0xFF;
        assert!(
            red > 100 && red < 200 && blue > 50 && blue < 150,
            "expected a blend of the two source pixels, got {blended:#08x}"
        );
        assert_eq!(row[3], 0x0000_00FF);
        Ok(())
    }

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_matching_surface_size_copies_pixels_unchanged() -> Result<(), String> {
        let mut renderer = VideoRenderer::new()?;
        renderer.frame_w = 2;
        renderer.frame_h = 2;
        renderer.frame_xrgb = vec![0x0011_2233, 0x0044_5566, 0x0077_8899, 0x00AA_BBCC];
        let mut surface = vec![0u32; 4];
        renderer.composite_to_surface(&mut surface, 2, 2, None);
        assert_eq!(surface, renderer.frame_xrgb);
        Ok(())
    }

    // @verifies C015
    #[test]
    #[ignore = "manual performance probe: run with --release --ignored"]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_retina_upscale_stays_within_a_frame_budget() -> Result<(), String> {
        let mut renderer = VideoRenderer::new()?;
        let width = 1920usize;
        let height = 1080usize;
        renderer.frame_w = width;
        renderer.frame_h = height;
        renderer.frame_xrgb = vec![0x0080_8080; width * height];
        let mut surface = vec![0u32; 3456 * 2234];
        let frames = 10;
        let started = std::time::Instant::now();
        for _ in 0..frames {
            renderer.composite_to_surface(&mut surface, 3456, 2234, None);
        }
        let per_frame = started.elapsed() / frames;
        println!("composite 1920x1080 -> 3456x2234: {per_frame:?} per frame");
        assert!(
            per_frame < std::time::Duration::from_millis(16),
            "scaling too slow for 30 fps: {per_frame:?}"
        );
        Ok(())
    }

    // @verifies C015
    #[test]
    #[ignore = "manual performance probe: run with --release --ignored"]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_1080p_decode_and_convert_stays_within_a_frame_budget() -> Result<(), String> {
        let width = 1920usize;
        let height = 1080usize;
        let rgb = vec![128u8; width * height * 3];
        let source = YUVBuffer::from_rgb_source(RgbSliceU8::new(&rgb, (width, height)));
        let mut encoder = Encoder::new().map_err(|error| error.to_string())?;
        let bitstream = encoder
            .encode(&source)
            .map_err(|error| error.to_string())?
            .to_vec();
        let frames = 5;
        let mut elapsed = std::time::Duration::ZERO;
        for _ in 0..frames {
            let mut renderer = VideoRenderer::new()?;
            let started = std::time::Instant::now();
            let outcome = renderer.decode_annex_b_as(&bitstream, 1);
            elapsed += started.elapsed();
            assert_eq!(outcome, DecodeOutcome::Decoded);
        }
        let per_frame = elapsed / frames;
        println!("decode+convert 1920x1080: {per_frame:?} per frame");
        assert!(
            per_frame < std::time::Duration::from_millis(16),
            "decoding too slow for 30 fps: {per_frame:?}"
        );
        Ok(())
    }

    // @verifies C015
    #[test]
    // [::TICKET::] PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key=PX-1 --for-spec --no-implementation-order`.
    fn c015_h264_roundtrip_produces_a_frame() -> Result<(), String> {
        let width = 64usize;
        let height = 64usize;
        let mut rgb = vec![0u8; width * height * 3];
        for pixel in rgb.chunks_exact_mut(3) {
            pixel[0] = 255;
            pixel[1] = 0;
            pixel[2] = 255;
        }
        let source = YUVBuffer::from_rgb_source(RgbSliceU8::new(&rgb, (width, height)));
        let mut encoder = Encoder::new().map_err(|error| error.to_string())?;
        let bitstream = encoder
            .encode(&source)
            .map_err(|error| error.to_string())?
            .to_vec();
        assert!(!bitstream.is_empty());

        let mut renderer = VideoRenderer::new()?;
        assert_eq!(renderer.decode_annex_b(&bitstream), DecodeOutcome::Decoded);
        assert_eq!(renderer.frame_w, width);
        assert_eq!(renderer.frame_h, height);
        let center = renderer.frame_xrgb[(height / 2) * width + width / 2];
        let red = (center >> 16) & 0xFF;
        let blue = center & 0xFF;
        assert!(red > 150 && blue > 150);
        Ok(())
    }
}
