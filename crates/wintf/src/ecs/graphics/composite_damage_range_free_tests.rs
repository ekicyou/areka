//! 範囲に依らないと宣言した件の範囲だけの描き直しの答え（WARP）。宣言した件を描く矩形で途中で切って
//! 描いた入れ物と、全部合成した入れ物がバイトで一致する。

use super::composite_damage_tests::{Change, GREEN, Want, check_frames, item};
use super::visual::Visual;
use super::visual::emit_test_support::*;
use super::visual::*;
use crate::bindings::*;
use crate::com::dwrite::{DWriteFactoryExt, DWriteTextLayoutExt, dwrite_create_factory};
use crate::numerics::{Aabb, Transform2D};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use windows_core::HSTRING;
use windows_numerics::Vector2;

const ONE: &[f32] = &[1.0];
const ROW_W: f32 = 40.0;
const ROW_H: f32 = 12.0;

thread_local! {
    // 色つきの字を記録した命令の列は、記録した DC を離すと再生と解放で d2d1.dll の中で落ちる（WARP で見た）
    static RECORDER: ID2D1DeviceContext = warp_dc();
}

/// 半透明の帯・`text` の字（色つきの字を許す）・下線を 1 つの命令の列に記録した 1 行の中身。
/// 範囲は字の墨のはみ出しを含む。
fn row(text: &str, family: &str, bgra: [u8; 4]) -> VisualDrawContent {
    let color = |b: [u8; 4], a: f32| D2D1_COLOR_F {
        r: b[2] as f32 / 255.0,
        g: b[1] as f32 / 255.0,
        b: b[0] as f32 / 255.0,
        a,
    };
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DirectWrite");
    let format = factory
        .get()
        .create_text_format(
            &HSTRING::from(family),
            None::<&IDWriteFontCollection>,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            11.0,
            &HSTRING::from("ja-JP"),
        )
        .expect("書式");
    let layout = factory
        .get()
        .create_text_layout(&HSTRING::from(text), &format, ROW_W, ROW_H)
        .expect("配置");
    let dc = RECORDER.with(Clone::clone);
    // SAFETY: Windows API 境界。DC・命令の列・筆は同じ WARP の装置のもの。
    unsafe {
        let o = layout.get_overhang_metrics().expect("墨のはみ出し");
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let band = dc.CreateSolidColorBrush(&color(BLUE, 0.3), None).unwrap();
        dc.FillRectangle(&rect(0.0, 1.0, ROW_W, ROW_H - 1.0), &band);
        let ink = dc.CreateSolidColorBrush(&color(bgra, 1.0), None).unwrap();
        dc.DrawTextLayout(
            Vector2 { x: 0.0, y: 0.0 },
            &layout,
            &ink,
            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
        );
        dc.FillRectangle(&rect(1.0, ROW_H - 2.0, ROW_W - 1.0, ROW_H - 1.0), &ink);
        dc.EndDraw(None, None).ok().unwrap();
        dc.SetTarget(None);
        list.Close().ok().unwrap();
        let ink = Aabb::new(-o.left, -o.top, ROW_W + o.right, ROW_H + o.bottom);
        let bounds = Aabb::new(
            ink.left().min(0.0).floor(),
            ink.top().min(0.0).floor(),
            ink.right().max(ROW_W).ceil(),
            ink.bottom().max(ROW_H).ceil(),
        );
        VisualDrawContent::new_ex(
            bounds,
            crate::com::shared::D2D1CommandList::new(list),
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        )
    }
}

/// 送りの節 `content` の下の `y` の 1 行（宣言つき）。
fn spawn_row(world: &mut World, content: Entity, y: f32, text: &str, family: &str) -> Entity {
    let parts = (Visual::default(), at(0.0, y, ROW_W, ROW_H));
    let c = row(text, family, RED);
    world
        .spawn((parts, c, DrawRangeIndependent, ChildOf(content)))
        .id()
}

