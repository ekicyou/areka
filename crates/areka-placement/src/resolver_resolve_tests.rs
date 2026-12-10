//! `resolve_placement` の檻: bottom アンカー・スコープ連鎖・クランプ。
//!
//! 他の 3 主題は `resolver_resolve_{free,balloon,contract}_tests.rs`。

use super::resolve_test_support::{cfg_of, input, offset_work_area, scope_cfg};
use super::test_support::{DPIS, px, work_area};
use super::*;
use crate::config::{Alignment, PlacementConfig, ScopeConfig};
use crate::default_pos::{DefaultCoord, DefaultPos, Mark};
use crate::follow::{MonitorSnapshot, project_anchor};
use crate::shared_test_support::{MEASURE_DPI, base_point};
use log_capture_kit::capture;

// ------------------------------------------------------------------
// bottom 右下基準（P1＋P2 の scope0 項）
// ------------------------------------------------------------------

/// `char_y = bottom − h`・`char_x(0) = right − w0`（既定位置が無い下端の鎖の頭）。
/// dpi 全 4 水準で成立する（純物理式・隠れたスケールなし）。
#[test]
fn bottom_anchors_bottom_right() {
    for dpi in DPIS {
        let wa = work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Bottom, None, None))]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(out.len(), 1, "dpi={dpi}: 出力長＝入力長");
        assert_eq!(out[0].scope, 0);
        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: wa.right - w,
                y: wa.bottom - h
            },
            "dpi={dpi}: bottom 右下基準"
        );
        assert_eq!(out[0].char_size, SizePx { w, h }, "dpi={dpi}: 寸法は転記");
    }
}

/// 原点が (0,0) でない work area でも右下基準式が成立する
/// （`right`/`bottom` 由来であり `width`/`height` 由来ではない）。
#[test]
fn bottom_holds_on_offset_work_area() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Bottom, None, None))]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: wa.right - w,
                y: wa.bottom - h
            },
            "dpi={dpi}"
        );
    }
}

/// `defaultx` 未指定の鎖の頭は右端密着。
/// `cfg.scopes` 未収載スコープも `ScopeConfig::default()`（Bottom・既定位置なし）で
/// 同一に配置される（doc 記載の決定の檻）。
#[test]
fn missing_scope_config_defaults_to_bottom_flush() {
    for dpi in DPIS {
        let wa = work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));

        let out = resolve_placement(&cfg_of(vec![]), wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(out.len(), 1, "dpi={dpi}");
        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: wa.right - w,
                y: wa.bottom - h
            },
            "dpi={dpi}: 既定＝bottom・既定位置なし＝右端密着"
        );
    }
}

// ------------------------------------------------------------------
// スコープ連鎖（P2）
// ------------------------------------------------------------------

/// `base_x(n≥1) = char_x(n−1) − w(n)`（隣接・gap 0）。
/// 3 スコープで一般連鎖と、隣接ペアの隙間が 0 であることを固定する。
#[test]
fn scope_chain_without_default_stays_adjacent() {
    for dpi in DPIS {
        let wa = work_area(dpi);
        let (w0, h0) = (px(400, dpi), px(600, dpi));
        let (w1, h1) = (px(320, dpi), px(480, dpi));
        let (w2, h2) = (px(200, dpi), px(400, dpi));
        let cfg = cfg_of(vec![
            (0, scope_cfg(Alignment::Bottom, None, None)),
            (1, scope_cfg(Alignment::Bottom, None, None)),
            (2, scope_cfg(Alignment::Bottom, None, None)),
        ]);

        let out = resolve_placement(
            &cfg,
            wa,
            &[input(0, w0, h0), input(1, w1, h1), input(2, w2, h2)],
            MEASURE_DPI,
        );

        assert_eq!(out.len(), 3, "dpi={dpi}");
        let x0 = wa.right - w0;
        assert_eq!(out[0].char_pos.x, x0, "dpi={dpi}: scope0 右端密着");
        assert_eq!(
            out[1].char_pos.x,
            x0 - w1,
            "dpi={dpi}: base_x(1)=char_x(0)−w1・隣接・gap 0"
        );
        assert_eq!(
            out[2].char_pos.x,
            (x0 - w1) - w2,
            "dpi={dpi}: base_x(2)=char_x(1)−w2（一般連鎖）"
        );
        // Y は各スコープの h で独立に bottom 基準
        assert_eq!(out[1].char_pos.y, wa.bottom - h1, "dpi={dpi}");
        assert_eq!(out[2].char_pos.y, wa.bottom - h2, "dpi={dpi}");
    }
}

