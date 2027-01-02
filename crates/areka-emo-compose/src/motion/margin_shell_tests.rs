//! まとまり・サーフェス自身・シェル全体の余白を、数で確かめるテスト。

use super::playback_tests::{TIMES, shortage, shortage_with};
use super::tests::{assert_moved, scene};
use super::*;
use crate::pattern::{ImportFrame, PatternFrame, PatternState};
use crate::plan_test_support::frame;

/// 1em が 20 画素のときの、シェルの余白。
fn margin(surfaces: &str) -> Margin {
    let scene = scene(surfaces);
    shell_margin(&scene.world, &scene.atlas, 20.0)
}

/// `body.png`（100×200）の上に `rows` を足した `surface0`。
fn on_body(rows: &str) -> String {
    format!("surface0\n{{\nelement0,overlay,body.png,0,0\n{rows}}}\n")
}

/// 絵 1 枚だけのサーフェス。
fn single(surface: u32, picture: &str) -> String {
    format!("surface{surface}\n{{\nelement0,overlay,{picture},0,0\n}}\n")
}

#[test]
fn only_what_a_motion_pushes_out_of_the_outline_needs_a_margin() {
    // 止まった髪 -50 の内側で腕が -30 まで振れ、サーフェス自身が足元から 2% 伸びる。
    let arm = on_body(
        "element1,overlay,hair.png,-50,10\nelement2,overlay,arm.png,0,50,--keyframe,左へ30\n\
         keyframe,呼吸\n",
    );
    assert_eq!(margin(&arm), [30, 4, 0, 0]);
    let hair = on_body("element1,overlay,hair.png,-50,10,--keyframe,下へ10\n");
    assert_eq!(margin(&hair), [0; 4]);
    // 切り抜きが 10 から 100 へ開く絵を持つ部品が、右へ 30 動く。
    let cut =
        "surface1\n{\nelement0,overlay,photo.png,0,0,--clipping,0,0,10,80,--keyframe,全部開く\n}\n";
    let moving = on_body("element1,overlay,1,0,20,--keyframe,右へ30\n") + cut;
    assert_eq!(margin(&moving), [0, 0, 30, 0]);
    // -60 の絵より内側の点が、外形の外の中心 -10 へ寄る。
    let shrinking = on_body("element1,overlay,1,-60,0,--keyframe,半分に縮む\n")
        + "surface1\n{\nelement0,overlay,photo.png,0,0\nelement1,overlay,dot.png,60,35\n}\n";
    assert_eq!(margin(&shrinking), [10, 0, 0, 0]);
    for text in [&arm, &hair, &moving, &shrinking] {
        assert_eq!(shortage(&scene(text), 0, &TIMES), None, "{text}");
    }
}

#[test]
fn motions_that_never_leave_the_outline_need_no_margin() {
    let still = single(1, "arm.png");
    for rows in [
        "element1,overlay,arm.png,-20,0\n",
        "element1,overlay,arm.png,-20,0,--keyframe,消える\nkeyframe,消える\n",
        "element1,overlay,photo.png,-20,0,--clipping,30,0,40,10,--keyframe,全部開く\n",
        "element1,overlay,arm.png,30,50,--keyframe,左へ30\n",
        "animation0.interval,bind\nanimation0.pattern0,overlay,1,0,-20,0\n",
        "animation0.interval,bind\nanimation0.pattern0,overlay,1,0,-20,0\nanimation0.keyframe,消える,狭める\n",
        "animation0.interval,bind\nanimation0.pattern0,overlay,1,0,30,50\nanimation0.keyframe,左へ30\n",
        // 表示したサーフェス自身が受けない値と、始められない動き。
        "keyframe,30度傾く,開く\n",
        "keyframe,始められない\n",
        "element1,overlay,arm.png,0,0,--keyframe,始められない\n",
        "keyframe,見えないほど左へ\n",
    ] {
        let text = on_body(rows) + &still;
        assert_eq!(margin(&text), [0; 4], "{rows}");
    }
}

