//! 写しと記録の判定・押す点・検体の試験（子を起こさない・常時のテストで走る）。

use areka_ghost::catalog::BasewareRoot;
use areka_ghost::catalog_roots::{BasewareRoots, list_ghosts};

use super::*;

const WHITE: [u8; 3] = [250, 250, 250];
const BLACK: [u8; 3] = [27, 27, 27];
const SCALES: [f64; 3] = [1.0, 1.5, 2.0];
const ORIGIN: (i32, i32) = (-300, 40);

/// 1 行だけの写し。`parts` は（左, 上, 右, 下, 色）で、行の左端と絵の上端から測った拡大率 100% の画素。
fn drawn(scale: f64, name: &str, parts: &[(f64, f64, f64, f64, [u8; 3])]) -> (Shot, Row) {
    let px = |v: f64| (v * scale).round() as i32;
    let row = Row {
        name: name.to_owned(),
        status: String::new(),
        enabled: true,
        rect: [
            ORIGIN.0 + px(5.0),
            ORIGIN.1 + px(5.0),
            ORIGIN.0 + px(205.0),
            ORIGIN.1 + px(5.0) + px(27.0),
        ],
    };
    let top = f64::from(row.rect[1] + row.rect[3]) / 2.0 - SIDE / 2.0 * scale;
    let mut img = image::RgbImage::from_pixel(px(210.0) as u32, px(37.0) as u32, image::Rgb(WHITE));
    for &(l, t, r, b, color) in parts {
        for y in (top + t * scale).round() as i32..(top + b * scale).round() as i32 {
            for x in row.rect[0] + px(l)..row.rect[0] + px(r) {
                img.put_pixel(
                    (x - ORIGIN.0) as u32,
                    (y - ORIGIN.1) as u32,
                    image::Rgb(color),
                );
            }
        }
    }
    let shot = Shot {
        img,
        origin: ORIGIN,
        scale,
    };
    (shot, row)
}

fn text(left: f64) -> (f64, f64, f64, f64, [u8; 3]) {
    (left, 2.0, left + 60.0, 14.0, BLACK)
}

fn faded(color: [u8; 3]) -> [u8; 3] {
    [0, 1, 2].map(|c| (f64::from(color[c]) * 0.36 + f64::from(WHITE[c]) * 0.64).round() as u8)
}

fn want(picture: Option<[u8; 3]>, checked: bool, enabled: bool) -> Want {
    Want {
        name: "row".to_owned(),
        picture,
        checked,
        enabled,
    }
}

#[test]
fn a_glyph_row_needs_a_glyph_a_clear_gap_and_a_label() {
    for scale in SCALES {
        let glyph = (13.0, 2.0, 25.0, 14.0, BLACK);
        let (shot, row) = drawn(scale, "row", &[glyph, text(39.0)]);
        assert_eq!(glyph_faults(&shot, &row), Vec::<String>::new(), "{scale}");
        let left = shot.label_left(&row, 38.0).expect("項目名");
        assert_eq!(left, (39.0 * scale).round() as i32, "{scale}");

        let grey = faded(BLACK);
        let (shot, row) = drawn(
            scale,
            "row",
            &[(13.0, 2.0, 25.0, 14.0, grey), (39.0, 2.0, 99.0, 14.0, grey)],
        );
        assert_eq!(
            glyph_faults(&shot, &row),
            Vec::<String>::new(),
            "薄い行 {scale}"
        );

        let (shot, row) = drawn(scale, "row", &[text(39.0)]);
        assert_eq!(glyph_faults(&shot, &row).len(), 1, "図形なし {scale}");
        let (shot, row) = drawn(scale, "row", &[glyph]);
        assert_eq!(glyph_faults(&shot, &row).len(), 1, "項目名なし {scale}");
        // A check mark anywhere in the level moves the glyph and the label by its width.
        let (shot, row) = drawn(scale, "row", &[(41.0, 2.0, 53.0, 14.0, BLACK), text(67.0)]);
        assert_eq!(glyph_faults(&shot, &row).len(), 1, "右へずれた段 {scale}");
        let (shot, row) = drawn(scale, "row", &[glyph, text(30.0)]);
        assert_eq!(
            glyph_faults(&shot, &row).len(),
            1,
            "絵に寄った項目名 {scale}"
        );
    }
}