/// 幅が等しいか否かで**結果の形が分岐しない**（隣接・gap 0）。
///
/// 確定規則（SSP 実測）は `char_x(0) = right − w(0)`・
/// `char_x(n≥1) = char_x(n−1) − w(n)`。引くのは**自スコープの幅**ゆえ、隣接ペアの
/// 隙間は幅の組み合わせによらず常に 0 になる（幅差が隙間へ漏れない）。
///
/// 本檻の要点は、不等幅（400/320/200）と等幅（320/320）を**同一のヘルパ**
/// （同一式・同一 assert 形）で検定することにある（等幅を特殊扱いしない）。
/// 期待値は幅列からの畳み込みで生成し、等幅側に手書き定数を置かない
/// （偶然一致する定数では「同一式で配置されている」ことを主張できない）。
/// `DPIS`＝100%／125%／150%／200% の全 4 水準で決定論的に実行する。
#[test]
fn unequal_widths_leave_no_gap() {
    /// 幅列を確定規則で検定する**唯一の検定路**（不等幅・等幅で分岐しない）。
    /// 検定するのは P2（キャラ窓 X の連鎖）のみで、P5（バルーン）は混ぜない。
    fn assert_chain_is_adjacent(dpi: i32, label: &str, widths: &[i32]) {
        let wa = work_area(dpi);
        let cfg = cfg_of(
            (0..widths.len())
                .map(|s| (s, scope_cfg(Alignment::Bottom, None, None)))
                .collect(),
        );
        let inputs: Vec<ScopeInput> = widths
            .iter()
            .enumerate()
            .map(|(s, &w)| input(s, w, px(600, dpi) - s as i32 * px(40, dpi)))
            .collect();

        let out = resolve_placement(&cfg, wa, &inputs, MEASURE_DPI);
        assert_eq!(
            out.len(),
            widths.len(),
            "dpi={dpi} [{label}]: 出力長＝入力長（空虚一致封じ）"
        );

        // 期待 X は確定規則の畳み込みで生成する（等幅・不等幅で同一式）
        let mut expected_x = wa.right;
        for (n, &w) in widths.iter().enumerate() {
            expected_x -= w;
            assert_eq!(
                out[n].char_pos.x, expected_x,
                "dpi={dpi} [{label}]: scope{n} は char_x(n)=char_x(n−1)−w(n)（隣接・gap 0）"
            );
        }
    }

    for dpi in DPIS {
        // (1) 不等幅 3 スコープ: 幅差（w(n−1)−w(n)）が隙間へ漏れない。
        //     前スコープの幅を引く欠陥式は、不等幅でだけ期待値と食い違う
        let unequal = [px(400, dpi), px(320, dpi), px(200, dpi)];
        assert_chain_is_adjacent(dpi, "不等幅 400/320/200", &unequal);

        // (2) 等幅 2 スコープ: (1) と**同一のヘルパ＝同一式・同一 assert 形**で検定する
        //     （等幅を特殊扱いしない）
        let equal = [px(320, dpi), px(320, dpi)];
        assert_chain_is_adjacent(dpi, "等幅 320/320", &equal);
    }
}

