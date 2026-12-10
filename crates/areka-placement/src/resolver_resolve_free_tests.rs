//! `resolve_placement` の檻: free 配置（P3）。
//!
//! `resolver_resolve_tests.rs` からの分割（1,000 行規約）。

use super::resolve_test_support::{cfg_of, input, offset_work_area, scope_cfg};
use super::test_support::{DPIS, px};
use super::*;
use crate::config::Alignment;
use crate::shared_test_support::MEASURE_DPI;

// ------------------------------------------------------------------
// free 配置（P3）
// ------------------------------------------------------------------

/// free で `defaultleft`/`defaulttop` 両指定 → 画面の座標 `char_x = dx`・`char_y = dy`
/// （作業領域の左上は原点でない）。
#[test]
fn free_applies_default_left_top_from_work_area_origin() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let (dx, dy) = (px(120, dpi), px(80, dpi));
        let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Free, Some(dx), Some(dy)))]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(
            out[0].char_pos,
            PointPx { x: dx, y: dy },
            "dpi={dpi}: free は画面の座標"
        );
    }
}

/// free で Y 未指定 → Y のみ bottom 相当（`bottom − h`）へフォールバック。
/// X は画面の座標のまま。
#[test]
fn free_unspecified_y_falls_back_to_bottom() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let dx = px(120, dpi);
        let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Free, Some(dx), None))]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: dx,
                y: wa.bottom - h
            },
            "dpi={dpi}: Y 未指定は bottom 相当"
        );
    }
}

/// free で X 未指定 → X のみ bottom 相当（P2 連鎖値＝scope0 は右端密着）へ
/// フォールバック。Y は画面の座標のまま。
#[test]
fn free_unspecified_x_falls_back_to_bottom_chain() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let dy = px(80, dpi);
        let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Free, None, Some(dy)))]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: wa.right - w,
                y: dy
            },
            "dpi={dpi}: X 未指定は P2 の bottom 相当値（scope0＝右端密着）"
        );
    }
}

/// free で両成分未指定 → **幾何**（位置・寸法・バルーン）は Bottom と
/// 完全同一。ただし `anchor` だけは alignment 由来で相違する
/// （free は幾何が bottom へフォールバックしても全方向移動可＝非吸着＝`Anchor::Free`。
/// 構造体全体の一致でなく、幾何の一致＋anchor の相違で確かめる）。
#[test]
fn free_both_unspecified_equals_bottom() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let inputs = [
            input(0, px(400, dpi), px(600, dpi)),
            input(1, px(320, dpi), px(480, dpi)),
        ];
        let free = cfg_of(vec![
            (0, scope_cfg(Alignment::Free, None, None)),
            (1, scope_cfg(Alignment::Free, None, None)),
        ]);
        let bottom = cfg_of(vec![
            (0, scope_cfg(Alignment::Bottom, None, None)),
            (1, scope_cfg(Alignment::Bottom, None, None)),
        ]);

        let out_free = resolve_placement(&free, wa, &inputs, MEASURE_DPI);
        let out_bottom = resolve_placement(&bottom, wa, &inputs, MEASURE_DPI);
        assert_eq!(out_free.len(), 2, "dpi={dpi}: 空虚一致封じ");
        for (f, b) in out_free.iter().zip(&out_bottom) {
            assert_eq!(f.scope, b.scope, "dpi={dpi}");
            assert_eq!(
                f.char_pos, b.char_pos,
                "dpi={dpi}: 全未指定 free ≡ bottom（幾何）"
            );
            assert_eq!(f.char_size, b.char_size, "dpi={dpi}");
            assert_eq!(f.balloon_pos, b.balloon_pos, "dpi={dpi}");
            assert_eq!(f.balloon_size, b.balloon_size, "dpi={dpi}");
            assert_eq!(f.balloon_offset, b.balloon_offset, "dpi={dpi}");
            // アンカー情報だけは alignment 由来で相違（free＝非吸着）
            assert_eq!(
                f.anchor,
                Anchor::Free,
                "dpi={dpi}: free は幾何フォールバックでも非吸着（Anchor::Free）"
            );
            assert_eq!(
                b.anchor,
                Anchor::Bottom,
                "dpi={dpi}: bottom は吸着（Anchor::Bottom）"
            );
        }
    }
}

