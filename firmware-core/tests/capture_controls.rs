//! Capture shortcuts must consume both arrows without starting logging or a trigger.
use firmware_core::buttons::{
    Detail, Input, LEFT, LOG_CHORD, Navigation, POLL_MS, Page, RIGHT, SNAPSHOT_CHORD,
    SettingsFocus, Tab,
};
use firmware_core::settings::{Item, Settings};

fn held(nav: &mut Navigation, mask: u8, millis: u32) -> Input {
    let mut last = None;
    for _ in 0..millis / POLL_MS {
        let (input, command) = nav.update(mask);
        assert!(command.is_none());
        last = Some(input);
    }
    last.unwrap()
}

#[test]
fn one_screen_per_hold_and_no_recording_toggle() {
    for enabled in [true, false] {
        let page = Page::Tabs(Tab::Overview);
        let mut nav = Navigation::new(
            page,
            Settings {
                log_enabled: enabled,
                ..Settings::default()
            },
        );
        nav.enable_screen_capture();
        assert_eq!(held(&mut nav, LOG_CHORD, 490).snapshot, 0);
        let input = held(&mut nav, LOG_CHORD, 10);
        assert_eq!(input.snapshot, 1);
        assert!(!input.full_page);
        for (mask, ms) in [
            (LOG_CHORD, 2500),
            (LEFT, 600),
            (0, 40),
            (SNAPSHOT_CHORD, 600),
            (0, 60),
        ] {
            let input = held(&mut nav, mask, ms);
            assert_eq!(input.snapshot, 1);
            assert_eq!(input.page, page);
            assert_eq!(input.settings.log_enabled, enabled);
            assert_eq!(input.logs_clear, 0);
        }
        assert_eq!(held(&mut nav, LOG_CHORD, 500).snapshot, 2);
    }
}

#[test]
fn only_detail_lists_offer_full_page_and_short_release_is_consumed() {
    for detail in [Detail::Pd, Detail::Charger, Detail::Cable, Detail::System] {
        let page = Page::Tabs(Tab::detail(detail));
        let mut nav = Navigation::new(page, Settings::default());
        nav.enable_screen_capture();
        for (hold, request, full) in [
            (490, 0, false),
            (500, 1, false),
            (1990, 2, false),
            (2000, 3, true),
            (3500, 4, true),
            (600, 5, false),
        ] {
            let before = held(&mut nav, LOG_CHORD, hold);
            if full {
                assert_eq!(before.snapshot, request);
            }
            let released = held(&mut nav, RIGHT, 50);
            assert_eq!(released.snapshot, request);
            assert_eq!(released.full_page, full);
            let input = held(&mut nav, 0, 40);
            assert_eq!(input.page, page);
            assert_eq!(input.snapshot, request);
        }
    }
}

#[test]
fn capture_settings_wrap_without_log_actions() {
    let mut nav = Navigation::new(
        Page::Settings(SettingsFocus::Row(Item::Calibration)),
        Settings::default(),
    );
    nav.enable_screen_capture();
    held(&mut nav, RIGHT, 80);
    assert_eq!(
        held(&mut nav, 0, 80).page,
        Page::Settings(SettingsFocus::Row(Item::Brightness))
    );
    held(&mut nav, LEFT, 80);
    assert_eq!(
        held(&mut nav, 0, 80).page,
        Page::Settings(SettingsFocus::Row(Item::Calibration))
    );
}
