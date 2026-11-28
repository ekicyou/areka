//! 送りの写しで済ませる行の記録の決定論カウント檻（実 pump 通し）。
//!
//! `register_actor` → `present_frame` → `draw_stats` の実配線で、フレーム間の [`DrawStats`] の増分を
//! 検査する。時刻は常に注入（フレームの時刻）で実時間 sleep は使わない。`ViewboxExecutor` 単体の
//! 行の同期の檻は `viewbox_draw` の子の `viewbox_draw_sync_tests.rs` が持つ。
//!
//! 1. 内容・可視窓とも不変のフレームは全統計の増分が 0。
//! 2. あふれてスクロールするフレームは、入ってきた 1 行だけを記録して節を 1 つ足し、出ていった 1 行の節を
//!    1 つ消す。残る行は記録し直さず、行 TextLayout も作り直さない（増分は深さに依らず一定）。
//!
//! 全部の行を記録し直す形へ戻すと、スクロールフレームの記録の増分が可視行数（8）になって条件 2 が落ち、
//! 不変フレームでも記録し直すので条件 1 も落ちる。
//!
//! 幾何: 既定フォント（ＭＳ ゴシック 12px）の行送り 14（字の丈 12 ＋ 行間 2）・validrect＝画像全域
//! （区画 100×120）。行 i の下端 `i×14 + 12` ≤ 120 を満たす 8 行が可視で、行 8（下端 124）があふれて
//! 1 行ぶん（block_offset −14）スクロールする。ブロック軸の行寸は `font_height` 由来で DirectWrite の
//! 実測に依存しない。

#[path = "support/mod.rs"]
mod support;

use dola::time::testing::ms;
use support::present_at;
use support::{make_world_with_gpu, pump_until_idle, spawn_reserved_slot};

use std::cell::RefCell;
use std::rc::Rc;

use areka_emo_text::actor::{
    ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, spawn_emo_text,
};
use areka_emo_text::sink::EmoTextSink;
use areka_emo_text::state::TextLayerConfig;
use areka_emo_text::viewbox_draw::DrawStats;
use areka_parsers::balloon::BalloonModel;
use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TalkCue, TimeSpan};
use bevy_ecs::prelude::World;

/// テスト用 cue（共有の部品の間隔つき cue へ本ファイルの間隔を渡す）。
fn cue(actor: &str, at: TimeSpan, command: CueCommand) -> TalkCue {
    support::cue(actor, at, command, ms(0))
}

// ── 幾何定数（決定論・ブロック軸は整数格子） ──────────────────────────────────────────

/// バルーン画像原寸（image px・k=1.0 恒常ゆえ物理供給面と同値）。validrect＝画像全域。
const IMAGE: (u32, u32) = (100, 120);
/// 既定フォント高さ（image px・ＭＳ ゴシック 12px）。
const FONT_H: u32 = 12;
/// 行送りピッチ ＝ 字の丈 12 ＋ 行間 2 ＝ 14（block-axis・整数）。
const PITCH: u32 = 14;
/// 充填フレームで並べる可視行数（あふれ前の上限）。行 7 の下端は 110 ≤ 120、行 8 は 124 > 120。
const FILL_LINES: usize = 8;
/// 全 emit グリフが可視な注入時刻（reveal 時刻は ≤ 500ms）。フレーム間差にリビール進行が混ざらない。
const FULLY_REVEALED: TimeSpan = ms(100_000);
/// 各行 1 グリフの相異なる全角文字。
const LINE_GLYPHS: &[char] = &[
    'あ', 'い', 'う', 'え', 'お', 'か', 'き', 'く', 'け', 'こ', 'さ', 'し',
];

// 可視 FILL_LINES 行が validrect 高（IMAGE.1）へちょうど収まり、次の 1 行があふれることをコンパイル時に固定する。
const _: () = assert!((FILL_LINES as u32 - 1) * PITCH + FONT_H <= IMAGE.1);
const _: () = assert!(FILL_LINES as u32 * PITCH + FONT_H > IMAGE.1);

// ── テスト土台（headless GPU） ──

/// validrect＝画像全域・origin (0,0)・font 高さ 12・横書きの BalloonModel。折返し閾値は効かせない。
fn model() -> BalloonModel {
    support::geometry_model(
        (Some(0), Some(0)),
        (None, None),
        (Some(0), Some(IMAGE.1 as i32), Some(0), Some(IMAGE.0 as i32)),
        Some(FONT_H),
        None,
    )
}

/// 1 行（先頭行以外は先に改行マーカー）を emit する。全 cue は at=0ms・duration=0 で即時可視。
/// 行末尾に改行を付けず、行構造を「1 行 1 グリフ」に保つ。
fn emit_line(sink: &mut EmoTextSink, line_index: usize) {
    if line_index > 0 {
        sink.emit(cue("0", ms(0), CueCommand::NewLine { ratio: 1.0 }));
    }
    sink.emit(cue(
        "0",
        ms(0),
        CueCommand::Text(LINE_GLYPHS[line_index].to_string()),
    ));
}

