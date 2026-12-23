use super::*;

#[test]
fn compact_sizes_hold_only_the_five_keyed_values() {
    let entries: Vec<&str> = COMPACT_SIZES
        .lines()
        .map(str::trim)
        .filter(|line| line.contains("x:Key"))
        .collect();
    assert_eq!(
        entries,
        [
            r#"<x:Double x:Key="ComboBoxMinHeight">24</x:Double>"#,
            r#"<Thickness x:Key="ComboBoxPadding">12,1,0,3</Thickness>"#,
            r#"<x:Double x:Key="TextControlThemeMinHeight">24</x:Double>"#,
            r#"<Thickness x:Key="TextControlThemePadding">2,2,6,1</Thickness>"#,
            r#"<x:Double x:Key="NavigationViewItemOnLeftMinHeight">32</x:Double>"#,
        ]
    );
    // The dictionary applies to every WinUI3 window, so an implicit style would leak into all of them.
    assert_eq!(COMPACT_SIZES.lines().count(), entries.len() + 2);
    for banned in ["<Style", "TargetType", "Source"] {
        assert!(!COMPACT_SIZES.contains(banned), "{banned}");
    }
}
