//! 差し替えの走りの、画面に触れない読みと検体の決定論テスト。

use areka_emo_atlas::{ElementDecoder, WicDecoderArm};
use image::Rgb;
use temp_path_kit::TempPath;

use super::*;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};

const CELL: u32 = 88;

/// 灰色の升に、`area` だけを `color` で塗った写し。
fn cell(color: [u8; 3], area: [u32; 4]) -> RgbImage {
    RgbImage::from_fn(CELL, CELL, |x, y| {
        let inside = x >= area[0] && x < area[2] && y >= area[1] && y < area[3];
        Rgb(if inside { color } else { [40, 40, 40] })
    })
}

#[test]
fn a_picture_is_judged_by_its_color_its_size_and_its_middle() {
    let centre = Some([88, 88]);
    let square = cell(MAGENTA, [28, 28, 60, 60]);
    assert_eq!(picture_fault(&square, MAGENTA, (32, 32), centre), None);
    assert_eq!(
        picture_fault(&square, GREEN, (32, 32), centre).as_deref(),
        Some("color_not_found")
    );
    assert!(picture_fault(&square, MAGENTA, (32, 16), centre).is_some());

    let wide = cell(CYAN, [28, 36, 60, 52]);
    assert_eq!(picture_fault(&wide, CYAN, (32, 16), centre), None);
    let at_the_top = cell(CYAN, [28, 28, 60, 44]);
    assert!(
        picture_fault(&at_the_top, CYAN, (32, 16), centre).is_some_and(|f| f.starts_with("centre"))
    );

    let mut holed = square.clone();
    for (x, y) in (30..58).flat_map(|x| (30..50).map(move |y| (x, y))) {
        holed.put_pixel(x, y, Rgb([40, 40, 40]));
    }
    assert!(
        picture_fault(&holed, MAGENTA, (32, 32), centre).is_some_and(|f| f.starts_with("filled"))
    );
}

/// 実機でエクスプローラーが出したツールチップの窓の形。
fn explorer_tooltip(text: &str) -> Popup {
    Popup {
        class: POPUP_CLASS.to_owned(),
        shell: true,
        parts: [
            (50033, "PopupHost"),
            (50032, "ポップアップ"),
            (TOOLTIP_PART, text),
            (50020, text),
        ]
        .map(|(kind, name)| (kind, name.to_owned()))
        .into(),
    }
}

/// 走りの間に出た、ほかのアプリのバルーンの窓の形。
fn foreign_balloon() -> Popup {
    Popup {
        class: "Tmessageform".to_owned(),
        shell: false,
        parts: vec![
            (50033, "ぱすた/Balloon".to_owned()),
            (50033, "ぱすた".to_owned()),
        ],
    }
}

#[test]
fn a_tip_is_judged_only_by_the_tooltip_that_explorer_shows() {
    let want = "知らせが 1 件 & 未読";
    let with_foreign = [explorer_tooltip(want), foreign_balloon()];
    assert_eq!(tip_answer(&with_foreign, want), "met");
    assert_eq!(
        tip_answer(&[explorer_tooltip("四角の PNG")], want),
        "not_met"
    );
    assert_eq!(
        tip_answer(
            &[explorer_tooltip("areka/えも？？ 知らせが 1 件 & 未読")],
            want
        ),
        "not_met"
    );
}

#[test]
fn a_tip_without_explorers_tooltip_is_unmeasured() {
    let want = "知らせが 1 件 & 未読";
    // The accessible name of the icon held the wanted text here, but no tooltip was shown.
    assert_eq!(tip_answer(&[], want), "unmeasured(no_tooltip)");
    assert_eq!(
        tip_answer(&[foreign_balloon()], want),
        "unmeasured(no_tooltip)"
    );

    let mut of_another_app = explorer_tooltip(want);
    of_another_app.shell = false;
    assert_eq!(
        tip_answer(&[of_another_app], want),
        "unmeasured(no_tooltip)"
    );

    let mut without_the_part = explorer_tooltip(want);
    without_the_part
        .parts
        .retain(|(kind, _)| *kind != TOOLTIP_PART);
    assert_eq!(
        tip_answer(&[without_the_part], want),
        "unmeasured(no_tooltip)"
    );
}

#[test]
fn a_long_tip_keeps_126_letters_and_ends_with_an_ellipsis() {
    assert_eq!(shown_tip(&"a".repeat(127)), "a".repeat(127));
    assert_eq!(shown_tip(&"a".repeat(128)), format!("{}…", "a".repeat(126)));
}

#[test]
fn the_sample_pictures_read_as_the_run_expects() {
    // SAFETY: このテストのスレッドの COM の初期化。既に初期化済みでも読めるので結果は捨てる。
    let _ = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) };
    let dir = TempPath::under_target("tray-script-pictures");
    write_pictures(dir.path());
    let arm = WicDecoderArm::new().unwrap();
    let size = |name: &str| {
        let image = arm.decode(&dir.child(name)).unwrap();
        (image.width, image.height)
    };
    assert_eq!(size(SQUARE), (64, 64));
    assert_eq!(size(WIDE), (96, 48));
    assert!(arm.decode(&dir.child(BROKEN)).is_err());

    let moving = dir.child(MOVING);
    let info = arm.probe_animation(&moving).expect("WebP が動かない");
    assert_eq!(info.frame_count, 2);
    let first = arm.decode_first_frame(&moving, info).unwrap();
    assert_eq!(&first.bgra[..4], &bgra(BLUE));
}