#[test]
fn only_the_check_glyph_reads_as_a_check() {
    // The two strokes of the check mark, as a run of small squares.
    let stroke = |from: (f64, f64), to: (f64, f64)| {
        (0..=40).map(move |i| {
            let t = f64::from(i) / 40.0;
            let (x, y) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            (11.0 + x - 0.5, y - 0.5, 11.0 + x + 0.5, y + 0.5, BLACK)
        })
    };
    let check: Vec<_> = stroke((2.5, 8.6), (6.3, 12.1))
        .chain(stroke((6.3, 12.1), (13.5, 4.2)))
        .chain([text(39.0)])
        .collect();
    for scale in SCALES {
        let (shot, row) = drawn(scale, "row", &check);
        assert!(shot.shows_check(&row), "{scale}");
        let arrows = [
            (12.0, 4.0, 26.0, 5.0, BLACK),
            (12.0, 11.0, 26.0, 12.0, BLACK),
            text(39.0),
        ];
        let (shot, row) = drawn(scale, "row", &arrows);
        assert!(!shot.shows_check(&row), "左右の矢印 {scale}");
        let (shot, row) = drawn(scale, "row", &[(11.0, 0.0, 27.0, 16.0, BLACK), text(39.0)]);
        assert!(!shot.shows_check(&row), "塗りつぶし {scale}");
        let (shot, row) = drawn(scale, "row", &[text(39.0)]);
        assert!(!shot.shows_check(&row), "図形なし {scale}");
    }
}

#[test]
fn a_picture_row_is_judged_by_color_fading_and_mark() {
    let red = [220, 0, 0];
    let mark = (13.0, 5.0, 24.0, 11.0, BLACK);
    let picture = |color| (39.0, 0.0, 55.0, 16.0, color);
    let faults = |parts: &[_], enabled, want: Want| {
        SCALES.map(|scale| {
            let (shot, mut row) = drawn(scale, "row", parts);
            row.enabled = enabled;
            picture_faults(&shot, &row, &want).len()
        })
    };
    let label = text(67.0);
    let plain = want(Some(red), false, true);
    assert_eq!(faults(&[picture(red), label], true, plain.clone()), [0; 3]);
    assert_eq!(
        faults(
            &[mark, picture(red), label],
            true,
            want(Some(red), true, true)
        ),
        [0; 3],
        "印と絵の両方"
    );
    assert_eq!(
        faults(
            &[picture(faded(red)), label],
            false,
            want(Some(red), false, false)
        ),
        [0; 3],
        "選べない行の薄い絵"
    );
    assert_eq!(
        faults(&[label], true, want(None, false, true)),
        [0; 3],
        "絵なし"
    );

    assert_eq!(
        faults(&[label], true, plain.clone()),
        [1; 3],
        "絵が届かない"
    );
    assert_eq!(
        faults(&[picture([0, 0, 220]), label], true, plain.clone()),
        [1; 3],
        "別の絵"
    );
    assert_eq!(
        faults(&[picture(faded(red)), label], true, plain.clone()),
        [1; 3],
        "選べる行が薄い"
    );
    assert_eq!(
        faults(&[picture(red), label], false, want(Some(red), false, false)),
        [1; 3],
        "選べない行が濃い"
    );
    assert_eq!(
        faults(&[picture(red), label], true, want(None, false, true)),
        [1; 3],
        "無いはずの絵"
    );
    assert_eq!(
        faults(&[picture(red), label], true, want(Some(red), true, true)),
        [1; 3],
        "印が無い"
    );
    assert_eq!(
        faults(&[mark, picture(red), label], true, plain.clone()),
        [1; 3],
        "余計な印"
    );
    assert_eq!(
        faults(&[picture(red), label], false, plain),
        [1; 3],
        "選べるかの違い"
    );
}

#[test]
fn labels_may_differ_by_one_pixel_but_not_move_or_vanish() {
    let level = |lefts: &[Option<i32>]| -> Vec<LabelLeft> {
        lefts.iter().map(|&x| ("row".to_owned(), x)).collect()
    };
    let before = level(&[Some(78), Some(80)]);
    assert!(moved_labels(&before, &level(&[Some(78), Some(81)])).is_empty());
    assert_eq!(
        moved_labels(&before, &level(&[Some(134), Some(136)])).len(),
        2
    );
    assert_eq!(moved_labels(&before, &level(&[Some(78), None])).len(), 1);
    assert_eq!(moved_labels(&before, &level(&[Some(78)])).len(), 1);
    let renamed = vec![("row".to_owned(), Some(78)), ("other".to_owned(), Some(80))];
    assert_eq!(moved_labels(&before, &renamed).len(), 1);
}

