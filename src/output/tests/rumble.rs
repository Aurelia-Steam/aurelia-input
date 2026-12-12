use super::super::*;

#[test]
fn play_scales_and_keeps_length() {
    let mut fx = RumbleEffects::default();
    fx.upload(3, u16::MAX, 0, 250);
    let r = fx.play(3, 1).unwrap();
    assert_eq!((r.low, r.high, r.ms), (1.0, 0.0, 250));
}

#[test]
fn zero_length_plays_until_stopped() {
    let mut fx = RumbleEffects::default();
    fx.upload(0, 100, 100, 0);
    assert_eq!(fx.play(0, 1).unwrap().ms, u32::MAX);
    assert_eq!(fx.play(0, 0), Some(Rumble::STOP));
}

#[test]
fn unknown_or_erased_effects_do_nothing() {
    let mut fx = RumbleEffects::default();
    assert_eq!(fx.play(1, 1), None);
    fx.upload(1, 1, 1, 1);
    fx.erase(1);
    assert_eq!(fx.play(1, 1), None);
}
