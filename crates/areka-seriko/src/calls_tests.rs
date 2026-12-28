//! 働きのコマを時刻の順に当てる係の決定論テスト。再生の表は偽の表、選びは決め打った乱数。

use super::*;
use crate::table::{FrameWait, LapLength, LoopFrame, LoopTrigger};
use crate::test_support::draw_frame as draw;
use areka_emo_compose::ComposeMethod;
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::num::NonZeroU32;

/// 偽の再生の表（番号 → (開始, 当て終えた時刻)）と、表を引いた回数（仕事の量の目安）。
#[derive(Default)]
struct FakePlays(BTreeMap<u32, (TimePoint, Option<TimePoint>)>, Cell<usize>);

impl CallPlays for FakePlays {
    fn playing(&self, animation: u32) -> Option<(TimePoint, Option<TimePoint>)> {
        self.1.set(self.1.get() + 1);
        self.0.get(&animation).copied()
    }
    fn pace(&self, animation: u32) -> Option<crate::pace::Pace> {
        self.0
            .contains_key(&animation)
            .then_some(crate::pace::Pace::REST)
    }
    fn raise_acts_through(&mut self, now: TimePoint) {
        for p in self.0.values_mut() {
            p.1 = Some(p.1.map_or(now, |t| t.max(now)));
        }
    }
    fn start(&mut self, animation: u32, at: TimePoint) {
        self.0.insert(animation, (at, None));
    }
    fn stop(&mut self, animation: u32, _always: bool, _at: TimePoint) {
        self.0.remove(&animation);
    }
    fn each_playing(&self, f: impl FnMut(u32)) {
        self.0.keys().copied().for_each(f);
    }
}

impl FakePlays {
    fn playing_ids(&self) -> Vec<u32> {
        self.0.keys().copied().collect()
    }
}

fn plays(list: &[(u32, i64)]) -> FakePlays {
    FakePlays(
        list.iter().map(|&(id, s)| (id, (at_ms(s), None))).collect(),
        Cell::default(),
    )
}

fn frame(act: FrameAct, wait_ms: u32, x: i64, y: i64) -> LoopFrame {
    LoopFrame {
        surface_id: 10,
        picture: None,
        method: ComposeMethod::Overlay,
        act,
        wait: FrameWait::fixed(wait_ms),
        x,
        y,
    }
}

fn start(targets: &[u32], pick_one: bool) -> LoopFrame {
    let act = FrameAct::Start {
        targets: targets.into(),
        pick_one,
    };
    frame(act, 0, 0, 0)
}

fn stop(targets: &[u32], pick_one: bool) -> LoopFrame {
    let act = FrameAct::Stop {
        targets: targets.into(),
        pick_one,
    };
    frame(act, 0, 0, 0)
}

fn mv(wait_ms: u32, x: i64, y: i64) -> LoopFrame {
    frame(FrameAct::Move, wait_ms, x, y)
}

fn anim(id: u32, trigger: LoopTrigger, frames: Vec<LoopFrame>) -> LoopAnimation {
    LoopAnimation {
        id,
        gate: id,
        trigger,
        needs_bind: false,
        once_first: false,
        hover: None,
        options: Default::default(),
        frames,
    }
}

const RANDOM: LoopTrigger = LoopTrigger::Random { k: 1 };

/// 選びは常に `i` を返す。
fn fixed_pick(i: u32) -> LoopRng {
    Box::new(move |_| i)
}

fn run(table: &[LoopAnimation], p: &mut FakePlays, now_ms: i64) -> CallOutcome {
    run_calls(
        p,
        |id| table.iter().find(|a| a.id == id),
        at_ms(now_ms),
        &mut fixed_pick(0),
    )
}

