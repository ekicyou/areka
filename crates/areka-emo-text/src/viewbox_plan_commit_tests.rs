use super::{ScrollPlanner, ScrollState};
use crate::region::ScaleContract;
use crate::writing::WritingMode;

// ── 送りの位置の確定（目標位置の解決・確定・消去の要求・長い送りでドリフトしない） ──

/// 確定は目標位置へ追従し、消去の要求は確定で下りる（未確定の間は残る＝失敗フレーム再試行安全）。
#[test]
fn commit_position_follows_the_target_and_drops_the_clear_request() {
    let contract = ScaleContract::new(1.0, None);
    let mut planner = ScrollPlanner::new();
    let target = planner.resolve_position(-12.0, &contract);
    planner.commit_position(target);
    assert_eq!(planner.scroll_state().committed, -12);

    planner.request_clear();
    assert_eq!(
        planner.scroll_state(),
        ScrollState {
            pos: 0.0,
            committed: 0
        },
        "消去の要求で位置が初期化される"
    );
    assert!(planner.clear_pending(), "要求が立つ（確定するまで残る）");

    planner.commit_position(planner.resolve_position(0.0, &contract));
    assert!(!planner.clear_pending(), "確定で要求が下りる");
}

/// 横書き・縦書きの 3 方向で、解決した確定位置が正準表（横=負・vertical_rl=正・vertical_lr=負）の
/// 符号のまま確定へ素通しされる。
#[test]
fn commit_position_keeps_the_sign_of_every_writing_mode() {
    let contract = ScaleContract::new(1.0, None);
    for (mode, block_offset) in [
        (WritingMode::HorizontalTb, -13.0f32),
        (WritingMode::VerticalRl, 13.0),
        (WritingMode::VerticalLr, -13.0),
    ] {
        let mut planner = ScrollPlanner::new();
        planner.commit_position(planner.resolve_position(block_offset, &contract));
        assert_eq!(
            planner.scroll_state().committed,
            block_offset as i32,
            "{mode:?}"
        );
    }
}

/// 長い送りの列でも、確定位置が真位置（`block_offset × k`）からの**直接丸め**
/// （`committed == round(pos)`）に保たれ、`|committed − pos|` が常に ≤ 0.5 で累積ドリフトしない
/// ことを実証する。`k=1.0` は `committed == pos`。増分丸めの累積シミュレータを対照として
/// 併走させ、本檻が「直接丸め」と「増分丸め（ドリフトする）」を弁別できることを裏取る。
fn assert_long_scroll_is_drift_free(k: f32, step_sign: f32, steps: usize) {
    // 行単位スクロールの刻み＝文字の大きさ + 行間 2。刻みが 4 の倍数だと k=1.25 で真位置が
    // 常に整数になり、増分丸めが直接丸めと一致して末尾の負の対照が空振りするので、
    // 文字の大きさ 13（刻み 15・15 × 1.25 = 18.75）にしている。
    const PITCH: f32 = 15.0;
    let contract = ScaleContract::new(k, None);
    let mut planner = ScrollPlanner::new();

    let mut incremental: i64 = 0;
    let mut prev_pos = 0.0f32;
    let mut last_pos = 0.0f32;

    for n in 1..=steps {
        let block_offset = step_sign * n as f32 * PITCH;
        planner.commit_position(planner.resolve_position(block_offset, &contract));

        let state = planner.scroll_state();
        let pos = block_offset * k;
        assert_eq!(state.pos, pos, "step {n}: 真位置 = block_offset × k");
        assert_eq!(
            state.committed,
            pos.round() as i32,
            "step {n}: 確定位置 = round(真位置)（増分でなく直接丸め）"
        );
        assert!(
            (state.committed as f32 - state.pos).abs() <= 0.5,
            "step {n}: |committed − pos| ≤ 0.5（累積ドリフトなし）"
        );
        if k == 1.0 {
            assert_eq!(
                state.committed as f32, state.pos,
                "step {n}: k=1.0 では committed == pos（byte 一致の構造前提）"
            );
        }

        incremental += (pos - prev_pos).round() as i64;
        prev_pos = pos;
        last_pos = pos;
    }

    let final_committed = planner.scroll_state().committed as f32;
    assert!(
        (final_committed - last_pos).abs() <= 0.5,
        "直接丸めは最終真位置と ≤ 0.5（committed={final_committed} pos={last_pos}）"
    );
    if k != 1.0 {
        assert!(
            (incremental as f32 - last_pos).abs() > 1.0,
            "増分丸めは累積ドリフトする（対照 {incremental} vs 真位置 {last_pos}）——\
             本檻はそのドリフトを許さないことを検証している"
        );
    }
}

/// 横書き・非整数スケール（k=1.25）の長スクロール列でドリフトが起きない。
#[test]
fn long_scroll_horizontal_nonunit_scale_is_drift_free() {
    assert_long_scroll_is_drift_free(1.25, -1.0, 400);
}

/// 横書き・k=1.0 の長スクロール列では全ステップで committed == pos（byte 一致前提）。
#[test]
fn long_scroll_horizontal_unit_scale_keeps_committed_equal_to_pos() {
    assert_long_scroll_is_drift_free(1.0, -1.0, 400);
}

/// 縦書き（vertical_rl・正方向）・k=1.25 でも軸違いでドリフトなしが成立する。
#[test]
fn long_scroll_vertical_rl_nonunit_scale_is_drift_free() {
    assert_long_scroll_is_drift_free(1.25, 1.0, 400);
}