/// free もキャラ窓クランプ（P4）の対象（過大 offset は
/// work area 右下で停止＝画面内出現の安全弁は alignment を選ばない）。
#[test]
fn free_is_clamped_into_work_area() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let huge = px(40000, dpi);
        let cfg = cfg_of(vec![(
            0,
            scope_cfg(Alignment::Free, Some(huge), Some(huge)),
        )]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: wa.right - w,
                y: wa.bottom - h
            },
            "dpi={dpi}: free も P4 クランプで画面内"
        );
    }
}

/// free で配置した scope0 の実位置が後続の P2 連鎖基準になる
/// （連鎖は alignment を選ばず「前スコープの実配置の左隣」）。
#[test]
fn free_position_feeds_scope_chain() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w0, h0) = (px(400, dpi), px(600, dpi));
        let (w1, h1) = (px(320, dpi), px(480, dpi));
        let (dx, dy) = (px(800, dpi), px(80, dpi));
        let cfg = cfg_of(vec![
            (0, scope_cfg(Alignment::Free, Some(dx), Some(dy))),
            (1, scope_cfg(Alignment::Bottom, None, None)),
        ]);

        let out = resolve_placement(&cfg, wa, &[input(0, w0, h0), input(1, w1, h1)], MEASURE_DPI);

        let x0 = dx;
        assert_eq!(out[0].char_pos.x, x0, "dpi={dpi}");
        assert_eq!(
            out[1].char_pos,
            PointPx {
                x: x0 - w1,
                y: wa.bottom - h1
            },
            "dpi={dpi}: base_x(1)=char_x(0)−w1（free 実位置基準）"
        );
    }
}

/// 主のタスクバーが左にある作業領域（`left` ＞ 0）で、`defaultleft,0` は作業領域の左端へ収まり、
/// `defaultleft,300` は 300 に置かれる（原点は画面の座標で、作業領域の左端ではない）。
#[test]
fn free_origin_is_screen_coordinates_under_a_left_taskbar() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let at_x = |x: i32| {
            let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Free, Some(x), None))]);
            resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI)[0]
                .char_pos
                .x
        };

        assert_eq!(at_x(0), wa.left, "dpi={dpi}: 0 は作業領域の左端へ収まる");
        assert_eq!(at_x(px(300, dpi)), px(300, dpi), "dpi={dpi}: 300 は 300");
    }
}

/// Free で Y の指定が無いとき、スコープ 0 は下端、スコープ 1 以上は前に置いた窓の下端にそろう。
#[test]
fn free_without_y_aligns_to_the_previous_window_bottom() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w0, h0) = (px(400, dpi), px(600, dpi));
        let (w1, h1) = (px(320, dpi), px(480, dpi));
        let dy = px(100, dpi);
        let cfg = cfg_of(vec![
            (0, scope_cfg(Alignment::Free, None, Some(dy))),
            (1, scope_cfg(Alignment::Free, None, None)),
        ]);
        let inputs = [input(0, w0, h0), input(1, w1, h1)];

        let out = resolve_placement(&cfg, wa, &inputs, MEASURE_DPI);
        assert_eq!(out[0].char_pos.y, dy, "dpi={dpi}");
        assert_eq!(
            out[1].char_pos.y,
            dy + h0 - h1,
            "dpi={dpi}: 前の窓の下端にそろう"
        );

        let alone = cfg_of(vec![(0, scope_cfg(Alignment::Free, None, None))]);
        let out = resolve_placement(&alone, wa, &inputs[..1], MEASURE_DPI);
        assert_eq!(
            out[0].char_pos.y,
            wa.bottom - h0,
            "dpi={dpi}: スコープ 0 は下端"
        );
    }
}

/// Free で `sakura.defaultx,0` を持つゴースト（窓際のぱすたさん）は、作業領域の左端・下端に出る。
#[test]
fn free_with_a_defaultx_of_zero_sits_at_the_left_and_bottom_edges() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let shell = [
            ("seriko.alignmenttodesktop", "free"),
            ("sakura.defaultx", "0"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .into_iter()
        .collect();
        let cfg = crate::config::build_placement_config_layered(
            &Default::default(),
            &shell,
            &Default::default(),
        );

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: wa.left,
                y: wa.bottom - h
            },
            "dpi={dpi}"
        );
    }
}