/// 下端の `defaultx,N` は基準点 N（`x = N − w/2`）で置かれ、指定の無い後続スコープは
/// その左隣に隙間 0 で並ぶ。
#[test]
fn bottom_defaultx_places_by_base_point_and_next_scope_chains_at_gap_zero() {
    for dpi in DPIS {
        let wa = work_area(dpi);
        let (w0, h0) = (px(400, dpi), px(600, dpi));
        let (w1, h1) = (px(320, dpi), px(480, dpi));
        let base = px(960, dpi);
        let cfg = cfg_of(vec![
            (
                0,
                ScopeConfig {
                    default_x: Some(base_point(base)),
                    ..scope_cfg(Alignment::Bottom, None, None)
                },
            ),
            (1, scope_cfg(Alignment::Bottom, None, None)),
        ]);

        let out = resolve_placement(&cfg, wa, &[input(0, w0, h0), input(1, w1, h1)], MEASURE_DPI);

        let x0 = base - w0 / 2;
        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: x0,
                y: wa.bottom - h0
            },
            "dpi={dpi}: 基準点に置く"
        );
        assert_eq!(
            out[1].char_pos,
            PointPx {
                x: x0 - w1,
                y: wa.bottom - h1
            },
            "dpi={dpi}: 指定の無い次は左隣・隙間 0"
        );
    }
}

/// 下端のスコープ 1 の `defaultx` も位置で置く（鎖の左隣にはならない）。
#[test]
fn bottom_defaultx_on_a_later_scope_ignores_the_chain() {
    let wa = work_area(96);
    let (w, h) = (400, 600);
    let cfg = cfg_of(vec![
        (0, scope_cfg(Alignment::Bottom, None, None)),
        (
            1,
            ScopeConfig {
                default_x: Some(base_point(500)),
                ..scope_cfg(Alignment::Bottom, None, None)
            },
        ),
    ]);

    let out = resolve_placement(&cfg, wa, &[input(0, w, h), input(1, w, h)], MEASURE_DPI);

    assert_eq!(out[0].char_pos.x, wa.right - w);
    assert_eq!(out[1].char_pos.x, 500 - w / 2);
}

// ------------------------------------------------------------------
// defaulttop 無視（P1）
// ------------------------------------------------------------------

