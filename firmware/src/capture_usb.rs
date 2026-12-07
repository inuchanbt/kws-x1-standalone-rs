//! USB descriptors of the existing screenshot export.
pub use firmware_core::screenshot_disk::{BLOCK_BYTES, BLOCKS, Disk};
use usb_device::prelude::*;
pub const INQUIRY: &[u8; 28] = b"KWS X1  SCREEN CAPTURE  1.00";
pub const SERIAL: &[u8; 3] = b"X1C";
pub fn strings() -> StringDescriptors<'static> {
    StringDescriptors::default()
        .manufacturer("usb.pd.epr.240w@gmail.com")
        .product("KWS-X1 Screenshot")
}
const fn usb_id(hex: &str) -> u16 {
    assert!(hex.len() == 4, "USB IDs must be four hex digits");
    let mut id = 0;
    let mut i = 0;
    while i < 4 {
        let digit = match hex.as_bytes()[i] {
            c @ b'0'..=b'9' => c - b'0',
            c @ b'a'..=b'f' => c - b'a' + 10,
            c @ b'A'..=b'F' => c - b'A' + 10,
            _ => panic!("USB IDs must be four hex digits"),
        };
        id = (id << 4) | digit as u16;
        i += 1;
    }
    assert!(id != 0, "USB IDs must be nonzero");
    id
}

pub const USB_ID: UsbVidPid = match (option_env!("KWS_X1_USB_VID"), option_env!("KWS_X1_USB_PID")) {
    (Some(vid), Some(pid)) => UsbVidPid(usb_id(vid), usb_id(pid)),
    // Objective Development's shared Mass Storage ID. Export uses only the
    // OS class driver; its rules permit omitting a serial in this case.
    // See docs/USB-IDENTITY.md for the shared-ID terms.
    (None, None) => UsbVidPid(0x16c0, 0x27df),
    _ => panic!("Set both KWS_X1_USB_VID and KWS_X1_USB_PID"),
};
