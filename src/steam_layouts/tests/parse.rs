use super::super::*;

const HEAD: &str = "\"controller_mappings\"\n{\n\t\"version\"\t\t\"3\"\n\t\"title\"\t\t\"Official FOR HONOR\"\n\t\"controller_type\"\t\t\"controller_triton\"\n";

#[test]
fn reads_mapping_fields() {
    assert!(is_mapping(HEAD));
    assert!(!is_mapping("\"ControllerPersonalization\"\n{"));
    assert_eq!(title(HEAD).as_deref(), Some("Official FOR HONOR"));
    assert_eq!(
        field(HEAD, "controller_type").as_deref(),
        Some("controller_triton")
    );
    assert_eq!(field(HEAD, "missing"), None);
}

#[test]
fn localisation_tokens_are_not_titles() {
    let head =
        "\"controller_mappings\"\n{\n\t\"title\"\t\t\"#Library_ControllerSaveDefaultTitle\"\n";
    assert_eq!(title(head), None);
}

#[test]
fn slugs_are_store_safe() {
    assert_eq!(
        slug("steam-443510-controller_triton"),
        "steam-443510-controller-triton"
    );
    assert_eq!(slug("Steam  Default: Desktop!"), "steam-default-desktop");
}

#[test]
fn controller_labels() {
    assert_eq!(controller_label("controller_triton"), "Steam Controller");
    assert_eq!(controller_label("controller_ps5"), "PlayStation 5");
    assert_eq!(controller_label("controller_odd_pad"), "Odd Pad");
}
