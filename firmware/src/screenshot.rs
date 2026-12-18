//! Save complete captures in erased sectors. Export reads them as a batch.
//! Only a separately confirmed clear can erase capture-owned sectors.

use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::Timer;
use firmware_core::buttons::Detail;
use firmware_core::screenshot::{
    CAPTURE_SECTORS, CAPTURE_SPARE_SECTORS, CAPTURE_TABLE_LEN, COMPACT_HEADER_BYTES, Capture,
    CapturePage, Encoder, FRAME_BYTES, LEGACY_RECORD_BYTES, MAX_RECORD_BYTES,
};
use firmware_core::screenshot_report::{HEADER_RGB_BYTES, encode_report};

use crate::{
    I2C3, InputPin, Port, button_logic, flash, framebuffer, gpio, ina226,
    panel::{self, Orientation},
    read_meter,
    render::{self, Canvas, Frame},
    ui, usb_export,
};
use embassy_time::Instant;
use firmware_core::capture_boot;
use firmware_core::screenshot_disk::Disk;

const START: usize = firmware_image::CAPTURE_UPPER_END as usize;
const END: usize = 0x6e000;
const LEGACY_BASES: [usize; 2] = [START, START + 3 * flash::SECTOR];
const OWNER: u32 = 0x3243_5358;
const LEGACY_OWNER: u32 = 0x3143_5358;
const OWNER_CHECK: u32 = 0xd9a2_651e;
const COMMITTED: u32 = 0x4d4f_4358;
const META_BYTES: usize = 5 * 4;
/// Each append reserves a length word, then the sequence, complement and commit.
const APPEND_META: usize = 4 * 4;
const WRITE_WORDS: usize = 8;
const _: () = assert!(START + CAPTURE_SECTORS * flash::SECTOR == END);
const _: () = assert!(MAX_RECORD_BYTES + META_BYTES == flash::SECTOR);
const _: () = assert!(LEGACY_RECORD_BYTES + META_BYTES <= 3 * flash::SECTOR);
const _: () = assert!(HEADER_RGB_BYTES + MAX_RECORD_BYTES <= FRAME_BYTES);

// Allocate lazily on the first successful save. Export-only boots never write.
static BOOT_GROUP: AtomicU32 = AtomicU32::new(0);
static READY: Signal<CriticalSectionRawMutex, Pending> = Signal::new();
static STATE: AtomicU8 = AtomicU8::new(0);

enum Pending {
    Screen(CapturePage),
    Report(usize),
}

#[derive(Clone, Copy, Eq, PartialEq)]
#[repr(u8)]
enum Status {
    Idle,
    Saving,
    Saved,
    Failed,
    Full,
    Unavailable,
    TooLarge,
    ReportSaved,
}

fn status() -> Status {
    match STATE.load(Ordering::Relaxed) {
        1 => Status::Saving,
        2 => Status::Saved,
        3 => Status::Failed,
        4 => Status::Full,
        5 => Status::Unavailable,
        6 => Status::TooLarge,
        7 => Status::ReportSaved,
        _ => Status::Idle,
    }
}

/// # Safety
/// The display owner must yield the idle framebuffer until the save task
/// leaves `Saving`.
unsafe fn capture_screen(frame_shown: Option<CapturePage>) {
    if status() == Status::Saving {
        return;
    }
    if let Some(page) = frame_shown {
        STATE.store(Status::Saving as u8, Ordering::Relaxed);
        READY.signal(Pending::Screen(page));
    } else {
        STATE.store(Status::Failed as u8, Ordering::Relaxed);
    }
}

/// Use the idle framebuffer below the header as the report staging area.
fn stage_report<const WIDTH: usize>(
    frame: &mut Frame,
    detail: Detail,
    sections: &mut dyn Iterator<Item = [[u8; WIDTH]; 8]>,
) -> Option<usize> {
    // SAFETY: Frame contains initialized u16 pixels in wire byte order, and
    // the whole buffer is uniquely borrowed. The two slices do not overlap.
    let frame = unsafe { &mut *frame.as_mut_ptr().cast::<[u8; FRAME_BYTES]>() };
    let (header, staging) = frame.split_at_mut(HEADER_RGB_BYTES);
    encode_report(
        detail,
        header.first_chunk().unwrap(),
        ui::capture::report_capture_colors(detail),
        sections,
        staging.first_chunk_mut().unwrap(),
    )
}

