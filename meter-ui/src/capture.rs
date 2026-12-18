//! Capture-only notices and the read-only FAT disk's detail-row rasterizer.
use super::*;
use embedded_graphics::pixelcolor::raw::RawU16;
use firmware_core::screenshot_report::{BAND_BYTES, HEADER_ROWS, ROW_BYTES, ROW_HEIGHT};

pub fn draw_usb_export<D: Target>(target: &mut D, count: usize) {
    if count == 0 {
        notice(target, "USB SCREENSHOTS", "no saved screenshots", CYAN);
    } else {
        let mut detail = *b"000 on the KWS X1 drive";
        detail[0] += (count / 100) as u8;
        detail[1] += (count / 10 % 10) as u8;
        detail[2] += (count % 10) as u8;
        let start = usize::from(count < 100) + usize::from(count < 10);
        let detail = core::str::from_utf8(&detail[start..]).expect("ASCII screenshot count");
        notice(target, "USB SCREENSHOTS", detail, CYAN);
    }
}

pub fn draw_capture_clear<D: Target>(target: &mut D, title: &str, detail: &str) {
    notice(target, title, detail, YELLOW);
}

fn draw_detail_line<D: Target>(
    target: &mut D,
    line: &str,
    baseline: i32,
    heading: bool,
    accent: Rgb565,
) {
    let (x, color) = if heading {
        (LEFT, accent)
    } else {
        (LEFT + 6, WHITE)
    };
    text(
        target,
        &PLAIN,
        line,
        Point::new(x, baseline),
        HorizontalAlignment::Left,
        color,
    );
}

pub fn report_capture_colors(detail: Detail) -> [u16; 3] {
    let (_, accent) = tab_style(Tab::detail(detail), false);
    [BLACK, WHITE, accent].map(|color| RawU16::from(color).into_inner())
}

/// Draw one twelve-pixel-high band with the same font and offsets as the LCD.
pub fn draw_report_capture_row(heading: bool, line: &str, pixels: &mut [u8; BAND_BYTES]) {
    let mut band = DetailBand {
        pixels,
        index: if heading { 2 } else { 1 },
    };
    draw_detail_line(
        &mut band,
        line,
        super::detail::LIST_BASELINE - HEADER_ROWS as i32,
        heading,
        WHITE,
    );
}

struct DetailBand<'a> {
    pixels: &'a mut [u8; BAND_BYTES],
    index: u8,
}

impl OriginDimensions for DetailBand<'_> {
    fn size(&self) -> Size {
        Size::new(WIDTH, ROW_HEIGHT as u32)
    }
}

impl Target for DetailBand<'_> {
    fn snapshot(&mut self) -> Option<&mut firmware_core::snapshot::Snapshot> {
        None
    }
}

impl DrawTarget for DetailBand<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(point, _) in pixels {
            let (x, y) = (point.x as usize, point.y as usize);
            if x < WIDTH as usize && y < ROW_HEIGHT {
                let byte = &mut self.pixels[y * ROW_BYTES + x / 2];
                if x.is_multiple_of(2) {
                    *byte = (*byte & 0xf) | (self.index << 4);
                } else {
                    *byte = (*byte & 0xf0) | self.index;
                }
            }
        }
        Ok(())
    }
}