/// bottom 時に `default_y` を与えても出力は不変。
#[test]
fn default_y_ignored_under_bottom() {
    for dpi in DPIS {
        let wa = work_area(dpi);
        let (w, h, dx) = (px(400, dpi), px(600, dpi), px(40, dpi));
        let with_y = cfg_of(vec![(
            0,
            scope_cfg(Alignment::Bottom, Some(dx), Some(px(100, dpi))),
        )]);
        let without_y = cfg_of(vec![(0, scope_cfg(Alignment::Bottom, Some(dx), None))]);

        let out_with = resolve_placement(&with_y, wa, &[input(0, w, h)], MEASURE_DPI);
        let out_without = resolve_placement(&without_y, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(out_with, out_without, "dpi={dpi}: defaulttop は完全無視");
        assert_eq!(
            out_with[0].char_pos.y,
            wa.bottom - h,
            "dpi={dpi}: Y は work area 下端固定"
        );
    }
}

// ------------------------------------------------------------------
// 上・左・右の辺で最初の位置を解く・知らない値は bottom
// ------------------------------------------------------------------

/// 辺ごとのテストが共有する 2 スコープ（スコープ 0 だけ `defaultx`・`defaulty` を値 `v` で持つ。
/// 左右の辺は X のキーを、上の辺は Y のキーを使わないので、位置に出れば暴ける）を 1 つの値で組む。
fn seam_cfg(value: &str, v: i32) -> PlacementConfig {
    cfg_of(vec![
        (
            0,
            scope_cfg(Alignment::Seam(value.to_owned()), Some(v), Some(v)),
        ),
        (1, scope_cfg(Alignment::Seam(value.to_owned()), None, None)),
    ])
}

/// `top` は y が作業領域の上端（Y のキーは使わない）・x は X のキーで置いてスコープ 1 はその左隣、
/// `left` は x が左端・`right` は x が右端 − w（X のキーは使わない）で、y は `defaulty` で置き、
/// スコープ 1 はその上へ連ねる（スコープ 0 の y − h1）。どの辺も `anchor` は同じ辺で、解いた位置は
/// `project_anchor` を通しても動かない（並べ直し・起動・記憶の戻し・ドラッグで同じ位置）。
/// 左上が原点でない作業領域で `left`／`top` への依存を暴く。
#[test]
fn top_left_right_resolve_on_their_own_edge() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let snapshot = MonitorSnapshot {
            work_areas: vec![wa],
        };
        let (w0, h0) = (px(400, dpi), px(600, dpi));
        let (w1, h1) = (px(320, dpi), px(400, dpi));
        let dx = px(500, dpi);
        let inputs = [input(0, w0, h0), input(1, w1, h1)];
        let y0 = dx;
        let y1 = y0 - h1;

        for (value, anchor, expected) in [
            (
                "top",
                Anchor::Top,
                [
                    PointPx { x: dx, y: wa.top },
                    PointPx {
                        x: dx - w1,
                        y: wa.top,
                    },
                ],
            ),
            (
                "left",
                Anchor::Left,
                [PointPx { x: wa.left, y: y0 }, PointPx { x: wa.left, y: y1 }],
            ),
            (
                "right",
                Anchor::Right,
                [
                    PointPx {
                        x: wa.right - w0,
                        y: y0,
                    },
                    PointPx {
                        x: wa.right - w1,
                        y: y1,
                    },
                ],
            ),
        ] {
            let out = resolve_placement(&seam_cfg(value, dx), wa, &inputs, MEASURE_DPI);
            assert_eq!(out.len(), 2, "dpi={dpi} {value}");
            for (s, want) in out.iter().zip(expected) {
                assert_eq!(s.anchor, anchor, "dpi={dpi} {value}: anchor は同じ辺");
                assert_eq!(
                    s.char_pos, want,
                    "dpi={dpi} {value} scope={}: 最初の位置はその辺で解く",
                    s.scope
                );
                assert_eq!(
                    project_anchor(anchor, s.char_pos, s.char_size, Some(&snapshot)),
                    s.char_pos,
                    "dpi={dpi} {value} scope={}: 射影を通しても動かない",
                    s.scope
                );
            }
        }
    }
}

/// 辺がスコープごとに違うとき、左右の辺の縦の連なりは辺ごとに別で、左右の辺の
/// スコープは横の連なり（P2）を進めない。`[right, left, bottom, right]` で、スコープ 1（左）は
/// スコープ 0（右）の上に積まれず下端から、スコープ 2（下）は右下から始まり、スコープ 3（右）は
/// スコープ 0 の上に積もうとして作業領域の上端で止まる。
#[test]
fn mixed_edges_chain_per_edge() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w0, h0) = (px(400, dpi), px(600, dpi));
        let (w1, h1) = (px(320, dpi), px(400, dpi));
        let (w2, h2) = (px(200, dpi), px(300, dpi));
        let (w3, h3) = (px(240, dpi), px(600, dpi));
        // スコープ 3 がスコープ 0 の上に収まらず、上端で止まる組み合わせであること
        assert!(wa.bottom - h0 - h3 < wa.top, "dpi={dpi}: 前提");
        let seam = |v: &str| scope_cfg(Alignment::Seam(v.to_owned()), None, None);
        let cfg = cfg_of(vec![
            (0, seam("right")),
            (1, seam("left")),
            (2, scope_cfg(Alignment::Bottom, None, None)),
            (3, seam("right")),
        ]);
        let inputs = [
            input(0, w0, h0),
            input(1, w1, h1),
            input(2, w2, h2),
            input(3, w3, h3),
        ];

        let out = resolve_placement(&cfg, wa, &inputs, MEASURE_DPI);

        let got: Vec<PointPx> = out.iter().map(|s| s.char_pos).collect();
        assert_eq!(
            got,
            vec![
                PointPx {
                    x: wa.right - w0,
                    y: wa.bottom - h0,
                },
                PointPx {
                    x: wa.left,
                    y: wa.bottom - h1,
                },
                PointPx {
                    x: wa.right - w2,
                    y: wa.bottom - h2,
                },
                PointPx {
                    x: wa.right - w3,
                    y: wa.top,
                },
            ],
            "dpi={dpi}: 辺ごとに連ね、左右の辺は横の連なりを進めない"
        );
    }
}