/// フレーム提示。後続の `pump_until_idle` の drain handler が runtime を `try_borrow_mut` するので、借用を残さない。
fn present(runtime: &Rc<RefCell<TextLayerRuntime>>, world: &mut World, t: TimeSpan) {
    let mut rt = runtime.borrow_mut();
    present_at(&mut rt, world, t).expect("present_frame");
}

/// 装着済み actor の決定論観測統計。
fn stats(runtime: &Rc<RefCell<TextLayerRuntime>>, actor: &ActorKey) -> DrawStats {
    runtime
        .borrow()
        .draw_stats(actor)
        .expect("装着済み actor の draw_stats は Some")
}

// ══ 実 pump 通し: 入ってきた行だけを記録するカウント檻 ══════════

/// 2 つの統計の増分（行の記録・節の足し・節の消し・行 TextLayout の生成）。
fn delta(before: &DrawStats, after: &DrawStats) -> (u64, u64, u64, u64) {
    (
        after.line_records - before.line_records,
        after.line_spawns - before.line_spawns,
        after.line_despawns - before.line_despawns,
        after.line_layout_creations - before.line_layout_creations,
    )
}

/// 不変のフレームは全統計の増分 0、あふれて 1 行スクロールするフレームは入ってきた 1 行だけを記録して
/// 節を 1 つ足し 1 つ消し、確定行を記録し直さない・作り直さない。
#[test]
fn real_pump_scroll_records_only_the_entering_line_and_unchanged_frames_touch_nothing() {
    let mut world = make_world_with_gpu();
    let (window, slot) = spawn_reserved_slot(&mut world);

    let actor = ActorKey::from("0");
    let model = model();
    let binding = TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE);
    let resolved = ResolvedBalloonText::resolve(&model, binding.image_size);
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    runtime
        .borrow_mut()
        .register_actor(actor.clone(), binding, resolved);

    let (mut sink, _handle) = spawn_emo_text(Rc::clone(&runtime));

    // ── 充填: あふれ前の上限（8 行）を emit する ──
    for i in 0..FILL_LINES {
        emit_line(&mut sink, i);
    }
    pump_until_idle();

    // 初回装着: 可視 8 行をそれぞれ 1 度記録し、行の節を 8 つ足す。
    present(&runtime, &mut world, FULLY_REVEALED);
    let fill = stats(&runtime, &actor);
    let visible = FILL_LINES as u64;
    assert_eq!(
        delta(&DrawStats::default(), &fill),
        (visible, visible, 0, visible),
        "充填フレームは可視 {FILL_LINES} 行を 1 度ずつ記録し、節を {FILL_LINES} 足す: {fill:?}"
    );

    // ── 条件 1: 内容・可視窓とも不変（同一注入時刻・新規 cue なし）→ 全統計増分 0 ──
    present(&runtime, &mut world, FULLY_REVEALED);
    assert_eq!(
        delta(&fill, &stats(&runtime, &actor)),
        (0, 0, 0, 0),
        "不変のフレームは記録も節の足し消しも行 TextLayout の生成もしない"
    );

    // ── 条件 2: 行 8 を追記して 1 行あふれさせる ──
    let mut scroll = |line: usize, world: &mut World| {
        let before = stats(&runtime, &actor);
        emit_line(&mut sink, line);
        pump_until_idle();
        present(&runtime, world, FULLY_REVEALED);
        delta(&before, &stats(&runtime, &actor))
    };
    let first = scroll(FILL_LINES, &mut world);
    assert_eq!(
        first,
        (1, 1, 1, 1),
        "あふれ 1 行は入ってきた行だけを記録・生成し、節を 1 つ足して出ていった行の節を 1 つ消す（残る {} 行は送りの写しで済む）",
        FILL_LINES - 1
    );

    // ── スクロール後も同一注入時刻の再提示で全統計増分 0 ──
    let after_scroll = stats(&runtime, &actor);
    present(&runtime, &mut world, FULLY_REVEALED);
    assert_eq!(
        delta(&after_scroll, &stats(&runtime, &actor)),
        (0, 0, 0, 0),
        "スクロール後の不変フレームも全統計増分 0"
    );

    // ── 2 度目のあふれでも同じ計上（確定行を蓄積して記録し直すと深いほど増える） ──
    let second = scroll(FILL_LINES + 1, &mut world);
    assert_eq!(
        second, first,
        "スクロールの増分は深さに依らず一定: 1 度目 {first:?} / 2 度目 {second:?}"
    );

    sink.close();
    pump_until_idle();
}
