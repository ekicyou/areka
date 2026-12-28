//! 区間の頭（`held_since`）と起点の式（`origin_of`）の決定論テスト。
//!
//! 辺の述語は 3 つ: 着せ替えの先（コマでない）・`always` の経過 0 の先（載っていない）・
//! コマの先（そのコマが指す面）。

use super::*;
use std::num::NonZeroU32;

use dola::time::testing::{at_ms, ms};

use crate::table::{LapLength, LoopFrame, LoopTrigger};
use crate::test_support::draw_frame;

const PART: Option<PartKey> = Some(PartKey::Surface(5));

fn anim(id: u32, trigger: LoopTrigger, frames: &[(i64, u32)]) -> LoopAnimation {
    LoopAnimation {
        id,
        gate: id,
        trigger,
        needs_bind: false,
        once_first: false,
        hover: None,
        options: Default::default(),
        frames: frames.iter().map(|&(s, w)| draw_frame(s, ms(w))).collect(),
    }
}

fn random(id: u32, frames: &[(i64, u32)]) -> LoopAnimation {
    anim(id, LoopTrigger::Random { k: 1 }, frames)
}

fn always_of(id: u32, period: u32, laps: Option<u32>, frames: &[(i64, u32)]) -> LoopAnimation {
    let laps = laps.map(|n| NonZeroU32::new(n).expect("正"));
    anim(
        id,
        LoopTrigger::Always {
            lap: LapLength::Fixed(ms(period)),
            laps,
        },
        frames,
    )
}

/// 1000 に始めると: [1000,1100) 載っていない・[1100,1200) 10・[1200,1300) 11・1300 から `-1` で止まる。
fn play() -> LoopAnimation {
    random(1, &[(10, 100), (11, 100), (-1, 100)])
}

/// 周 300。1000 に始めると周ごとに: [+0,+100) 経過 0 のコマ（載っていない）・[+100,+200) 21・
/// [+200,+300) `-1`（消えている）。
fn always() -> LoopAnimation {
    always_of(2, 300, None, &[(20, 0), (21, 100), (-1, 100)])
}

fn bind(v: CellView) -> bool {
    matches!(v, CellView::Rest | CellView::Blank)
}

fn always_rest(v: CellView) -> bool {
    v == CellView::Rest
}

fn frame_to(anim: &LoopAnimation, surface: i64) -> impl Fn(CellView) -> bool + '_ {
    move |v| matches!(v, CellView::Frame(d) if anim.frames[d].surface_id == surface)
}

fn any_frame(v: CellView) -> bool {
    matches!(v, CellView::Frame(_))
}

fn play_from(ms: i64) -> Option<CellClock> {
    Some(CellClock::Play {
        started_at: at_ms(ms),
        pace: crate::pace::Pace::REST,
    })
}

fn always_from(ms: i64) -> Option<CellClock> {
    Some(CellClock::Always {
        started_at: at_ms(ms),
        pace: crate::pace::Pace::REST,
    })
}

fn replaced(animation: u32, prior: Option<CellClock>, prior_view: CellView, at: i64) -> Replaced {
    Replaced {
        level: PART,
        animation,
        prior,
        prior_view,
        at: at_ms(at),
    }
}

fn history(entries: &[Replaced]) -> CellHistory {
    let mut h = CellHistory::default();
    for &r in entries {
        h.push(r);
    }
    h
}

fn since(
    anim: &LoopAnimation,
    clock: Option<CellClock>,
    history: &CellHistory,
    now: i64,
    holds: impl Fn(CellView) -> bool,
) -> Option<TimePoint> {
    held_since(anim, clock, history, PART, at_ms(now), holds)
}

fn none() -> CellHistory {
    CellHistory::default()
}

// ── 再生の時計 ───────────────────────────────────────────────────────────────

