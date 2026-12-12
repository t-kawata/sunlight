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

pub struct VideoRenderer {
    decoder: Decoder,
    pub frame_xrgb: Vec<u32>,
    pub frame_w: usize,
    pub frame_h: usize,
    pub decoded_frames: u64,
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
        })
    }

    pub fn decode_annex_b(&mut self, nal_bytes: &[u8]) -> bool {
        self.decode_annex_b_as(nal_bytes, 0)
    }

    /// Decodes one access unit and converts it with the matrix the host
    /// declared for that frame.
    pub fn decode_annex_b_as(&mut self, nal_bytes: &[u8], color_space_byte: u8) -> bool {
        let Ok(Some(yuv)) = self.decoder.decode(nal_bytes) else {
            return false;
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
        true
    }

    pub fn composite_to_surface(
        &self,
        destination: &mut [u32],
        destination_width: usize,
        destination_height: usize,
        osd_text: Option<&str>,
    ) {
        if destination_width == 0 || destination_height == 0 {
            return;
        }
        if self.frame_w > 0 && self.frame_h > 0 && !self.frame_xrgb.is_empty() {
            for y in 0..destination_height {
                let source_y = (y * self.frame_h) / destination_height;
                let source_row = source_y * self.frame_w;
                let destination_row = y * destination_width;
                for x in 0..destination_width {
                    let source_x = (x * self.frame_w) / destination_width;
                    destination[destination_row + x] = self.frame_xrgb[source_row + source_x];
                }
            }
        } else {
            destination.fill(BACKGROUND_COLOR);
        }

        if let Some(text) = osd_text {
            draw_osd_badge(destination, destination_width, destination_height, text);
        }
    }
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
            // BT.709 limited-range coefficients (8-bit fixed point, >>8 rounding).
            // BT.601 uses 298/409/-100/-208/-516; BT.709 uses 298/459/-55/-187/-499.
            let (r_coeff, g_u_coeff, g_v_coeff, b_coeff) = match color_space {
                ColorSpace::Bt601 => (409, -100, -208, 516),
                ColorSpace::Bt709 => (459, -55, -187, 499),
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
        assert_eq!((red, green, blue), (255, 0, 0));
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
        assert!(renderer.decode_annex_b(&bitstream));
        assert_eq!(renderer.frame_w, width);
        assert_eq!(renderer.frame_h, height);
        let center = renderer.frame_xrgb[(height / 2) * width + width / 2];
        let red = (center >> 16) & 0xFF;
        let blue = center & 0xFF;
        assert!(red > 150 && blue > 150);
        Ok(())
    }
}