#[test]
fn the_margin_is_rounded_up_and_takes_the_largest_of_every_surface() {
    assert_eq!(margin(&on_body("keyframe,左へ4半em\n")), [5, 0, 0, 0]);
    assert_eq!(margin(&on_body("keyframe,左へ1と少し\n")), [2, 0, 0, 0]);
    assert_eq!(
        margin(&on_body("keyframe,左へ1と見えない分\n")),
        [1, 0, 0, 0]
    );
    let endless = on_body("element1,overlay,arm.png,0,0,--keyframe,90度を跨いで傾く\n");
    assert_eq!(margin(&endless), [u32::MAX, 0, u32::MAX, 0]);
    // 原点の右下に何も描かないサーフェスは表示できないので、数えない。
    let hidden = "surface9\n{\nelement0,overlay,arm.png,-300,0,--keyframe,左へ30\n}\n";
    let text = on_body("keyframe,左へ4半em\n")
        + "surface1\n{\nelement0,overlay,arm.png,0,0,--keyframe,右へ30\n}\n"
        + "surface2\n{\nelement0,overlay,arm.png,0,0,--keyframe,下へ10\nkeyframe,左へ30\n}\n"
        + hidden;
    assert_eq!(margin(&text), [30, 0, 30, 10]);
    let scene = scene(&text);
    let wide = shell_margin(&scene.world, &scene.atlas, 200.0);
    assert_eq!(wide, [50, 0, 30, 10]);
}

#[test]
fn a_surface_turns_only_where_it_is_placed_as_a_part() {
    let own = "surface1\n{\nelement0,overlay,plate.png,0,0\nkeyframe,左右に揺れる\n}\n";
    assert_eq!(margin(own), [0; 4]);
    // 足元 (50, 50) のまわりに 10 度: 左右へ 8.7、上へ 8.7、下へ 8.7。
    let placed = on_body("element1,overlay,1,0,0\n") + own;
    assert_eq!(margin(&placed), [9, 9, 9, 0]);
}

/// 刻む時刻。形が行き過ぎる所も通る。
fn fine_times() -> Vec<i64> {
    (0..100).map(|step| step * 100_000).collect()
}

/// `surface0` のアニメーション 0 が、`surface` を `(x, y)` に出しているコマ。
fn showing(surface: u32, (x, y): (i64, i64)) -> PatternState {
    let mut pattern = PatternState::default();
    pattern.set(0, frame(surface, x, y));
    pattern
}

#[test]
fn frames_shown_one_at_a_time_are_moved_one_by_one() {
    let group = |interval: &str, far: i64| {
        on_body(&format!(
            "animation0.interval,{interval}\nanimation0.pattern0,overlay,1,0,10,50\n\
             animation0.pattern1,overlay,1,0,{far},50\nanimation0.keyframe,倍に伸びる\n"
        )) + &single(1, "dot.png")
    };
    // 点 10〜20 は 5〜25、点 80〜90 は 75〜95 に広がるだけで、どちらも外へ出ない。
    let inside = group("random,4", 80);
    assert_eq!(margin(&inside), [0; 4]);
    // 点 88〜98 は 83〜103 に広がる。
    let outside = group("random,4", 88);
    assert_eq!(margin(&outside), [0, 0, 3, 0]);
    for (text, far) in [(&inside, 80), (&outside, 88)] {
        for x in [10, far] {
            let pattern = showing(1, (x, 50));
            let short = shortage_with(&scene(text), 0, &[], &pattern, &TIMES);
            assert_eq!(short, None, "{x}");
        }
    }
    // 着せ替えは 2 つを重ねた 10〜90 を、中心 15〜85 のまわりに広げる。
    assert_eq!(margin(&group("bind", 80)), [65, 0, 65, 0]);
}

#[test]
fn percentages_of_a_group_use_the_size_of_what_it_shows() {
    let group = |interval: &str, dot: i64, motion: &str| {
        on_body(&format!(
            "animation0.interval,{interval}\nanimation0.pattern0,overlay,1,0,{dot},0\n\
             animation0.pattern1,overlay,2,0,30,0\nanimation0.keyframe,{motion}\n"
        )) + &single(1, "dot.png")
            + &single(2, "arm.png")
    };
    // 点は幅 10 の半分だけ左へ出る。幅 40 の腕は 30 から 10 へ動くだけで、外へ出ない。
    assert_eq!(margin(&group("random,4", 0, "左へ半分")), [5, 0, 0, 0]);
    // 着せ替えは全部のコマを重ねるので、2 つを合わせた 70 の半分。
    assert_eq!(margin(&group("bind", 0, "左へ半分")), [35, 0, 0, 0]);
    // 形が 0.48 だけ行き過ぎて戻る。95〜105 の点は 30 + 0.48 × (30 - 5) = 42.0、30〜70 の腕は
    // 30 + 0.48 × (30 - 20) = 34.8 だけ右へ行く。
    let back = group("random,4", 95, "戻ってから右へ半分");
    assert_eq!(margin(&back), [0, 0, 47, 0]);
    let short = shortage_with(&scene(&back), 0, &[], &showing(1, (95, 0)), &fine_times());
    assert_eq!(short, None);
}

