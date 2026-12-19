//! 作業領域の変化を契機とする現寸での再スナップ
//! の決定論テスト。
//!
//! 拡大率が変わらず作業領域だけが変わったとき（タスクバーを隠す・位置を変える・多段の表示
//! 切替）は `Changed<DPI>` が 1 件も立たず、拡大率の相は何もしない。再スナップが無いと赤になる対テストと、
//! 随伴の同一フレームの追従・定常フレームの書込 0 は `frame_transition_branch_tests.rs` が
//! 拡大率 96・120・192 で持つ。ここが持つのは、同一表の零件・隣接モニタだけの変化・
//! 吸着の向きごとの沿い直しと `free` の除外・拡大率の相との合流と置き場である。
//!
//! # 零件の主張には陽性の対を置く
//!
//! 零件の主張は再スナップを丸ごと無操作にしても恒真で通るので、**同じ駆動口
//! （`FrameHarness::run_placement_phases`）が陽性側でも効くことを同じテスト本体の中で**
//! 続けて固定する（[`an_unchanged_monitor_table_drives_no_resnap_while_a_changed_one_does`]／
//! [`a_change_that_moves_only_the_neighbor_monitor_writes_no_windows`]）。

use areka_placement::diag::WindowKind;
use areka_placement::follow::Anchored;
use areka_placement::resolver::{Anchor, RectPx};

use super::test_support::{
    FakeReports, FrameHarness, pos_of, s2_monitors_with_neighbor_work_area,
    s2_monitors_with_work_area, s2_neighbor_work_area, s2_taskbar_hidden_work_area,
    s2_work_area_for_dpi, size_of,
};
use super::transition_test_support::{settle_at, writes_for};

/// 本ファイルが回す拡大率。**遷移の間ずっと動かさない**——動かすと拡大率の相が窓を書いて
/// しまい、「作業領域だけが変わった」という主題が読めなくなる。
const STEADY_DPI: u16 = 96;

/// 拡大率が動く側の水準（拡大率の相との合流を見る 1 件だけが使う）。
const OTHER_DPI: u16 = 192;

/// 当該スコープのキャラ窓の接地点 Y（下端）。
fn ground_y(harness: &FrameHarness, scope: usize) -> i32 {
    harness.ground_point(scope).1
}

/// タスクバーを隠す構成変更を実行時のモニタ表へ流し込む（拡大率は据え置き）。
fn hide_the_taskbar(harness: &mut FrameHarness) {
    harness.set_monitor_table(s2_monitors_with_work_area(
        STEADY_DPI,
        s2_taskbar_hidden_work_area(STEADY_DPI),
    ));
}

// ---------------------------------------------------------------------------
// 探針の非退化
// ---------------------------------------------------------------------------

/// **探針の非退化**の自己検査: タスクバーを隠す構成変更が実際に作業領域下端を動かす。
///
/// 合成レイアウトが「隠しても下端が同じ」へ縮退したら、再スナップの欠落はどの探針値でも
/// 観測できず、ここのテストは「何も起きないから通る」空虚な緑になる。
#[test]
fn hiding_the_taskbar_really_moves_the_work_area_bottom() {
    let visible = s2_work_area_for_dpi(STEADY_DPI).bottom;
    let hidden = s2_taskbar_hidden_work_area(STEADY_DPI).bottom;
    assert_ne!(
        visible, hidden,
        "探針が退化している: タスクバーの表示切替で作業領域下端が動かない"
    );
}

// ---------------------------------------------------------------------------
// 零件の主張と、その陽性の対（同じ駆動口・同じテスト本体）
// ---------------------------------------------------------------------------