#[test]
fn play_clock_without_history_walks_back_over_frame_boundaries() {
    let a = play();
    let clock = play_from(1000);
    assert_eq!(
        since(&a, clock, &none(), 1250, frame_to(&a, 11)),
        Some(at_ms(1200))
    );
    assert_eq!(
        since(&a, clock, &none(), 1150, frame_to(&a, 10)),
        Some(at_ms(1100)),
        "先頭の待ちの間は載っていない"
    );
    assert_eq!(since(&a, clock, &none(), 1350, bind), Some(at_ms(1300)));
    assert_eq!(
        since(&a, clock, &none(), 1350, always_rest),
        Some(at_ms(1300))
    );
    assert_eq!(
        since(&a, clock, &none(), 1050, bind),
        None,
        "開始の前も時計が無く載っていない＝控えの外まで成り立つ"
    );
}

#[test]
fn play_clock_with_history_continues_into_the_replaced_clock() {
    // 1050 に始めた再生（11 を出す）を 1100 に抽選が置き換えた。
    let a = random(3, &[(11, 0), (10, 100)]);
    let h = history(&[replaced(3, play_from(1050), CellView::Rest, 1100)]);
    assert_eq!(
        since(&a, play_from(1100), &h, 1150, frame_to(&a, 11)),
        Some(at_ms(1050)),
        "控えの前の時計の開始まで成り立つ"
    );

    // 1000 に始めて 1100 から 10 を出していた再生を 1300 に置き換えた。
    let h = history(&[replaced(3, play_from(1000), CellView::Rest, 1300)]);
    assert_eq!(
        since(&a, play_from(1300), &h, 1350, frame_to(&a, 11)),
        Some(at_ms(1300)),
        "控えの前の時計の境目で成り立たない"
    );

    // 保っていた 11 を 1000 の抽選が置き換えた。
    let h = history(&[replaced(3, None, CellView::Frame(0), 1000)]);
    assert_eq!(
        since(&a, play_from(1000), &h, 1050, frame_to(&a, 11)),
        None,
        "置き換えの前の見え方も成り立つ"
    );
    let h = history(&[replaced(3, None, CellView::Frame(1), 1000)]);
    assert_eq!(
        since(&a, play_from(1000), &h, 1050, frame_to(&a, 11)),
        Some(at_ms(1000))
    );
}

#[test]
fn play_restarted_after_a_gap_sees_the_empty_cell_between() {
    // 1000 に始めた再生が 1300 に `-1` で止まり、1500 に次の再生が始まった。
    let a = play();
    let h = history(&[replaced(1, play_from(1000), CellView::Rest, 1300)]);
    assert_eq!(
        since(&a, play_from(1500), &h, 1550, bind),
        Some(at_ms(1300))
    );
    assert_eq!(
        since(&a, play_from(1500), &h, 1550, always_rest),
        Some(at_ms(1300))
    );
}

#[test]
fn cell_emptied_by_minus_one_holds_since_the_stop_frame() {
    // 1350 の評価で、1300 に `-1` に着いた再生を外した。
    let a = play();
    let h = history(&[replaced(1, play_from(1000), CellView::Rest, 1350)]);
    assert_eq!(since(&a, None, &h, 1400, bind), Some(at_ms(1300)));
    assert_eq!(since(&a, None, &h, 1400, always_rest), Some(at_ms(1300)));
    assert_eq!(
        since(&a, None, &h, 1400, frame_to(&a, 11)),
        Some(at_ms(1400)),
        "今成り立っていなければ今の時刻"
    );
}

// ── `always` の時計 ─────────────────────────────────────────────────────────

#[test]
fn always_clock_without_history_crosses_lap_boundaries() {
    let a = always();
    let clock = always_from(1000);
    assert_eq!(
        since(&a, clock, &none(), 1650, bind),
        Some(at_ms(1500)),
        "周の境目 1600 をまたいで消えている間も成り立つ"
    );
    assert_eq!(
        since(&a, clock, &none(), 1650, always_rest),
        Some(at_ms(1600))
    );
    assert_eq!(
        since(&a, clock, &none(), 1450, frame_to(&a, 21)),
        Some(at_ms(1400))
    );
    assert_eq!(
        since(&a, clock, &none(), 1000 + 50 * 300 + 50, bind),
        Some(at_ms(1000 + 49 * 300 + 200)),
        "多くの周の後でも直前の周の境目"
    );
    assert_eq!(
        since(&a, clock, &none(), 1050, always_rest),
        None,
        "1 周目の頭から載っていない"
    );
}