/// # Safety
/// The display owner has finished staging, invalidated the displayed frame,
/// and will yield the idle buffer to the save task until `Saving` ends.
unsafe fn capture_report(result: Result<usize, Status>) {
    match result {
        Ok(size) => {
            STATE.store(Status::Saving as u8, Ordering::Relaxed);
            READY.signal(Pending::Report(size));
        }
        Err(status) => STATE.store(status as u8, Ordering::Relaxed),
    }
}

#[derive(Clone, Copy)]
enum Slot {
    Legacy(usize),
    Compact(usize),
}

impl Slot {
    fn base(self) -> usize {
        match self {
            Self::Legacy(base) | Self::Compact(base) => base,
        }
    }

    fn size(self) -> usize {
        match self {
            Self::Legacy(_) => 3 * flash::SECTOR,
            Self::Compact(_) => flash::SECTOR,
        }
    }

    fn meta(self) -> usize {
        self.base() + self.size() - META_BYTES
    }

    fn owned(self) -> bool {
        let tag = match self {
            Self::Legacy(_) => LEGACY_OWNER,
            Self::Compact(_) => OWNER,
        };
        flash::read(self.meta()) == tag && flash::read(self.meta() + 4) == OWNER_CHECK
    }

    /// # Safety
    /// Keep the sector immutable while any record passed to `visit` is live.
    /// Return the first unused append address, if the framing can be trusted.
    // Share the parser across counting, exporting and saving instead of
    // instantiating it separately for each callback and table shape.
    #[inline(never)]
    unsafe fn scan(self, visit: &mut dyn FnMut(u32, u32, Capture<'static>)) -> Option<usize> {
        if !self.owned() {
            return None;
        }
        let seq = committed_sequence(self.meta() + 8)?;
        let size = match self {
            Self::Legacy(_) => LEGACY_RECORD_BYTES,
            Self::Compact(base) => {
                capture_boot::record_len(unsafe { record_bytes(base, capture_boot::PREFIX_BYTES) })?
            }
        };
        if let Some((group, record)) =
            capture_boot::open(unsafe { record_bytes(self.base(), size) })
        {
            visit(seq, group, record);
        }
        let Self::Compact(base) = self else {
            return None;
        };

        // The original first record and end-of-sector ownership stay in place.
        // Appends grow into the erased space between them.
        let mut next = base + size.next_multiple_of(4);
        while next + APPEND_META <= self.meta() {
            let word = flash::read(next);
            if word == flash::BLANK {
                return Some(next);
            }
            let length = word as u16;
            let size = usize::from(length);
            let data = next + APPEND_META;
            let end = data + size.next_multiple_of(4);
            if (word >> 16) as u16 != !length || size < COMPACT_HEADER_BYTES || end > self.meta() {
                // A torn reservation cannot tell us where the next entry starts.
                return None;
            }
            if let Some(seq) = committed_sequence(next + 4) {
                let bytes = unsafe { record_bytes(data, size) };
                if capture_boot::record_len(bytes) == Some(size)
                    && let Some((group, record)) = capture_boot::open(bytes)
                {
                    visit(seq, group, record);
                }
            }
            // A fully reserved but uncommitted entry can be skipped.
            next = end;
        }
        None
    }
}

fn committed_sequence(address: usize) -> Option<u32> {
    let seq = flash::read(address);
    (flash::read(address + 4) == !seq && flash::read(address + 8) == COMMITTED).then_some(seq)
}

/// # Safety
/// The range is in on-chip flash and immutable for the borrow's lifetime.
unsafe fn record_bytes(address: usize, size: usize) -> &'static [u8] {
    unsafe { core::slice::from_raw_parts(address as *const u8, size) }
}

fn reserved() -> impl Iterator<Item = usize> {
    (START..END).step_by(flash::SECTOR)
}

fn legacy_slot(base: usize) -> Slot {
    Slot::Legacy(LEGACY_BASES[usize::from(base >= LEGACY_BASES[1])])
}

