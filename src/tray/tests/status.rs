use super::super::*;

#[test]
fn status_names_controllers() {
    assert_eq!(controller_status(&[]), "No controller connected");
    let one = vec!["Steam Controller".to_string()];
    assert_eq!(controller_status(&one), "Steam Controller");
    let two = vec!["A".to_string(), "B".to_string()];
    assert_eq!(controller_status(&two), "2 controllers: A, B");
}

#[test]
fn popup_is_mode_title_only() {
    assert_eq!(popup_text(Mode::Desktop), "Desktop mode");
    assert_eq!(popup_text(Mode::Gamepad), "Gamepad mode");
}

#[test]
fn argb_reorders_and_flips_rows() {
    // 1x2 image: red over blue.
    let rgba = [255, 0, 0, 255, 0, 0, 255, 128];
    assert_eq!(
        rgba_to_argb(&rgba, 1, false),
        [255, 255, 0, 0, 128, 0, 0, 255]
    );
    assert_eq!(
        rgba_to_argb(&rgba, 1, true),
        [128, 0, 0, 255, 255, 255, 0, 0]
    );
}

#[test]
fn logo_sizes_match_pixmaps() {
    for icon in logo(Mode::Desktop) {
        assert_eq!(icon.data.len(), (icon.width * icon.height * 4) as usize);
    }
    assert_ne!(logo(Mode::Gamepad)[3].data, logo(Mode::Desktop)[3].data);
}
