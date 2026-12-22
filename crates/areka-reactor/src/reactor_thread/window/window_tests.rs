use windows_reactor::TextBlock;

use super::*;

#[test]
fn the_outermost_part_takes_keys_and_unclaimed_releases() {
    let shown = format!(
        "{:?}",
        whole_window(
            TextBlock::new().text("本文").into(),
            RoutedCallback::new(|_: KeyEventInfo| false)
        )
    );
    assert!(shown.contains("PreviewKeyDown"), "{shown}");
    assert!(shown.contains("PointerReleased"), "{shown}");
}