fn spare_settings() -> impl Iterator<Item = usize> + Clone {
    flash::SECTORS
        .into_iter()
        .filter(|base| !flash::ENERGY_SECTORS.contains(base))
}

fn slots() -> impl Iterator<Item = Slot> {
    LEGACY_BASES
        .into_iter()
        .map(Slot::Legacy)
        .chain(reserved().chain(spare_settings()).map(Slot::Compact))
}

fn blank_slot() -> Option<usize> {
    // An owned legacy slot may have blank sectors after an interrupted save.
    // Keep its whole range reserved until the user clears it.
    if let Some(base) = reserved().find(|&base| !legacy_slot(base).owned() && flash::blank(base)) {
        return Some(base);
    }
    // Borrow at most two spare sectors and always leave a blank one for a
    // future settings/log allocation. The dedicated energy pair is excluded.
    let spares = spare_settings();
    if spares
        .clone()
        .filter(|&base| Slot::Compact(base).owned())
        .count()
        >= CAPTURE_SPARE_SECTORS
    {
        return None;
    }
    let mut blank = spares.filter(|&base| flash::blank(base));
    let base = blank.next()?;
    blank.next().map(|_| base)
}

/// # Safety
/// Export boot never starts the measurement or capture tasks. Keep these
/// sectors immutable while the records are in use.
unsafe fn export_count() -> usize {
    let mut count = 0;
    for slot in slots() {
        // SAFETY: no other tasks can modify these sectors in export boot.
        unsafe { slot.scan(&mut |_, _, _| count += 1) };
    }
    count
}