/// 差し込んだ着せ替えを着ていない間は、まとまりが小さい。
#[test]
fn percentages_of_layered_frames_use_the_smallest_size_too() {
    let text = on_body(
        "animation0.interval,bind\nanimation0.pattern0,overlay,1,0,85,0\n\
         animation0.pattern1,insert,1\nanimation0.keyframe,戻ってから右へ2割\n\
         animation1.interval,bind\nanimation1.pattern0,overlay,2,0,30,0\n",
    ) + &single(1, "dot.png")
        + &single(2, "arm.png");
    // 85〜95 の点だけなら幅 10 で 30 + 0.48 × (30 - 2) = 43.4、腕も出ると幅 65 で 30 + 0.48 × (30 - 13) = 38.2。
    assert_eq!(margin(&text), [0, 0, 39, 0]);
    let still = PatternState::default();
    for binds in [&[0][..], &[0, 1]] {
        let short = shortage_with(&scene(&text), 0, binds, &still, &fine_times());
        assert_eq!(short, None, "{binds:?}");
    }
}

#[test]
fn the_center_of_a_group_moves_between_one_picture_and_all_of_them() {
    let group = |motion: &str| {
        on_body(&format!(
            "animation0.interval,bind\nanimation0.pattern0,overlay,1,0,0,0\n\
             animation0.pattern1,overlay,1,0,60,0\nanimation0.keyframe,{motion}\n"
        )) + &single(1, "arm.png")
    };
    let reach = |text: &str| {
        let scene = scene(text);
        Walk::new(&scene.world, &scene.atlas, 20.0).reach(0)
    };
    // 中心は 20（1 枚目だけ）・80（2 枚目だけ）・50（両方）。80 から見た左の端は 80 - 2 × 80。
    let grown = reach(&group("倍に伸びる"));
    assert_moved(grown, [Some(-80.0), Some(-5.0), Some(180.0), Some(15.0)]);
    // 中心が範囲の外（幅の 2 倍の右）に在ると、全部が重なるときが一番遠い。
    let far = reach(&group("倍に伸びる,--transform-origin,200%,0"));
    assert_moved(far, [Some(-200.0), None, Some(120.0), Some(20.0)]);
}

#[test]
fn a_group_that_shrinks_reaches_for_the_farthest_of_its_centers() {
    // 点 -60〜-50・10〜20・30〜40。中心は一番左で -55、一番右で 35。
    let text = on_body(
        "animation0.interval,bind\nanimation0.pattern0,overlay,1,0,-60,50\n\
         animation0.pattern1,overlay,1,0,10,50\nanimation0.pattern2,overlay,1,0,30,50\n\
         animation0.keyframe,半分に縮む\n",
    ) + &single(1, "dot.png");
    let scene = scene(&text);
    let got = Walk::new(&scene.world, &scene.atlas, 20.0).reach(0);
    assert_moved(got, [Some(-55.0), None, Some(35.0), None]);
    let short = shortage_with(&scene, 0, &[0], &PatternState::default(), &TIMES);
    assert_eq!(short, None);
}

#[test]
fn motions_of_a_group_a_part_and_the_surface_itself_add_up() {
    let text = on_body("element1,overlay,2,0,0,--keyframe,左へ30\nkeyframe,左へ30\n")
        + "surface2\n{\nanimation0.interval,random,4\nanimation0.pattern0,overlay,1,0,0,0\n\
         animation0.keyframe,左へ30\nkeyframe,左へ30\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0,--keyframe,左へ30\nkeyframe,左へ30\n}\n";
    // 腕・サーフェス 1・まとまり・サーフェス 2・element1・サーフェス 0 の 6 つ。
    assert_eq!(margin(&text), [180, 0, 0, 0]);
    let mut pattern = PatternState::default();
    pattern.set_part(2, 0, frame(1, 0, 0));
    assert_eq!(shortage_with(&scene(&text), 0, &[], &pattern, &TIMES), None);
}