#[test]
fn always_clock_holding_every_later_lap_is_decided_by_the_first_lap() {
    // 周 200: 1 周目は [+0,+100) 載っていない・[+100,+200) 20。2 周目からは [+0,+100) 前の周の 21。
    let a = always_of(6, 200, None, &[(20, 100), (21, 100)]);
    assert_eq!(
        since(
            &a,
            always_from(1000),
            &none(),
            1000 + 10 * 200 + 150,
            any_frame
        ),
        Some(at_ms(1100))
    );

    // 回数 2: 1400 から 21 のまま。
    let a = always_of(6, 200, Some(2), &[(20, 100), (21, 100)]);
    assert_eq!(
        since(&a, always_from(1000), &none(), 6000, any_frame),
        Some(at_ms(1100))
    );
    assert_eq!(
        since(&a, always_from(1000), &none(), 6000, frame_to(&a, 21)),
        Some(at_ms(1400)),
        "回数を終えた後の最後のコマ"
    );
}

#[test]
fn always_clock_with_history() {
    let a = always();
    // 1250 の評価で `always` の時計を外した（欄は載っていない）。
    let h = history(&[replaced(2, always_from(1000), CellView::Rest, 1250)]);
    assert_eq!(since(&a, None, &h, 1300, always_rest), Some(at_ms(1250)));
    assert_eq!(since(&a, None, &h, 1300, bind), Some(at_ms(1200)));

    // 400 に始めた時計を 1000 に始め直した。
    let h = history(&[replaced(2, always_from(400), CellView::Rest, 1000)]);
    assert_eq!(
        since(&a, always_from(1000), &h, 1050, bind),
        Some(at_ms(900)),
        "控えの前の時計の消えている間も成り立つ"
    );

    // 保っていた見え方を 1000 に始めた `always` が置き換えた。
    let h = history(&[replaced(2, None, CellView::Rest, 1000)]);
    assert_eq!(since(&a, always_from(1000), &h, 1050, always_rest), None);
    let h = history(&[replaced(2, None, CellView::Frame(0), 1000)]);
    assert_eq!(
        since(&a, always_from(1000), &h, 1050, always_rest),
        Some(at_ms(1000))
    );

    // 始めたばかりの `always` は経過 0 のコマ（載っていない）なので、コマの先は今の時計の中で切れる。
    let h = history(&[replaced(2, always_from(400), CellView::Rest, 1000)]);
    assert_eq!(
        since(&a, always_from(1000), &h, 1150, frame_to(&a, 21)),
        Some(at_ms(1100))
    );
    let h = history(&[replaced(2, None, CellView::Frame(1), 1000)]);
    assert_eq!(
        since(&a, always_from(1000), &h, 1150, frame_to(&a, 21)),
        Some(at_ms(1100)),
        "前に 21 を保っていても開始の経過 0 で切れる"
    );
}

// ── 末尾で保っている時計 ─────────────────────────────────────────────────────

#[test]
fn holding_clock_without_history_holds_beyond_the_history() {
    let a = random(4, &[(10, 100), (11, 100)]);
    let clock = Some(CellClock::Holding { frame_index: 1 });
    assert_eq!(since(&a, clock, &none(), 1300, frame_to(&a, 11)), None);
    assert_eq!(
        since(&a, clock, &none(), 1300, bind),
        Some(at_ms(1300)),
        "コマを保っている間はコマでないが成り立たない"
    );
    assert_eq!(
        since(&a, clock, &none(), 1300, always_rest),
        Some(at_ms(1300))
    );
}