/// 零件の主張⑴「同一表なら書込 0」と、その**陽性の対**を 1 本の本体で続けて固定する。
///
/// 前半: 表を触らずにフレームを進めても、同期段は差し替えを返さず（`None`）再スナップは
/// そもそも走らない＝窓書込 0。
/// 後半: **同じ駆動口**へ変化した表を渡せば書込が出る。前半だけだと、駆動が死んでいても
/// 再スナップを丸ごと無操作にしても緑になる。
#[test]
fn an_unchanged_monitor_table_drives_no_resnap_while_a_changed_one_does() {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, STEADY_DPI);

    // 前半（零件）: 表は据え置き。
    harness.advance_frame();
    let change = harness.run_placement_phases(&mut source);
    assert!(
        change.is_none(),
        "表に変化が無いのに同期段が差し替えを報告している"
    );
    let writes = harness.drain_writes();
    assert!(
        writes.is_empty(),
        "同一表のフレームで窓書込が出ている: {writes:?}"
    );

    // 後半（陽性の対）: 同じ駆動口・同じハーネスで表だけを動かす。
    hide_the_taskbar(&mut harness);
    harness.advance_frame();
    let change = harness.run_placement_phases(&mut source);
    assert!(
        change.is_some(),
        "表を動かしたのに同期段が差し替えを報告しない（駆動が死んでいる）"
    );
    assert!(
        !harness.drain_writes().is_empty(),
        "作業領域が動いたのに窓書込が 1 件も出ない（再スナップが効いていない）"
    );
}

/// 窓ごとの側の零件の主張——**自分の作業領域が動いていない窓は再射影そのものを行わない**
/// ——と、その陽性の対。
///
/// 前半は隣接モニタ（ゴースト窓が決して居ない側）の作業領域だけを動かす。表そのものは
/// 変わるので同期段は差し替えを報告する（＝駆動は生きている）が、窓書込は 0 でなければ
/// ならない。この形にすると「同期段が発火していないから 0 だった」という逃げ道が塞がる。
#[test]
fn a_change_that_moves_only_the_neighbor_monitor_writes_no_windows() {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, STEADY_DPI);

    // 前半（零件）: 隣接モニタの作業領域だけを動かす。
    let neighbor = s2_neighbor_work_area();
    harness.set_monitor_table(s2_monitors_with_neighbor_work_area(
        STEADY_DPI,
        RectPx {
            bottom: neighbor.bottom - 40,
            ..neighbor
        },
    ));
    harness.advance_frame();
    assert!(
        harness.run_placement_phases(&mut source).is_some(),
        "前提が崩れている: 隣接モニタの変化でも表は作り直されるはず"
    );
    let writes = harness.drain_writes();
    assert!(
        writes.is_empty(),
        "自分の作業領域が動いていない窓を書き直している: {writes:?}"
    );
    assert_eq!(
        ground_y(&harness, 0),
        s2_work_area_for_dpi(STEADY_DPI).bottom,
        "隣接モニタの変化で接地点が動いている"
    );

    // 後半（陽性の対）: 同じ駆動口でゴーストの居るモニタを動かす。
    hide_the_taskbar(&mut harness);
    harness.advance_frame();
    harness.run_placement_phases(&mut source);
    assert!(
        !harness.drain_writes().is_empty(),
        "自分の作業領域が動いたのに書き直されない"
    );
}

/// 位置固定（Free）のキャラ窓は作業領域が変わっても動かない。
/// 同じフレームの下端吸着窓が書かれることを対に置き、駆動の生存を同じ本体で示す。
#[test]
fn a_free_anchored_char_window_is_left_alone_while_a_bottom_anchored_one_moves() {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, STEADY_DPI);

    let char1 = harness.char_window(1);
    harness
        .world
        .entity_mut(char1)
        .insert(Anchored(Anchor::Free));
    let free_pos = pos_of(&harness.world, char1).expect("char 位置がある");

    hide_the_taskbar(&mut harness);
    harness.advance_frame();
    harness.run_placement_phases(&mut source);

    let writes = harness.drain_writes();
    assert!(
        writes_for(&writes, 1, WindowKind::Char).is_empty(),
        "位置固定（Free）のキャラ窓を再スナップが動かしている: {writes:?}"
    );
    assert_eq!(
        pos_of(&harness.world, char1).expect("char 位置がある"),
        free_pos,
        "位置固定のキャラ窓の位置が変わっている"
    );
    assert_eq!(
        writes_for(&writes, 0, WindowKind::Char).len(),
        1,
        "同じフレームの下端吸着窓が書かれていない（駆動が死んでいる）: {writes:?}"
    );
}