/// 遅れた刻みでも、呼ばれた側は呼び出しの予定の時刻で始まり、頭の働きのコマも同じ刻みで当たる。
#[test]
fn late_tick_starts_target_at_scheduled_time() {
    let table = [
        anim(0, RANDOM, vec![draw(10, ms(100)), start(&[1], false)]),
        anim(
            1,
            LoopTrigger::CallOnly,
            vec![draw(20, ms(0)), mv(50, 3, 4)],
        ),
    ];
    let mut p = plays(&[(0, 0)]);
    let out = run(&table, &mut p, 350);
    assert_eq!(p.playing(1), Some((at_ms(100), Some(at_ms(350)))));
    assert_eq!(
        p.playing(0),
        Some((at_ms(0), Some(at_ms(350)))),
        "呼んだ側は止めない（3.4）"
    );
    assert_eq!(out.shift, Some((at_ms(150), 3, 4)));
}

/// 再生中の相手を呼ぶと、頭からやり直す。
#[test]
fn restarting_a_playing_target_restarts_from_head() {
    let table = [
        anim(0, RANDOM, vec![draw(10, ms(100)), start(&[1], false)]),
        anim(1, RANDOM, vec![mv(0, 7, 7), draw(20, ms(1000))]),
    ];
    let mut p = plays(&[(0, 0)]);
    p.0.insert(1, (at_ms(0), Some(at_ms(50))));
    let out = run(&table, &mut p, 120);
    assert_eq!(p.playing(1), Some((at_ms(100), Some(at_ms(120)))));
    assert_eq!(
        out.shift,
        Some((at_ms(100), 7, 7)),
        "やり直した頭の move も当たる"
    );
}

/// parallelstart は並びの全部を同じ時刻に始める。parallelstop は全部を止める。
#[test]
fn parallel_start_and_stop_act_on_all_at_the_same_time() {
    let table = [
        anim(0, RANDOM, vec![draw(10, ms(100)), start(&[1, 2], false)]),
        anim(1, LoopTrigger::CallOnly, vec![draw(20, ms(1000))]),
        anim(2, LoopTrigger::CallOnly, vec![draw(30, ms(1000))]),
        anim(3, RANDOM, vec![draw(10, ms(200)), stop(&[1, 2], false)]),
    ];
    let mut p = plays(&[(0, 0)]);
    run(&table, &mut p, 100);
    assert_eq!(p.playing(1).map(|x| x.0), Some(at_ms(100)));
    assert_eq!(p.playing(2).map(|x| x.0), Some(at_ms(100)));
    p.0.insert(3, (at_ms(100), None));
    run(&table, &mut p, 300);
    assert_eq!(p.playing_ids(), vec![0, 3]);
}

/// alternativestart は選びの乱数で並びの全部から 1 つを選ぶ。
#[test]
fn alternative_start_picks_one_with_the_pick_rng() {
    let table = [
        anim(0, RANDOM, vec![start(&[1, 2, 3], true)]),
        anim(1, LoopTrigger::CallOnly, vec![draw(20, ms(1000))]),
        anim(2, LoopTrigger::CallOnly, vec![draw(20, ms(1000))]),
        anim(3, LoopTrigger::CallOnly, vec![draw(20, ms(1000))]),
    ];
    let mut p = plays(&[(0, 0)]);
    let mut pick: LoopRng = Box::new(|_| 2);
    run_calls(
        &mut p,
        |id| table.iter().find(|a| a.id == id),
        at_ms(0),
        &mut pick,
    );
    assert_eq!(p.playing_ids(), vec![0, 3]);
    // 並びの長さを渡す（重さは等しい）。
    let mut seen: LoopRng = Box::new(|b| {
        assert_eq!(b, 3);
        0
    });
    let mut q = plays(&[(0, 0)]);
    run_calls(
        &mut q,
        |id| table.iter().find(|a| a.id == id),
        at_ms(0),
        &mut seen,
    );
    assert_eq!(q.playing_ids(), vec![0, 1]);
}