#[test]
fn holding_clock_right_after_reaching_the_end() {
    // 1000 に始めた再生が 1200 に末尾に着き、1250 の評価で保つ時計へ移った。
    let a = random(4, &[(10, 100), (11, 100)]);
    let clock = Some(CellClock::Holding { frame_index: 1 });
    let h = history(&[replaced(4, play_from(1000), CellView::Rest, 1250)]);
    assert_eq!(
        since(&a, clock, &h, 1260, frame_to(&a, 11)),
        Some(at_ms(1200))
    );
    assert_eq!(since(&a, clock, &h, 1260, any_frame), Some(at_ms(1100)));
    assert_eq!(
        since(&a, clock, &h, 1260, bind),
        Some(at_ms(1260)),
        "コマを保っている間はコマでないが成り立たない"
    );
    assert_eq!(since(&a, clock, &h, 1260, always_rest), Some(at_ms(1260)));
}

#[test]
fn holding_clock_without_a_drawn_frame_crosses_the_record() {
    // 働きのコマだけの再生は描くコマが無く、保っている間も載っていない。
    let inert = LoopFrame {
        act: crate::table::FrameAct::Inert,
        ..draw_frame(0, ms(100))
    };
    let a = LoopAnimation {
        id: 7,
        gate: 7,
        trigger: LoopTrigger::Random { k: 1 },
        needs_bind: false,
        once_first: false,
        hover: None,
        options: Default::default(),
        frames: vec![inert.clone(), inert],
    };
    let clock = Some(CellClock::Holding { frame_index: 1 });
    // 1000 に消えている見え方を置き換えて始めた再生が、1250 の評価で保つ時計へ移った。
    let h = history(&[
        replaced(7, None, CellView::Blank, 1000),
        replaced(7, play_from(1000), CellView::Rest, 1250),
    ]);
    assert_eq!(
        since(&a, clock, &h, 1260, always_rest),
        Some(at_ms(1000)),
        "控えの前の再生の開始まで成り立ち、その前の消えている見え方で切れる"
    );
    assert_eq!(
        since(&a, clock, &h, 1260, bind),
        None,
        "消えている見え方も成り立ち、控えの外へ続く"
    );
}

#[test]
fn record_later_than_the_newer_clock_start_is_cut_at_that_start() {
    // 1000 に始めた再生（[1000,1050) 11・[1050,1100) 10・1100 から 11）の控えは 1100 だが、
    // 今の再生は 1050 に始まった。[1050,1100) の前の時計の見え方は読まない。
    let a = random(8, &[(11, 0), (10, 50), (11, 50)]);
    let h = history(&[replaced(8, play_from(1000), CellView::Rest, 1100)]);
    assert_eq!(
        since(&a, play_from(1050), &h, 1080, frame_to(&a, 11)),
        Some(at_ms(1000))
    );
}

// ── 控え ─────────────────────────────────────────────────────────────────────

#[test]
fn history_of_other_cells_is_ignored_and_clear_empties_it() {
    let a = play();
    let mut h = history(&[
        Replaced {
            level: None,
            ..replaced(1, play_from(1000), CellView::Rest, 1350)
        },
        Replaced {
            level: Some(PartKey::Surface(6)),
            ..replaced(1, play_from(1000), CellView::Rest, 1350)
        },
        replaced(9, play_from(1000), CellView::Rest, 1350),
    ]);
    assert_eq!(since(&a, None, &h, 1400, bind), None);

    h.push(replaced(1, play_from(1000), CellView::Rest, 1350));
    assert_eq!(since(&a, None, &h, 1400, bind), Some(at_ms(1300)));

    h.clear();
    assert_eq!(since(&a, None, &h, 1400, bind), None);
}

// ── 起点の式 ─────────────────────────────────────────────────────────────────

#[test]
fn origin_is_the_latest_of_floor_parent_and_head() {
    let f = at_ms(1000);
    assert_eq!(origin_of(f, None, None), f);
    assert_eq!(origin_of(f, Some(at_ms(1200)), None), at_ms(1200));
    assert_eq!(origin_of(f, None, Some(at_ms(1100))), at_ms(1100));
    assert_eq!(
        origin_of(f, Some(at_ms(1200)), Some(at_ms(1300))),
        at_ms(1300)
    );
    assert_eq!(
        origin_of(f, Some(at_ms(1300)), Some(at_ms(1200))),
        at_ms(1300)
    );
    assert_eq!(origin_of(f, Some(at_ms(900)), Some(at_ms(800))), f);
}
