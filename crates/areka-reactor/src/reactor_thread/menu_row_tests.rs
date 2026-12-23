use log_capture_kit::{CapturedEvent, capture};

use super::*;
use crate::api::MenuPicture;

#[test]
fn an_access_key_becomes_a_one_letter_string() {
    assert_eq!(access_key_text(Some('F')).as_deref(), Some("F"));
    assert_eq!(access_key_text(Some('設')).as_deref(), Some("設"));
}

#[test]
fn no_access_key_sets_nothing() {
    assert_eq!(access_key_text(None), None);
}

const GLYPH: MenuIcon = MenuIcon::Glyph("M2,2L14,2L14,14Z");

fn picture() -> MenuPicture {
    MenuPicture {
        dir: "ghost/master".into(),
        file: "icon.png".to_string(),
    }
}

#[test]
fn glyph_xaml_adds_the_fill_rule_and_the_extent_mark() {
    assert_eq!(
        glyph_xaml("M2,2L14,2L14,14Z"),
        "<PathIcon xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" \
         Data=\"F0 M2,2L14,2L14,14Z M16,16L16,16\"/>"
    );
}

#[test]
fn the_check_glyph_is_the_path_of_its_source_picture() {
    let source = include_str!("../../../areka/menu-icons/check.svg");
    assert!(source.contains(&format!(" d=\"{CHECK_GLYPH}\"")));
}

#[test]
fn a_checked_glyph_row_shows_the_check_glyph_and_a_status_instead_of_the_toggle_mark() {
    assert_eq!(
        look(Some(&GLYPH), true),
        Look {
            toggle: false,
            glyph: Some(CHECK_GLYPH),
            picture: None,
            status: Some("オン"),
        }
    );
}

#[test]
fn an_unchecked_glyph_row_shows_its_own_glyph() {
    assert_eq!(
        look(Some(&GLYPH), false),
        Look {
            toggle: false,
            glyph: Some("M2,2L14,2L14,14Z"),
            picture: None,
            status: None,
        }
    );
}

#[test]
fn picture_and_plain_rows_use_the_toggle_mark_only_when_checked_and_keep_their_picture() {
    for picture in [Some(picture()), None] {
        let icon = picture.clone().map(MenuIcon::Picture);
        for checked in [false, true] {
            assert_eq!(
                look(icon.as_ref(), checked),
                Look {
                    toggle: checked,
                    glyph: None,
                    picture: picture.as_ref(),
                    status: None,
                },
                "{icon:?} checked={checked}"
            );
        }
    }
}

#[test]
fn only_a_disabled_row_fades_its_picture() {
    assert_eq!(picture_opacity(true), None);
    assert_eq!(picture_opacity(false), Some(0.36));
}

#[test]
fn a_picture_element_that_cannot_be_created_is_recorded_and_waits_for_nothing() {
    let mut waiting = Vec::new();
    // The test thread runs no XAML, so ImageIcon::new always fails here.
    let ((), events) = capture(|| {
        put_picture(
            "設定…",
            &picture(),
            true,
            |_| panic!("no element exists to attach"),
            &mut waiting,
        )
    });
    assert_warned(&events, "menu_icon_failed", "ImageIcon::new: ");
    assert!(waiting.is_empty());
}

#[test]
fn a_glyph_that_cannot_be_created_is_recorded_with_its_row() {
    // The test thread runs no XAML, so XamlReader::Load always fails here.
    let ((), events) = capture(|| {
        put_glyph("設定…", CHECK_GLYPH, |_| {
            panic!("no glyph exists to attach")
        })
    });
    assert_warned(&events, "menu_icon_failed", "XamlReader::Load: ");
}

#[test]
fn a_status_that_cannot_be_set_is_recorded_with_its_row() {
    let refused = windows_core::Error::from_hresult(windows_core::HRESULT(0x8000_4005_u32 as i32));
    let ((), events) = capture(|| {
        warn_failed(
            "menu_item_status_failed",
            "設定…",
            Err(call("SetItemStatus")(refused)),
        )
    });
    assert_warned(&events, "menu_item_status_failed", "SetItemStatus: ");
    let ((), events) = capture(|| warn_failed("menu_item_status_failed", "設定…", Ok(())));
    assert!(events.is_empty());
}

fn assert_warned(events: &[CapturedEvent], event: &str, detail: &str) {
    let warned: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .collect();
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0].field_str("event"), Some(event));
    assert_eq!(warned[0].field_str("label"), Some("設定…"));
    assert!(
        warned[0]
            .field("detail")
            .is_some_and(|d| d.starts_with(detail))
    );
}

#[test]
fn the_picture_side_follows_the_dpi() {
    assert_eq!(
        [96, 120, 144, 168, 192].map(picture_side),
        [16, 20, 24, 28, 32]
    );
}