/// alternativestop は再生中で絞らず並びの全部から選び、再生していない相手を選べば何もしない。
#[test]
fn alternative_stop_choosing_a_not_playing_target_does_nothing() {
    let table = [
        anim(0, RANDOM, vec![stop(&[1, 2], true)]),
        anim(1, RANDOM, vec![draw(20, ms(1000))]),
        anim(2, RANDOM, vec![draw(20, ms(1000))]),
    ];
    let mut p = plays(&[(0, 0), (1, 0)]);
    let mut pick: LoopRng = Box::new(|b| {
        assert_eq!(b, 2, "再生中で絞らず並びの全部から選ぶ");
        1
    });
    run_calls(
        &mut p,
        |id| table.iter().find(|a| a.id == id),
        at_ms(0),
        &mut pick,
    );
    assert_eq!(p.playing_ids(), vec![0, 1], "2 を選んだので 1 は止まらない");
    let mut pick = fixed_pick(0);
    let mut p = plays(&[(0, 0), (1, 0)]);
    run_calls(
        &mut p,
        |id| table.iter().find(|a| a.id == id),
        at_ms(0),
        &mut pick,
    );
    assert_eq!(p.playing_ids(), vec![0]);
}

/// 自分を呼ぶ・呼び合う巡回は、待ちが 0 でも同じ時刻の 2 度目の開始で止まる。
#[test]
fn self_and_mutual_calls_terminate() {
    let table = [
        anim(0, RANDOM, vec![start(&[0], false)]),
        anim(1, RANDOM, vec![start(&[2], false)]),
        anim(2, LoopTrigger::CallOnly, vec![start(&[1], false)]),
    ];
    let mut p = plays(&[(0, 0), (1, 0)]);
    run(&table, &mut p, 0);
    assert_eq!(p.playing_ids(), vec![0, 1, 2]);
    // 待ちが正の自己呼び出しは時刻が進み、今まででやり直しが止まる。
    let table = [anim(0, RANDOM, vec![draw(10, ms(100)), start(&[0], false)])];
    let mut p = plays(&[(0, 0)]);
    run(&table, &mut p, 1050);
    assert_eq!(p.playing(0), Some((at_ms(1000), Some(at_ms(1050)))));
}

/// 抽選などでこの時刻に始まった再生を、同じ時刻の呼び出しが始め直さない。
#[test]
fn playback_started_this_instant_is_not_restarted_by_a_call() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    let table = [
        anim(0, RANDOM, vec![start(&[1, 2], true), start(&[0], false)]),
        anim(1, LoopTrigger::CallOnly, vec![draw(20, ms(1000))]),
        anim(2, LoopTrigger::CallOnly, vec![draw(30, ms(1000))]),
    ];
    let draws = Arc::new(AtomicU32::new(0));
    let seen = Arc::clone(&draws);
    // 引くたびに別の相手を選ぶ。
    let mut pick: LoopRng = Box::new(move |_| seen.fetch_add(1, Ordering::SeqCst) % 2);
    let mut p = plays(&[(0, 0)]);
    run_calls(
        &mut p,
        |id| table.iter().find(|a| a.id == id),
        at_ms(0),
        &mut pick,
    );
    assert_eq!(draws.load(Ordering::SeqCst), 1, "選びは 1 度だけ引く");
    assert_eq!(p.playing_ids(), vec![0, 1], "始まる相手は 1 つだけ");
}

/// 止めた再生の後の出来事は捨てる。止める前の move は残る。
#[test]
fn events_after_stop_are_dropped() {
    let table = [
        anim(0, RANDOM, vec![draw(10, ms(100)), stop(&[1], false)]),
        anim(1, RANDOM, vec![mv(50, 1, 1), mv(150, 2, 2)]),
    ];
    let mut p = plays(&[(0, 0), (1, 0)]);
    let out = run(&table, &mut p, 300);
    assert_eq!(p.playing_ids(), vec![0]);
    assert_eq!(out.shift, Some((at_ms(50), 1, 1)));
}