/// 知らない値は Bottom と同じ幾何・`anchor` も Bottom。
#[test]
fn unknown_seam_value_resolves_like_bottom() {
    for dpi in DPIS {
        let wa = work_area(dpi);
        let dx = px(40, dpi);
        let inputs = [
            input(0, px(400, dpi), px(600, dpi)),
            input(1, px(320, dpi), px(480, dpi)),
        ];
        let bottom = cfg_of(vec![
            (0, scope_cfg(Alignment::Bottom, Some(dx), Some(dx))),
            (1, scope_cfg(Alignment::Bottom, None, None)),
        ]);
        let expected = resolve_placement(&bottom, wa, &inputs, MEASURE_DPI);
        // 空 Vec 同士の空虚一致を封じる
        assert_eq!(expected.len(), 2, "dpi={dpi}: 比較基準が空では無意味");

        let out = resolve_placement(&seam_cfg("unknown-value", dx), wa, &inputs, MEASURE_DPI);
        assert_eq!(out, expected, "dpi={dpi}: 知らない値は Bottom と同じ出力");
    }
}

/// 知らない値の警告は呼び出し 1 回につき 1 行、正典の値（`top`・`left`・`right`）
/// では 0 行（並べ直しのたびに出ていた警告の 2 乗を止める）。警告はどのスコープの値かを
/// `scope` に載せる（知らない値はスコープ 1 に置き、0 の決め打ちを暴く）。
#[test]
fn warns_once_per_call_only_for_unknown_value() {
    let wa = work_area(96);
    let inputs = [input(0, 400, 600), input(1, 320, 480)];
    let warns = |cfg: &PlacementConfig| {
        let (_, events) = capture(|| resolve_placement(cfg, wa, &inputs, MEASURE_DPI));
        events
            .into_iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect::<Vec<_>>()
    };

    for value in ["top", "left", "right"] {
        assert_eq!(
            warns(&seam_cfg(value, 0)).len(),
            0,
            "{value}: 正典の値は警告しない"
        );
    }
    let one_unknown = cfg_of(vec![
        (0, scope_cfg(Alignment::Bottom, None, None)),
        (
            1,
            scope_cfg(Alignment::Seam("unknown-value".to_owned()), None, None),
        ),
    ]);
    let events = warns(&one_unknown);
    assert_eq!(events.len(), 1, "知らない値の警告は 1 行");
    assert_eq!(
        events[0].field("scope"),
        Some("1"),
        "警告はスコープ番号を載せる"
    );
}

// ------------------------------------------------------------------
// クランプ（P4）
// ------------------------------------------------------------------

/// 過大な `defaultx` は右端 − w に止まり、Y は下端のまま。
#[test]
fn oversized_defaultx_clamps_to_the_right_edge() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let cfg = cfg_of(vec![(
            0,
            scope_cfg(Alignment::Bottom, Some(px(4000, dpi)), None),
        )]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(out[0].char_pos.x, wa.right - w, "dpi={dpi}: 右端で停止");
        assert_eq!(out[0].char_pos.y, wa.bottom - h, "dpi={dpi}: Y は不干渉");
    }
}