// ---------------------------------------------------------------------------
// 置き場（拡大率の相の後・同一フレーム）
// ---------------------------------------------------------------------------

/// 拡大率と作業領域が**同時に**動いたフレームで、キャラ窓の書込は 1 回のままである
/// （相が既に書き終えた窓は同値のため書込を出さない）。
///
/// 再スナップは相の**後**に置かれるので、相が新しい下端へ書き終えた窓に対しては導出値が
/// 現在値と一致し、`resize_window_to` のべき等 skip が書込ゼロで抜ける。相の**前**に置くと
/// 旧下端へ書いてから相が書き直す 2 段書込になる。
#[test]
fn a_window_already_written_by_the_scale_phase_is_not_written_again_in_the_same_frame() {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, STEADY_DPI);

    // OS 設定の拡大率変更（作業領域も同時に動く）。作業領域源は触らない——実行時のモニタ表
    // から作り直すのが同期段の仕事である。
    harness.set_monitor_table_for_dpi(OTHER_DPI);
    harness.set_window_dpi(OTHER_DPI);
    harness.advance_frame();
    harness.run_placement_phases(&mut source);

    let writes = harness.drain_writes();
    assert_eq!(
        writes_for(&writes, 0, WindowKind::Char).len(),
        1,
        "拡大率と作業領域が同時に動いたフレームでキャラ窓の書込が 1 回になっていない: {writes:?}"
    );
    assert_eq!(
        ground_y(&harness, 0),
        s2_work_area_for_dpi(OTHER_DPI).bottom,
        "接地点が新しい水準の作業領域下端に載っていない"
    );
}

/// 再スナップの呼出は本番でも拡大率の相の**後**に置かれている。
///
/// 順序そのものは上のテストが挙動で示すが、あちらはハーネスの駆動口が順に呼ぶ形ゆえ、
/// 本番の相順が入れ替わっても赤にならない。担い手は `frame.rs` の呼出順そのものなので、
/// その形を本文で名指しする（同期段が相より前であることは兄弟のテストが持つ）。
#[test]
fn the_resnap_is_called_after_the_scale_phase_in_the_frame_system() {
    let code = include_str!("frame.rs");
    let dpi = code
        .find("run_dpi_phase(wiring, seat, world)")
        .expect("拡大率の相の呼出が frame.rs に無い");
    let resnap = code
        .find("work_area_sync::resnap_for_work_area_change(")
        .expect("作業領域再スナップの呼出が frame.rs に無い");
    assert!(
        dpi < resnap,
        "再スナップが拡大率の相より前に置かれている（旧下端へ書いてから相が書き直す 2 段書込）"
    );
    let reconcile = code
        .find("reconcile_reported_sizes(&mut wiring.presenter, seat, world)")
        .expect("報告寸の突合の呼出が frame.rs に無い");
    assert!(
        resnap < reconcile,
        "再スナップが報告寸の突合より後に置かれている（拡大率の相の直後・報告寸の突合の前という置き場と食い違う）"
    );
}

/// タスクバーの幅（＝隠したときに作業領域下端が伸びる量）。合成レイアウトから導く。
fn taskbar_thickness() -> i32 {
    s2_taskbar_hidden_work_area(STEADY_DPI).bottom - s2_work_area_for_dpi(STEADY_DPI).bottom
}