/// `move` は後の時刻の値が勝ち、同じ時刻なら当てる順の後ろが勝つ。
#[test]
fn last_move_value_wins() {
    let table = [
        anim(0, RANDOM, vec![mv(100, 1, 1), mv(100, 2, 2)]),
        anim(1, RANDOM, vec![mv(150, 3, 3), mv(50, 4, 4)]),
    ];
    let mut p = plays(&[(0, 0), (1, 0)]);
    assert_eq!(run(&table, &mut p, 1000).shift, Some((at_ms(200), 4, 4)));
    let table = [anim(0, RANDOM, vec![mv(100, 1, 1), mv(100, 2, 2)])];
    let mut p = plays(&[(0, 0)]);
    assert_eq!(run(&table, &mut p, 150).shift, Some((at_ms(100), 1, 1)));
    assert_eq!(run(&table, &mut p, 250).shift, Some((at_ms(200), 2, 2)));
    assert_eq!(
        run(&table, &mut p, 300).shift,
        None,
        "当て終えたコマは当て直さない"
    );
}

/// `always` は周ごとに働きのコマを当て、回数つきは回数で終わる。`-1` の描くコマの後ろは止まった再生ゆえ当てない。
#[test]
fn always_repeats_per_lap_and_stop_frame_cuts_others() {
    let period = ms(100);
    let frames = vec![draw(10, ms(50)), start(&[1], false), draw(11, ms(50))];
    let callee = anim(1, LoopTrigger::CallOnly, vec![draw(20, ms(1000))]);
    let endless = LoopTrigger::Always {
        lap: LapLength::Fixed(period),
        laps: None,
    };
    let table = [anim(0, endless, frames.clone()), callee.clone()];
    let mut p = plays(&[(0, 0)]);
    run(&table, &mut p, 420);
    assert_eq!(p.playing(1).map(|x| x.0), Some(at_ms(350)));
    let twice = LoopTrigger::Always {
        lap: LapLength::Fixed(period),
        laps: NonZeroU32::new(2),
    };
    let table = [anim(0, twice, frames), callee.clone()];
    let mut p = plays(&[(0, 0)]);
    run(&table, &mut p, 420);
    assert_eq!(p.playing(1).map(|x| x.0), Some(at_ms(150)));
    let table = [
        anim(0, RANDOM, vec![draw(-1, ms(100)), start(&[1], false)]),
        callee,
    ];
    let mut p = plays(&[(0, 0)]);
    run(&table, &mut p, 420);
    assert_eq!(p.playing(1), None);
}

/// 表に無い相手は何もしない。
#[test]
fn targets_not_in_the_table_do_nothing() {
    let table = [anim(0, RANDOM, vec![start(&[9], false), stop(&[8], false)])];
    let mut p = plays(&[(0, 0)]);
    run(&table, &mut p, 10);
    assert_eq!(p.playing_ids(), vec![0]);
}

/// 当て終えた印は戻さない: 印が 500 の再生を 300 で回しても 500 のまま、続く 600 で 400 の `move` を
/// 2 度当てない（印を戻さない決まりは `run_calls` が受け持つ）。
#[test]
fn acts_through_mark_never_moves_back() {
    let table = [anim(0, RANDOM, vec![draw(10, ms(400)), mv(0, 5, 6)])];
    let mut p = FakePlays([(0, (at_ms(0), Some(at_ms(500))))].into(), Cell::default());
    assert_eq!(run(&table, &mut p, 300).shift, None);
    assert_eq!(
        p.playing(0),
        Some((at_ms(0), Some(at_ms(500)))),
        "印は 300 へ戻らない"
    );
    assert_eq!(
        run(&table, &mut p, 600).shift,
        None,
        "400 の move は当て済み"
    );
    assert_eq!(p.playing(0), Some((at_ms(0), Some(at_ms(600)))));
}

/// 周の境目の回帰のテスト: `always` を印のある状態で続けて回す。周の終わりのコマ（累積の待ち＝周期）は
/// 次の周の頭の時刻に来るが、境い目の刻みで 1 度だけ当たり、続く刻みでは当て直さない。
#[test]
fn always_lap_end_frame_is_hit_exactly_once_across_ticks() {
    let endless = LoopTrigger::Always {
        lap: LapLength::Fixed(ms(100)),
        laps: None,
    };
    let table = [anim(0, endless, vec![draw(10, ms(50)), mv(50, 1, 1)])];
    let mut p = plays(&[(0, 0)]);
    let shifts: Vec<_> = [150, 199, 200, 250, 300]
        .into_iter()
        .map(|now| run(&table, &mut p, now).shift.map(|s| s.0))
        .collect();
    assert_eq!(
        shifts,
        vec![
            Some(at_ms(100)),
            None,
            Some(at_ms(200)),
            None,
            Some(at_ms(300))
        ]
    );
}