fn begun(rows: u64, cached: u64, requested: u64) -> String {
    format!(
        "DEBUG actor{{actor=reactor}}: areka_reactor::reactor_thread::menu_picture: \
         [MenuPictures::begin] menu opens with the pictures read so far {BEGUN} rows={rows} \
         cached={cached} requested={requested}\n"
    )
}

fn unusable(label: &str) -> String {
    format!(
        " WARN x: menu row shown without its picture {UNUSABLE} label=\"{label}\" file=C:\\x reason=bad\n"
    )
}

#[test]
fn the_records_need_one_unusable_picture_and_the_counts_of_three_openings() {
    let good = begun(8, 0, 4) + &unusable(BROKEN) + &begun(8, 6, 4) + &begun(8, 6, 4);
    assert_eq!(record_faults(&good), Vec::<String>::new());

    assert_eq!(record_faults("").len(), 2, "何も出ない走りは通らない");
    let twice = good.clone() + &unusable(BROKEN);
    assert_eq!(record_faults(&twice).len(), 1, "開くたびの記録");
    let other = good.replace(BROKEN, ICO_GHOST);
    assert_eq!(record_faults(&other).len(), 1, "別のゴースト");
    let uncached = good.replace("cached=6", "cached=0");
    assert_eq!(record_faults(&uncached).len(), 1, "控えから入れない");
    for event in NEVER {
        let failed = good.clone() + &format!(" WARN x: y {event} label=\"a\"\n");
        assert_eq!(record_faults(&failed).len(), 1, "{event}");
    }
}

#[test]
fn only_a_single_uncovered_enabled_swap_row_is_pressed() {
    let row = |name: &str, top: i32| Row {
        name: name.to_owned(),
        status: String::new(),
        enabled: true,
        rect: [100, top, 500, top + 54],
    };
    let rows = [row(CALL, 0), row(SWAP, 62), row("終了", 124)];
    assert_eq!(swap_point(&rows, &[]), Some((300, 89)));
    assert_eq!(swap_point(&rows, &[[480, 0, 900, 200]]), Some((300, 89)));
    assert_eq!(swap_point(&rows, &[[250, 0, 900, 200]]), None, "隠れた点");
    assert_eq!(swap_point(&[row("終了", 62)], &[]), None, "行が無い");
    assert_eq!(swap_point(&[row(SWAP, 0), row(SWAP, 62)], &[]), None);
    let disabled = Row {
        enabled: false,
        ..row(SWAP, 62)
    };
    assert_eq!(swap_point(&[disabled], &[]), None);
}

#[test]
fn the_fixture_lists_five_ghosts_and_its_ico_changes_unnoticed() {
    let fixture = Fixture::stage("look-root-unit");
    let roots = BasewareRoots::new(vec![BasewareRoot::new(fixture.root.clone())]);
    let listed = list_ghosts(&roots);
    let labels: Vec<_> = listed.iter().map(|g| g.identity.name.clone()).collect();
    let wants = fixture.wants(GHOSTS, ICO_COLOR);
    let expected: Vec<_> = wants.iter().map(|w| Some(w.name.clone())).collect();
    assert_eq!(labels, expected, "一覧の順と名前");
    let with_icon = listed.iter().filter(|g| g.icon.is_some()).count() as u64;
    assert_eq!((with_icon * 2, with_icon), (8, 4), "絵の行と頼む数");
    let call = fixture.wants(CALL, ICO_COLOR);
    let marked: Vec<_> = call.iter().filter(|w| w.checked || !w.enabled).collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].name, fixture.running);

    let read = || {
        let stamp = fixture.ico.metadata().unwrap();
        let bytes = std::fs::read(&fixture.ico).unwrap();
        (bytes, stamp.modified().unwrap(), stamp.len())
    };
    let before = read();
    replace_unnoticed(
        &fixture.ico,
        &ico_bytes(PICTURE_SIDE, bgra(ICO_COLOR_AFTER)),
    );
    let after = read();
    assert_ne!(before.0, after.0);
    assert_eq!((before.1, before.2), (after.1, after.2));
}