/// # Safety
/// Export boot never starts the measurement or capture tasks. Keep these
/// sectors immutable while the records are in use.
unsafe fn export_records() -> (
    [Option<Capture<'static>>; CAPTURE_TABLE_LEN],
    [u32; CAPTURE_TABLE_LEN],
) {
    let mut captures = [(0u32, 0u32, None); CAPTURE_TABLE_LEN];
    let mut len = 0;
    for slot in slots() {
        // SAFETY: no other tasks can modify these sectors in export boot.
        unsafe {
            slot.scan(&mut |seq, group, record| {
                if let Some(entry) = captures.get_mut(len) {
                    *entry = (seq, group, Some(record));
                    len += 1;
                }
            });
        }
    }
    // The live sequences span at most a few captures, including across wrap.
    let anchor = captures[0].0;
    // The table is bounded by CAPTURE_TABLE_LEN. Share a small insertion sort instead
    // of instantiating a generic unstable sort for the larger tagged entries.
    for i in 1..len {
        let mut j = i;
        while j > 0
            && (captures[j].0.wrapping_sub(anchor) as i32)
                < (captures[j - 1].0.wrapping_sub(anchor) as i32)
        {
            captures.swap(j, j - 1);
            j -= 1;
        }
    }
    (
        captures.map(|(_, _, record)| record),
        captures.map(|(_, group, _)| group),
    )
}

/// # Safety
/// Call only after explicit on-screen confirmation in the isolated clear
/// boot, with no USB/measurement tasks or borrowed flash records.
unsafe fn clear_owned() -> bool {
    for slot in slots().filter(|slot| slot.owned()) {
        // Old records span three sectors. A surviving footer alone cannot
        // authorize erasing two other sectors after a switch to Charging Logs.
        if let Slot::Legacy(_) = slot {
            let mut valid = false;
            // SAFETY: the callback retains no flash references.
            unsafe { slot.scan(&mut |_, _, _| valid = true) };
            if !valid {
                return false;
            }
        }
        for base in (slot.base()..slot.base() + slot.size()).step_by(flash::SECTOR) {
            if !flash::blank(base) && !unsafe { erase_capture_sector(base) } {
                return false;
            }
        }
    }
    true
}

/// # Safety
/// The caller confirmed ownership and user consent. No flash writer or borrowed record is live.
unsafe fn erase_capture_sector(base: usize) -> bool {
    let erase: unsafe extern "C" fn(u32) -> u32 = core::hint::black_box(flash::erase_sector);
    let errors = cortex_m::interrupt::free(|_| unsafe { erase(base as u32) });
    if errors != 0 {
        flash::note_failure(base, errors);
        return false;
    }
    if !flash::blank(base) {
        flash::note_failure(base, flash::VERIFY_FAILED);
        return false;
    }
    true
}

#[embassy_executor::task]
pub async fn save_task() {
    loop {
        let pending = READY.wait().await;
        // Encoder sizing and journal validation are CPU-only work on the
        // thread executor. First let any suspended meter/tilt transfer finish:
        // its 50 ms timeout still advances while this task is computing.
        // Release the bus before computing so the interrupt-driven PD task
        // can continue using it. Other thread tasks cannot start a transfer
        // until this task reaches its next await.
        drop(I2C3.lock().await);
        let fb = crate::framebuffer();
        let result = match pending {
            Pending::Screen(page) => {
                // SAFETY: the display owner yielded the flushed frame.
                let frame = unsafe { &*fb.cast::<[u8; FRAME_BYTES]>() };
                save_screen(frame, page).await
            }
            Pending::Report(size) => {
                // SAFETY: the display owner yielded the staging buffer, and
                // size is the length returned by the bounded report encoder.
                let frame = unsafe { &*fb.cast::<[u8; FRAME_BYTES]>() };
                let record = &frame[HEADER_RGB_BYTES..HEADER_RGB_BYTES + size];
                match save(size, &mut record.iter().copied()).await {
                    Status::Saved => Status::ReportSaved,
                    status => status,
                }
            }
        };
        STATE.store(result as u8, Ordering::Relaxed);
    }
}

async fn save_screen(frame: &[u8; FRAME_BYTES], page: CapturePage) -> Status {
    let Some(encoder) = Encoder::new(frame) else {
        return Status::TooLarge;
    };
    let Some((size, mut bytes)) = encoder.record_for(page) else {
        return Status::TooLarge;
    };
    save(size, &mut bytes).await
}

async fn save(size: usize, bytes: &mut dyn Iterator<Item = u8>) -> Status {
    let size = size + capture_boot::HEADER_BYTES;
    if size > MAX_RECORD_BYTES {
        return Status::TooLarge;
    }
    let mut latest = None;
    let mut latest_group = 0;
    let mut append = None;
    let span = APPEND_META + size.next_multiple_of(4);
    let mut count = 0;
    for slot in slots() {
        // SAFETY: only this task writes to the capture journal. The callback
        // keeps sequence numbers only, so all record borrows end before writing.
        let next = unsafe {
            slot.scan(&mut |seq, group, _| {
                count += 1;
                latest_group = latest_group.max(group);
                if latest.is_none_or(|old| (seq.wrapping_sub(old) as i32) > 0) {
                    latest = Some(seq);
                }
            })
        };
        if append.is_none()
            && let Some(next) = next
            && next + span <= slot.meta()
            && (next..next + span)
                .step_by(4)
                .all(|at| flash::read(at) == flash::BLANK)
        {
            append = Some((slot.base(), next));
        }
    }
    // Never commit an image the bounded export table could not represent.
    if count >= CAPTURE_TABLE_LEN {
        return Status::Full;
    }
    let cached = BOOT_GROUP.load(Ordering::Relaxed);
    let group = if cached == 0 {
        latest_group + 1
    } else {
        cached
    };
    let Some(header) = capture_boot::header(group) else {
        return Status::Unavailable;
    };
    let mut bytes = header.into_iter().chain(bytes);
    let seq = latest.map_or(0, |seq| seq.wrapping_add(1));

    let (base, data, commit) = if let Some((base, next)) = append {
        let length = size as u16;
        let reservation = u32::from(length) | (u32::from(!length) << 16);
        if !write(base, next, &[reservation, seq, !seq]).await {
            return Status::Failed;
        }
        (base, next + APPEND_META, next + APPEND_META - 4)
    } else {
        let Some(base) = blank_slot() else {
            return if slots().any(Slot::owned) {
                Status::Full
            } else {
                Status::Unavailable
            };
        };
        let meta = Slot::Compact(base).meta();
        let _bus = I2C3.lock().await;
        // A settings or diagnostic write may have claimed a spare after we
        // chose it. Verify and claim in one critical section.
        if !cortex_m::interrupt::free(|_| {
            flash::blank(base)
                && (base < END
                    || spare_settings().any(|other| other != base && flash::blank(other)))
                && flash::program_blank(base, meta, &[OWNER, OWNER_CHECK, seq, !seq])
        }) {
            return Status::Failed;
        }
        (base, base, meta + META_BYTES - 4)
    };

    for offset in (0..size).step_by(4 * WRITE_WORDS) {
        {
            // Lazy compression also runs while producing each write batch.
            // Drain in-flight I2C before that work, then keep the short batch
            // and its flash programming in the same bus lease.
            let _bus = I2C3.lock().await;
            let count = (size - offset).div_ceil(4).min(WRITE_WORDS);
            let mut words = [flash::BLANK; WRITE_WORDS];
            for word in &mut words[..count] {
                *word = u32::from_le_bytes(core::array::from_fn(|_| bytes.next().unwrap_or(0xff)));
            }
            if !flash::program_blank(base, data + offset, &words[..count]) {
                return Status::Failed;
            }
        }
        Timer::after_millis(1).await;
    }
    if write(base, commit, &[COMMITTED]).await {
        BOOT_GROUP.store(group, Ordering::Relaxed);
        Status::Saved
    } else {
        Status::Failed
    }
}

async fn write(base: usize, address: usize, words: &[u32]) -> bool {
    let _bus = I2C3.lock().await;
    flash::program_blank(base, address, words)
}

/// Only the meter task touches this state. A displayed frame becomes a
/// capture source after panel DMA has completed successfully.
#[derive(Default)]
pub struct Display {
    shown: Option<CapturePage>,
    notice: Option<(Status, Instant)>,
    report: Option<Result<usize, Status>>,
    full_page: bool,
}

impl Display {
    pub fn request(&mut self, full_page: bool) {
        if status() == Status::Saving {
            return;
        }
        self.notice = None;
        if full_page {
            self.full_page = true;
        } else {
            // SAFETY: the previous panel flush has returned. The meter task
            // checks can_draw() before it acquires the frame again.
            unsafe { capture_screen(self.shown) };
        }
    }

    pub fn can_draw(&self) -> bool {
        status() != Status::Saving
    }

    pub fn refresh(&mut self, now: Instant) -> bool {
        let result = status();
        if self.full_page || result == Status::Saving || result == Status::Idle {
            return false;
        }
        if self.notice.is_none_or(|(previous, _)| previous != result) {
            self.notice = Some((result, now));
            return true;
        }
        if let Some((_, start)) = self.notice
            && start != Instant::MIN
            && now.duration_since(start).as_secs() >= 2
        {
            self.notice = Some((result, Instant::MIN));
            return true;
        }
        false
    }

    pub async fn prepare(&mut self) {
        if self.full_page {
            // Finish suspended thread-mode I2C traffic before staging rows.
            drop(I2C3.lock().await);
        }
    }

    pub fn full_page(&self) -> bool {
        self.full_page
    }

    pub fn stage<const WIDTH: usize>(
        &mut self,
        canvas: &mut Canvas<'_>,
        header: &ui::Header<'_>,
        detail: Detail,
        sections: &mut dyn Iterator<Item = [[u8; WIDTH]; 8]>,
        version: u32,
    ) {
        ui::draw_header(canvas, header);
        let size = stage_report(canvas.0, detail, sections);
        self.report = Some(
            if detail == Detail::Cable
                && version != crate::CABLE_SVID_VERSION.load(Ordering::Relaxed)
            {
                Err(Status::Failed)
            } else {
                size.ok_or(Status::TooLarge)
            },
        );
    }

    pub fn staged(&mut self) -> bool {
        if !core::mem::take(&mut self.full_page) {
            return false;
        }
        self.shown = None;
        // SAFETY: draw_view has returned and the framebuffer is idle.
        // Even if the detail page changed, do not commit stale bytes.
        unsafe { capture_report(self.report.take().unwrap_or(Err(Status::Failed))) };
        true
    }

    pub fn toast(&self, frame: &mut Frame) {
        if let Some((result, start)) = self.notice
            && start != Instant::MIN
        {
            let message = match result {
                Status::Saved => "CAPTURE SAVED",
                Status::ReportSaved => "FULL PAGE BMP SAVED",
                Status::Failed => "CAPTURE FAILED",
                Status::Full => "CAPTURE FULL - COPY/CLEAR",
                Status::Unavailable => "CAPTURE NO SPACE",
                Status::TooLarge => "CAPTURE TOO LARGE",
                Status::Idle | Status::Saving => return,
            };
            ui::logger::draw_toast(&mut Canvas(frame, None), message);
        }
    }

    pub fn flushed(&mut self, success: bool, page: firmware_core::buttons::Page) {
        self.shown = success.then(|| CapturePage::from_page(page));
    }
}

async fn export_allowed() -> bool {
    let voltage = read_meter(ina226::BUS_VOLTAGE).await;
    gpio::read_port(Port::C) & (1 << crate::MODE_SLIDER_PIN) != 0
        && voltage
            .map(ina226::bus_millivolts)
            .is_some_and(|mv| (4400..=5500).contains(&mv))
}

/// Export and clear run without USB/PD/measurement tasks. This path can
/// execute even if upper flash is invalid and must stay entirely in main.
pub async fn export_boot(inputs: &[InputPin; 4], clear: bool, hclk: u32, panel_ready: bool) {
    let allowed = export_allowed().await;
    if allowed && clear {
        if panel_ready {
            clear_screenshots(inputs).await;
        }
        return;
    }
    if panel_ready {
        let fb = framebuffer();
        // SAFETY: exclusive display ownership until the flush returns.
        let frame = unsafe { &mut *fb.cast::<Frame>() };
        render::clear(frame);
        let canvas = &mut Canvas(frame, None);
        if allowed {
            ui::capture::draw_usb_export(canvas, unsafe { export_count() });
        } else {
            ui::capture::draw_capture_clear(canvas, "USB NEEDS 5V / OFF", "use PC and OFF/PASS");
        }
        unsafe { panel::flush(fb, Orientation::Normal).await };
    }
    if allowed && export_allowed().await {
        // SAFETY: no writers can run, no active panel DMA, and USB has
        // exclusive use of the framebuffer for decompression.
        unsafe {
            let (records, groups) = export_records();
            let disk = Disk::new(
                &records,
                &mut *framebuffer().cast(),
                ui::capture::draw_report_capture_row,
            )
            .with_boot_groups(&groups);
            usb_export::run(hclk, disk);
        }
    }
}
fn button_mask(inputs: &[InputPin; 4]) -> u8 {
    inputs.iter().enumerate().fold(0, |mask, (index, pin)| {
        mask | (u8::from(pin.is_low()) << index)
    })
}

/// The clear boot has exclusive use of the panel and has not started USB or PD.
async fn clear_screenshots(inputs: &[InputPin; 4]) {
    let fb = framebuffer();
    let frame = unsafe { &mut *fb.cast::<Frame>() };
    render::clear(frame);
    ui::capture::draw_capture_clear(
        &mut Canvas(frame, None),
        "ERASE ALL CAPTURES?",
        "Hold OK 2s   BACK cancels",
    );
    if !unsafe { panel::flush(fb, Orientation::Normal).await } {
        return;
    }

    let interval = u64::from(button_logic::POLL_MS);
    while button_mask(inputs) != 0 {
        Timer::after_millis(interval).await;
    }
    let mut held = None;
    let confirm = loop {
        match button_mask(inputs) {
            button_logic::BACK => break false,
            button_logic::OK => {
                if held.get_or_insert_with(Instant::now).elapsed().as_millis() >= 2_000 {
                    break true;
                }
            }
            _ => held = None,
        }
        Timer::after_millis(interval).await;
    };
    let title = if !confirm {
        "CLEAR CANCELLED"
    } else if !export_allowed().await {
        "USB NEEDS 5V / OFF"
    } else if unsafe { clear_owned() } {
        "CAPTURES CLEARED"
    } else {
        "CLEAR FAILED"
    };
    let frame = unsafe { &mut *fb.cast::<Frame>() };
    render::clear(frame);
    ui::capture::draw_capture_clear(&mut Canvas(frame, None), title, "unplug to restart");
    unsafe { panel::flush(fb, Orientation::Normal).await };
}