/// 周の境目の同じ時刻では、次の周の頭のコマ（位置が前）が前の周の終わりのコマより先に当たる
/// （時刻・animation・pattern の昇順）。後に当たった終わりの move が勝つ。
#[test]
fn always_lap_boundary_tie_keeps_pattern_order() {
    let endless = LoopTrigger::Always {
        lap: LapLength::Fixed(ms(100)),
        laps: None,
    };
    let table = [anim(
        0,
        endless,
        vec![mv(0, 1, 1), draw(10, ms(100)), mv(0, 2, 2)],
    )];
    let mut p = plays(&[(0, 0)]);
    assert_eq!(run(&table, &mut p, 150).shift, Some((at_ms(100), 2, 2)));
}

/// 長く空いた刻みでも、`always` が別の `always` をやり直し続ける仕事は当てる数に比例する（周を全部
/// 前もって入れない）。時刻は丸めず、最後の開始と move は予定の時刻のまま。
#[test]
fn long_gap_always_restarting_always_does_work_in_proportion_to_hits() {
    let period = ms(10);
    let endless = LoopTrigger::Always {
        lap: LapLength::Fixed(period),
        laps: None,
    };
    let table = [
        anim(0, endless, vec![draw(10, ms(5)), start(&[1], false)]),
        anim(
            1,
            endless,
            vec![draw(20, ms(3)), mv(0, 4, 4), draw(21, ms(7))],
        ),
    ];
    let mut p = plays(&[(0, 0), (1, 0)]);
    let out = run(&table, &mut p, 10_000);
    assert_eq!(p.playing(1), Some((at_ms(9995), Some(at_ms(10_000)))));
    assert_eq!(out.shift, Some((at_ms(9998), 4, 4)));
    // 当てるのは 1000 回の開始と 1001 回の move。前もって全部の周を入れると約 50 万回引く。
    let looks = p.1.get();
    assert!(looks < 20_000, "表を引いた回数 {looks}");
}

/// ずれを合わせるとき、先の時刻の `next` は負け、同じ時刻なら `next` が勝ち、`next` が無ければ元のまま
/// （一番上と部品が同じ刻みで両方 move したとき）。
#[test]
fn then_prefers_the_later_shift_and_next_on_a_tie() {
    let at = |t, x| CallOutcome {
        shift: Some((t, x, x)),
    };
    assert_eq!(
        at(at_ms(200), 1).then(at(at_ms(100), 2)),
        at(at_ms(200), 1),
        "先の時刻の next は負ける"
    );
    assert_eq!(at(at_ms(100), 1).then(at(at_ms(200), 2)), at(at_ms(200), 2));
    assert_eq!(
        at(at_ms(100), 1).then(at(at_ms(100), 2)),
        at(at_ms(100), 2),
        "同じ時刻は next"
    );
    assert_eq!(
        at(at_ms(100), 1).then(CallOutcome::default()),
        at(at_ms(100), 1)
    );
}

/// 絵を指すコマ（`surface_id` は `-1`）は止めるコマでないので、後ろの `start` を捨てない。
#[test]
fn start_after_a_picture_frame_is_not_dropped() {
    let table = [
        anim(
            0,
            RANDOM,
            vec![
                crate::test_support::picture_frame(7, ms(100), 0, 0),
                start(&[1], false),
            ],
        ),
        anim(1, LoopTrigger::CallOnly, vec![draw(20, ms(0))]),
    ];
    let mut p = plays(&[(0, 0)]);
    run(&table, &mut p, 300);
    assert_eq!(p.playing(1), Some((at_ms(100), Some(at_ms(300)))));
}