#[test]
fn a_group_also_moves_imported_pictures_and_inserted_groups() {
    let imported = on_body(
        "animation0.interval,random,4\nanimation0.pattern0,import,arm.png,0,-10,0\n\
         animation0.keyframe,左へ30\n",
    );
    assert_eq!(margin(&imported), [40, 0, 0, 0]);
    let taken = scene(&imported);
    let table = taken.world.import_table();
    let picture = *table.sheets.keys().next().expect("取り込んだ絵");
    let mut pattern = PatternState::default();
    let (x, y) = (-10, 0);
    pattern.set_import(0, ImportFrame { picture, x, y });
    assert_eq!(shortage_with(&taken, 0, &[], &pattern, &TIMES), None);

    // 差し込まれた 1 は、自分の動きの後に、差し込んだ 0 の動きでも動く。
    let inserted = on_body(
        "animation0.interval,bind\nanimation0.pattern0,insert,1\nanimation0.keyframe,左へ30\n\
         animation1.interval,bind\nanimation1.pattern0,overlay,1,0,0,0\nanimation1.keyframe,左へ30\n",
    ) + &single(1, "arm.png");
    assert_eq!(margin(&inserted), [60, 0, 0, 0]);
    let both = &[0, 1];
    let still = PatternState::default();
    assert_eq!(
        shortage_with(&scene(&inserted), 0, both, &still, &TIMES),
        None
    );
}

#[test]
fn a_base_pattern_is_measured_where_it_is_drawn() {
    // `base` のコマは X,Y を使わず、サーフェスの左上に描く。
    let text = on_body(
        "animation0.interval,random,4\nanimation0.pattern0,base,1,0,500,500\n\
         animation0.keyframe,左へ30\n",
    ) + &single(1, "plate.png");
    assert_eq!(margin(&text), [30, 0, 0, 0]);
}

/// `base` のコマが出ている間は、element の点が消えて、まとまりの中心が左へ寄る。
#[test]
fn a_group_is_measured_with_the_elements_inside_replaced_by_a_base_too() {
    let text = on_body(
        "animation0.interval,random,4\nanimation0.pattern0,overlay,1,0,0,50\n\
         animation0.keyframe,半分に縮む\n",
    ) + "surface1\n{\nelement0,overlay,dot.png,100,0\nanimation0.interval,random,4\n\
         animation0.pattern0,base,2,0,0,0\n}\n\
         surface2\n{\nelement0,overlay,dot.png,0,0\nelement1,overlay,dot.png,40,0\n}\n";
    let shown = scene(&text);
    let mut pattern = PatternState::default();
    pattern.set(0, frame(1, 0, 50));
    let method = ComposeMethod::Base;
    pattern.set_part(
        1,
        0,
        PatternFrame {
            method,
            ..frame(2, 0, 0)
        },
    );
    let short = shortage_with(&shown, 0, &[], &pattern, &TIMES);
    assert_eq!(short, None);
    // 点 0〜10 と 40〜50 だけなら中心は 25、点 100〜110 だけなら 105。
    let got = Walk::new(&shown.world, &shown.atlas, 20.0).reach(0);
    assert_moved(got, [Some(25.0), None, Some(105.0), None]);
}

/// 中のアニメーションが出ていない間は、まとまりが小さく、中心も寄っている。
#[test]
fn a_group_is_measured_with_the_animations_inside_hidden_too() {
    let text = on_body(
        "animation0.interval,random,4\nanimation0.pattern0,overlay,1,0,0,50\n\
         animation0.keyframe,倍に伸びる,--transform-origin,100%,0\n",
    ) + "surface1\n{\nelement0,overlay,dot.png,50,0\nanimation0.interval,random,4\n\
         animation0.pattern0,overlay,2,0,60,0\n}\n"
        + &single(2, "arm.png");
    let shown = scene(&text);
    // 点 50〜60 だけなら中心は 60、中の腕 60〜100 が出ると 100。
    let mut pattern = PatternState::default();
    pattern.set(0, frame(1, 0, 50));
    for inside in [false, true] {
        if inside {
            pattern.set_part(1, 0, frame(2, 60, 0));
        }
        let short = shortage_with(&shown, 0, &[], &pattern, &TIMES);
        assert_eq!(short, None, "中が出ている: {inside}");
    }
    let got = Walk::new(&shown.world, &shown.atlas, 20.0).reach(0);
    assert_moved(got, [Some(0.0), None, Some(140.0), Some(70.0)]);
}