/// 画面の座標が作業領域の左へはみ出す `defaultx`（`--N`）は左端へ、遠い端からの距離が負の
/// `defaultx`（`--N` でない `-N` の逆向き）は右端 − w へ止まる。
#[test]
fn out_of_range_defaultx_clamps_to_the_work_area() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w, h) = (px(400, dpi), px(600, dpi));
        let far = DefaultPos {
            mark: Mark::Edge,
            coord: DefaultCoord::FromFarEdge(-px(4000, dpi)),
        };
        let cfg = cfg_of(vec![
            (0, scope_cfg(Alignment::Bottom, Some(-px(4000, dpi)), None)),
            (
                1,
                ScopeConfig {
                    default_x: Some(far),
                    ..scope_cfg(Alignment::Bottom, None, None)
                },
            ),
        ]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h), input(1, w, h)], MEASURE_DPI);

        assert_eq!(out[0].char_pos.x, wa.left, "dpi={dpi}: 左端で停止");
        assert_eq!(out[1].char_pos.x, wa.right - w, "dpi={dpi}: 右端で停止");
    }
}

/// work area より大きい surface 寸では区間が逆転するため
/// left／top 側を優先し、少なくとも左上は work area 内に収まる。
#[test]
fn oversized_surface_pins_to_top_left() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        // 幅・高さとも work area を超過
        let (w, h) = (px(2400, dpi), px(1600, dpi));
        let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Bottom, None, None))]);

        let out = resolve_placement(&cfg, wa, &[input(0, w, h)], MEASURE_DPI);

        assert_eq!(
            out[0].char_pos,
            PointPx {
                x: wa.left,
                y: wa.top
            },
            "dpi={dpi}: 逆転区間は left/top 優先"
        );
    }
}

/// クランプはキャラ窓の連鎖にも波及する（後続スコープは
/// クランプ後の実配置の左隣＝P2 連鎖は実位置基準）。
///
/// 左端クランプの区間（前段）は両スコープとも左端へ潰れるため、
/// 「クランプ前とクランプ後のどちらを連鎖基準にしたか」を判別できない。
/// 判別には後段の右端クランプ区間が要る（そちらが実効的な檻）。
#[test]
fn chain_uses_clamped_previous_position() {
    for dpi in DPIS {
        let wa = offset_work_area(dpi);
        let (w0, h0) = (px(400, dpi), px(600, dpi));
        let (w1, h1) = (px(320, dpi), px(480, dpi));
        // scope0 が free の過大な負の defaultleft で左端クランプ → scope1 の基準はクランプ後の x0
        let cfg = cfg_of(vec![
            (0, scope_cfg(Alignment::Free, Some(px(-4000, dpi)), None)),
            (1, scope_cfg(Alignment::Bottom, None, None)),
        ]);

        let out = resolve_placement(&cfg, wa, &[input(0, w0, h0), input(1, w1, h1)], MEASURE_DPI);

        assert_eq!(out[0].char_pos.x, wa.left, "dpi={dpi}");
        // char_x(0) − w1 は左外 → scope1 も左端クランプ
        assert_eq!(out[1].char_pos.x, wa.left, "dpi={dpi}: 連鎖先もクランプ");

        // ここまでは両基準が左端へ潰れて同値になるため判別しない。
        // 右端クランプ区間を併置して判別力を持たせる: scope0 を free の過大な
        // defaultleft で右端クランプさせると、scope1 はクランプされない位置へ落ち、
        // クランプ前基準なら w0 ぶん右（右端クランプ）へずれて差が出る。
        let cfg = cfg_of(vec![
            (
                0,
                scope_cfg(Alignment::Free, Some(px(2000, dpi)), Some(px(80, dpi))),
            ),
            (1, scope_cfg(Alignment::Bottom, None, None)),
        ]);

        let out = resolve_placement(&cfg, wa, &[input(0, w0, h0), input(1, w1, h1)], MEASURE_DPI);

        let clamped_x0 = wa.right - w0;
        assert_eq!(
            out[0].char_pos.x, clamped_x0,
            "dpi={dpi}: scope0 は free 指定が画面外ゆえ右端クランプ"
        );
        assert_eq!(
            out[1].char_pos.x,
            clamped_x0 - w1,
            "dpi={dpi}: base_x(1)=クランプ後 char_x(0)−w1。\
             クランプ前の位置（wa.left+2000）を連鎖基準にすると右端クランプ（right−w1）へ落ちる"
        );
    }
}
