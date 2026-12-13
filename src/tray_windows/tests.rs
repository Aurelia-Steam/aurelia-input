use super::*;

#[test]
fn bgra_swaps_and_flips_rows() {
    // 1x2 image: red over blue.
    let rgba = [255, 0, 0, 255, 0, 0, 255, 128];
    assert_eq!(
        rgba_to_bgra(&rgba, 1, false),
        [0, 0, 255, 255, 255, 0, 0, 128]
    );
    assert_eq!(
        rgba_to_bgra(&rgba, 1, true),
        [255, 0, 0, 128, 0, 0, 255, 255]
    );
}

#[test]
fn logo_picks_smallest_big_enough() {
    assert_eq!(logo_for(16).0, 22);
    assert_eq!(logo_for(24).0, 32);
    assert_eq!(logo_for(40).0, 48);
    assert_eq!(logo_for(200).0, 64);
    for (size, rgba) in LOGOS {
        assert_eq!(rgba.len(), size * size * 4);
    }
}

#[test]
fn fill_truncates_and_terminates() {
    let mut buf = [1u16; 4];
    fill(&mut buf, "abcdef");
    assert_eq!(buf, [97, 98, 99, 0]);
}
