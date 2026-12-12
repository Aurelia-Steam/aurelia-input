use super::super::*;

#[test]
fn command_and_script_reports() {
    assert_eq!(command_report(3, 2, -6), [0x82, 3, 2, 0xfa]);
    assert_eq!(script_report(1, 7, 0), [0x85, 1, 7, 0]);
}

#[test]
fn led_brightness_settings_report() {
    let r = settings_report(&[(SETTING_LED_USER_BRIGHTNESS, 70)]);
    assert_eq!(r.len(), 64);
    assert_eq!(&r[..6], &[1, 0x87, 3, 45, 70, 0]);
    assert!(r[6..].iter().all(|&b| b == 0));
}

#[test]
fn settings_report_caps_at_twenty() {
    let many: Vec<(u8, u16)> = (0..30).map(|n| (n, 0x0102)).collect();
    let r = settings_report(&many);
    assert_eq!(r[2], 60);
    assert_eq!(&r[60..63], &[19, 2, 1]);
    assert_eq!(r[63], 0);
}
