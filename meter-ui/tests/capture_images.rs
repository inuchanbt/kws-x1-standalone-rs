//! Render representative live pages with the same meter-ui paths as the device.
#![cfg(feature = "screen-capture")]

use embedded_graphics::pixelcolor::{Rgb565, raw::RawU16};
use embedded_graphics::prelude::*;
use firmware_core::{
    buttons::{Detail, Level, Tab},
    panel::{HEIGHT, PIXELS, WIDTH},
    power_history::{History, Sample},
    ripple::{self, Timebase},
    screenshot::{Capture, CapturePage, Encoder, FRAME_BYTES, MAX_RECORD_BYTES, decode},
    screenshot_report::{self, BAND_BYTES, HEADER_RGB_BYTES},
};
use meter_ui::{self as ui, Header};

struct Canvas([u8; FRAME_BYTES]);
impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(WIDTH.into(), HEIGHT.into())
    }
}
impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, color) in pixels {
            let (x, y) = (p.x as usize, p.y as usize);
            if x < WIDTH as usize && y < HEIGHT as usize {
                let at = 2 * (x + WIDTH as usize * y);
                self.0[at..at + 2].copy_from_slice(&RawU16::from(color).into_inner().to_be_bytes());
            }
        }
        Ok(())
    }
}
impl ui::Target for Canvas {
    fn snapshot(&mut self) -> Option<&mut firmware_core::snapshot::Snapshot> {
        None
    }
}
fn draw(tab: Tab, render: impl FnOnce(&mut Canvas, &Header<'_>)) -> Canvas {
    let mut frame = Canvas([0; FRAME_BYTES]);
    let passthrough = tab.available(true);
    let tabs: Vec<_> = tab.group().available(passthrough).collect();
    let header = Header::Tabs {
        current: tabs.iter().position(|t| t.same(tab)).unwrap(),
        tabs: &tabs,
        group: tab.group().position(passthrough),
        level: Level::Tabs,
        passthrough,
    };
    render(&mut frame, &header);
    assert!(frame.0.iter().any(|&v| v != 0));
    frame
}
fn roundtrip(canvas: Canvas, page: CapturePage) {
    let encoder = Encoder::new(&canvas.0).unwrap();
    let (size, raw) = encoder.record_for(page).unwrap();
    let record: Vec<_> = raw.collect();
    assert_eq!(size, record.len());
    assert!(size + firmware_core::capture_boot::HEADER_BYTES <= MAX_RECORD_BYTES);
    assert!(
        decode(&record, &mut [0; PIXELS]).unwrap().eq(canvas
            .0
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_be_bytes))
    );
    println!("Page {} payload {size} bytes", page as u8);
}
#[test]
fn graph_pixels_round_trip() {
    let mut history = History::default();
    for n in 0..=120u32 {
        let ma = 100 + 20 * (n % 21);
        history.sample(
            u64::from(n) * 1000,
            Some(Sample {
                mv: 5000,
                ma: ma as u16,
                mw: 5 * ma,
            }),
        );
    }
    let graph = draw(Tab::Graph, |target, header| {
        ui::draw_graph(
            target,
            header,
            &history,
            Default::default(),
            Default::default(),
            None,
            0,
        );
    });
    roundtrip(graph, CapturePage::Graph);
}
#[test]
fn ripple_pixels_round_trip() {
    let clock = 30_000_000;
    let timebase = Timebase::Us50;
    let window = timebase.sampling(clock).unwrap().window;
    let samples = core::array::from_fn(|n| 2048 + (n % 27) as u16);
    let trace = ripple::analyze(&samples, timebase, window);
    let frame = draw(Tab::Ripple, |target, header| {
        ui::draw_ripple(
            target,
            header,
            &ui::Ripple {
                reading: Some(&trace),
                reference: Some(1500),
                bus: Some(ui::Reading { mv: 5000, ma: 500 }),
                hold: false,
                timebase,
                clock_hz: Some(clock),
                scale: Default::default(),
                focus: None,
            },
        );
    });
    roundtrip(frame, CapturePage::Ripple);
}
#[test]
fn detail_headers_and_final_offscreen_rows() {
    for detail in [Detail::Pd, Detail::Charger, Detail::Cable, Detail::System] {
        let frame = draw(Tab::detail(detail), ui::draw_header);
        let mut sections = [[[b' '; ui::WIDE_COLUMNS]; 8]; 3];
        sections[0][0][..4].copy_from_slice(b"TEST");
        sections[2][7][..3].copy_from_slice(b"END");
        sections[1].fill([b'7'; ui::WIDE_COLUMNS]);
        let mut data = [0; MAX_RECORD_BYTES];
        let size = screenshot_report::encode_report(
            detail,
            frame.0.first_chunk::<HEADER_RGB_BYTES>().unwrap(),
            ui::capture::report_capture_colors(detail),
            sections,
            &mut data,
        )
        .unwrap();
        let Capture::Report(report) = Capture::open(&data[..size]).unwrap() else {
            panic!("expected report")
        };
        assert!(report.height() > HEIGHT as usize);
        assert_eq!(report.row(9), Some((false, "END")));
        let mut row = [0; BAND_BYTES];
        ui::capture::draw_report_capture_row(false, "END", &mut row);
        assert!(row.iter().any(|&v| v != 0));
    }
}