/// スコープ 1 のキャラ窓へ `anchor` を付け、作業領域を `moved` へ差し替えたフレームを 1 つ回す。
///
/// 戻り値はスコープ 1 のキャラ窓の差し替え後の左上と、同じフレームのスコープ 0（下端吸着）の書込の数。
fn resnap_with_anchor(anchor: Anchor, moved: RectPx) -> (FrameHarness, i32, i32, usize) {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, STEADY_DPI);

    let char1 = harness.char_window(1);
    harness.world.entity_mut(char1).insert(Anchored(anchor));

    harness.set_monitor_table(s2_monitors_with_work_area(STEADY_DPI, moved));
    harness.advance_frame();
    harness.run_placement_phases(&mut source);

    let writes = harness.drain_writes();
    let bottom_writes = writes_for(&writes, 0, WindowKind::Char).len();
    let pos = pos_of(&harness.world, char1).expect("char 位置がある");
    (harness, pos.x, pos.y, bottom_writes)
}

/// 上端吸着のキャラ窓は新しい作業領域の上端へ沿い直す（下端吸着の窓は新しい下端へ）。
///
/// タスクバーを上辺へ移す構成で問う——上端も下端も動くので、両方の窓が同じフレームで書かれる。
#[test]
fn a_top_anchored_char_window_follows_the_new_top_edge_with_the_bottom_one() {
    let visible = s2_work_area_for_dpi(STEADY_DPI);
    let on_top = RectPx {
        top: visible.top + taskbar_thickness(),
        bottom: s2_taskbar_hidden_work_area(STEADY_DPI).bottom,
        ..visible
    };
    assert_ne!(
        on_top.top, visible.top,
        "探針が退化している: 上端が動いていない"
    );

    let (harness, _, y, bottom_writes) = resnap_with_anchor(Anchor::Top, on_top);
    assert_eq!(y, on_top.top, "上端吸着の窓が新しい上端に沿っていない");
    assert_eq!(
        bottom_writes, 1,
        "同じフレームの下端吸着窓が書かれていない（駆動が死んでいる）"
    );
    assert_eq!(
        ground_y(&harness, 0),
        on_top.bottom,
        "下端吸着窓の接地点が新しい作業領域下端に載っていない"
    );
}

/// 左端吸着のキャラ窓は新しい作業領域の左端へ沿い直す（タスクバーを左辺へ移す）。
#[test]
fn a_left_anchored_char_window_follows_the_new_left_edge() {
    let visible = s2_work_area_for_dpi(STEADY_DPI);
    let on_left = RectPx {
        left: visible.left + taskbar_thickness(),
        bottom: s2_taskbar_hidden_work_area(STEADY_DPI).bottom,
        ..visible
    };
    assert_ne!(
        on_left.left, visible.left,
        "探針が退化している: 左端が動いていない"
    );

    let (_, x, _, bottom_writes) = resnap_with_anchor(Anchor::Left, on_left);
    assert_eq!(x, on_left.left, "左端吸着の窓が新しい左端に沿っていない");
    assert_eq!(bottom_writes, 1, "同じフレームの下端吸着窓が書かれていない");
}

/// 右端吸着のキャラ窓は新しい作業領域の右端へ沿い直す（タスクバーを右辺へ移す）。
#[test]
fn a_right_anchored_char_window_follows_the_new_right_edge() {
    let visible = s2_work_area_for_dpi(STEADY_DPI);
    let on_right = RectPx {
        right: visible.right - taskbar_thickness(),
        bottom: s2_taskbar_hidden_work_area(STEADY_DPI).bottom,
        ..visible
    };
    assert_ne!(
        on_right.right, visible.right,
        "探針が退化している: 右端が動いていない"
    );

    let (harness, x, _, bottom_writes) = resnap_with_anchor(Anchor::Right, on_right);
    let width = size_of(&harness.world, harness.char_window(1))
        .expect("char 寸がある")
        .width;
    assert_eq!(
        x + width,
        on_right.right,
        "右端吸着の窓が新しい右端に沿っていない"
    );
    assert_eq!(bottom_writes, 1, "同じフレームの下端吸着窓が書かれていない");
}