/// 根の下の送りの節（描画面の全面の候補）に、互いに重なる 4 行（9 ずつ・高さ 12）。返すのは [送りの節]。
fn rows(world: &mut World, root: Entity) -> Vec<Entity> {
    let content = world
        .spawn((
            Visual::default(),
            at(0.0, 0.0, ROW_W, 48.0),
            VisualTransform(Transform2D::identity()),
            ChildOf(root),
        ))
        .id();
    spawn_row(world, content, 0.0, "Agjy", "Segoe UI");
    spawn_row(world, content, 9.0, "\u{1F600}gq", "Segoe UI Emoji");
    spawn_row(world, content, 18.0, "pyQ\u{3042}", "Yu Gothic UI");
    spawn_row(world, content, 27.0, "fjg\u{1F34E}", "Segoe UI Emoji");
    vec![content]
}

/// `rows` の 2 行目と 3 行目にかかる単色の 8×8（宣言なし）。返すのは [送りの節, 単色]。
fn rows_and_item(world: &mut World, root: Entity) -> Vec<Entity> {
    let mut n = rows(world, root);
    n.push(item(world, root, 14.0, 13.0, GREEN));
    n
}

/// `rows_and_item` の下に、宣言しない拡大 1.25 の絵（2 行目と 3 行目にかかる）。返すのは [送りの節, 単色, 絵]。
fn rows_item_and_bitmap(world: &mut World, root: Entity) -> Vec<Entity> {
    let mut n = rows(world, root);
    let t = Transform2D {
        scale: Vector2 { x: 1.25, y: 1.25 },
        anchor: Vector2 { x: 4.0, y: 4.0 },
        ..Transform2D::identity()
    };
    let parts = (Visual::default(), at(22.5, 14.25, 8.0, 8.0));
    let c = checker(BLUE, D2D1_INTERPOLATION_MODE_LINEAR, 8);
    let bitmap = world
        .spawn((parts, c, VisualTransform(t), ChildOf(root)))
        .id();
    n.push(item(world, root, 14.0, 13.0, GREEN));
    n.push(bitmap);
    n
}

fn scroll(w: &mut World, n: &[Entity], y: f32) {
    w.entity_mut(n[1]).insert(at(0.0, y, ROW_W, 48.0));
}

#[test]
fn scroll_of_overlapping_declared_rows_copies_and_matches_full_bytes() {
    let steps: &[(&str, Want, Change)] = &[
        ("送りだけ（上へ 4）", Want::Shift(1), |w, n| {
            scroll(w, n, -4.0)
        }),
        (
            "送り（上へ 4）＋写しの先にかかる行を足す",
            Want::Shift(1),
            |w, n| {
                scroll(w, n, -8.0);
                spawn_row(w, n[1], 36.0, "gy\u{1F600}", "Segoe UI Emoji");
            },
        ),
        (
            "送り（上へ 4）＋行の中身の差し替え",
            Want::Shift(1),
            |w, n| {
                scroll(w, n, -12.0);
                let c = row("Qj\u{1F34E}", "Segoe UI Emoji", GREEN);
                let second = w.get::<bevy_ecs::hierarchy::Children>(n[1]).unwrap()[1];
                w.entity_mut(second).insert(c);
            },
        ),
    ];
    check_frames(ONE, false, &rows, steps);
}

#[test]
fn moving_a_neighbour_cuts_declared_rows_and_matches_full_bytes() {
    let steps: &[(&str, Want, Change)] = &[
        (
            "隣の件を小数の位置へ動かす",
            Want::Partial,
            |w, n| {
                w.entity_mut(n[2]).insert(at(16.5, 15.25, 8.0, 8.0));
            },
        ),
        ("隣の件を戻す", Want::Partial, |w, n| {
            w.entity_mut(n[2]).insert(at(14.0, 13.0, 8.0, 8.0));
        }),
    ];
    check_frames(ONE, false, &rows_and_item, steps);
}

#[test]
fn declared_rows_mixed_with_a_scaled_bitmap_match_full_bytes() {
    let steps: &[(&str, Want, Change)] = &[
        (
            "絵にかかる隣の件を動かす",
            Want::Partial,
            |w, n| {
                w.entity_mut(n[2]).insert(at(19.5, 16.25, 8.0, 8.0));
            },
        ),
        ("絵を動かす", Want::Partial, |w, n| {
            w.entity_mut(n[3]).insert(at(21.25, 12.5, 8.0, 8.0));
        }),
    ];
    check_frames(ONE, false, &rows_item_and_bitmap, steps);
}
