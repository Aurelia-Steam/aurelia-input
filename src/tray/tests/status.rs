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
fn popup_names_mode_and_hint() {
    let (title, body) = popup_text(Mode::Desktop);
    assert_eq!(title, "Desktop mode");
    assert!(body.starts_with("Controller drives mouse"));
    assert!(body.ends_with(SWITCH_HINT));
}
