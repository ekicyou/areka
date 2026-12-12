//! 一番上の面の、着せ替えの組み合わせの始まり・止まりの檻。
//!
//! 着せ替えの合図は `bind`（進める → 着せ替えを当てる → 作り直す）で踏み、出た `Show` と、保っている絵と、再生の
//! 開始の時刻を見る。番号 5 が組み合わせ、番号 7 は animation の無い着せ替え。

use std::sync::{Arc, Mutex};

use areka_emo_compose::Cell;
use dola::time::testing::at_ms;

use super::bind_tests::{anim, bare_stage, bind};
use super::talk_tests::{NINE, Stage};
use super::test_support::{cell, started};
use super::tests::{RngProbe, counting_rng};
use super::*;
use crate::test_support::{capture_logs, count, scope, text};

pub(super) const STOPPED: &str = "bind から外れた ID の再生を停止";

/// 101 を 500ms、102 を 500ms 出して戻る `bind+always`（101 は静止の絵と同じなので欄に載らない）。
pub(super) const ALWAYS: &str = "animation5.interval,bind+always\nanimation5.pattern0,overlay,101,0\n\
     animation5.pattern1,overlay,102,500\nanimation5.pattern2,overlay,101,500\n";

/// 面 0 と面 1 の行がどちらも `lines` の舞台。
fn faces(lines: &str, binds: &[u32]) -> Stage {
    bare_stage(
        &format!(
            "surface0\n{{\n{lines}}}\nsurface1\n{{\n{lines}}}\n\
             surface101\n{{\n}}\nsurface102\n{{\n}}\nsurface103\n{{\n}}\n"
        ),
        binds,
    )
}

/// 抽選の乱数を `draws` の列にし、引いた回数を読む口を返す。
pub(super) fn rig_draws(st: &mut Stage, draws: &[u32]) -> Arc<Mutex<RngProbe>> {
    let (rng, probe) = counting_rng(draws);
    st.rt.config.rng = rng;
    probe
}

pub(super) fn calls(probe: &Arc<Mutex<RngProbe>>) -> usize {
    probe.lock().unwrap().calls
}

/// 番号 5 の（再生の開始の時刻, 欄のコマ）。
fn five(st: &Stage) -> (Option<TimePoint>, Option<u32>) {
    (
        started(&st.rt, Slot::Shell, 5),
        cell(&st.states, Slot::Shell, 5),
    )
}

fn rests(st: &Stage) -> bool {
    matches!(
        st.states
            .current_pattern(&scope(), Slot::Shell)
            .cell(None, 5),
        Cell::Rest
    )
}

/// 指令（`Show`）の（番号 5 が有効か, 番号 5 のコマ）。
fn shown(cmd: Option<DisplayCommand>) -> (bool, Option<u32>) {
    match cmd.expect("Show が出る") {
        DisplayCommand::Show { binds, pattern, .. } => {
            (binds.contains(5), pattern.get(5).map(|f| f.surface_id))
        }
        other => panic!("Show を期待: {other:?}"),
    }
}

/// 番号 5 を付ける（`on`）か外す。
fn dress(st: &mut Stage, on: bool, at: i64) -> Option<DisplayCommand> {
    bind(st, &scope(), 5, on, at)
}

// ── bind+always ─────────────────────────────────────────────────────────

/// 無効の間は再生が生まれず 1 枚も出ない。有効にした合図の時刻から繰り返し、外した合図の `Show` で消えて戻らない。
#[test]
fn a_bound_always_runs_only_while_dressed() {
    let mut st = faces(ALWAYS, &[]);
    st.show(0, 0);
    let logs = capture_logs(|| {
        for t in [0, 600, 1100, 1700] {
            assert_eq!(st.tick(t), [], "{t}");
            assert_eq!(five(&st), (None, None));
        }
    });
    assert_eq!(count(&logs, "animation_id=5"), 0, "{logs:#?}");

    assert_eq!(shown(dress(&mut st, true, 1800)), (true, None));
    assert_eq!(five(&st), (Some(at_ms(1800)), None));
    for (t, frame) in [
        (2200, None),
        (2400, Some(102)),
        (2900, None),
        (3400, Some(102)),
    ] {
        st.tick(t);
        assert_eq!(five(&st), (Some(at_ms(1800)), frame), "{t}");
    }

    let logs = capture_logs(|| assert_eq!(shown(dress(&mut st, false, 3500)), (false, None)));
    assert_eq!(count(&logs, STOPPED), 1, "{logs:#?}");
    for t in [4400, 5000] {
        assert_eq!(st.tick(t), [], "{t}");
        assert_eq!(five(&st), (None, None));
    }
}

/// 遅れて届いた合図でも合図の時刻から始まり、`Show` には今のコマが載る。
#[test]
fn a_late_dress_starts_at_the_fire_time_with_the_current_frame() {
    let mut st = faces(ALWAYS, &[]);
    st.show(0, 0);
    st.tick(2000);
    assert_eq!(shown(dress(&mut st, true, 1400)), (true, Some(102)));
    assert_eq!(five(&st).0, Some(at_ms(1400)));
}

/// 途中の `-1` で「消えている」間に外すと、その印も外れる。
#[test]
fn undressing_a_blank_always_clears_the_mark() {
    let blinking = "animation5.interval,bind+always\nanimation5.pattern0,overlay,101,0\n\
         animation5.pattern1,overlay,-1,500\nanimation5.pattern2,overlay,101,500\n";
    let mut st = faces(blinking, &[5]);
    st.show(0, 0);
    st.tick(600);
    let held = st.states.current_pattern(&scope(), Slot::Shell);
    assert!(matches!(held.cell(None, 5), Cell::Blank));
    dress(&mut st, false, 700);
    assert!(rests(&st));
}

/// 有効なまま面が替わると新しい面の最初のコマから、無効なら新しい面でも始まらない。
#[test]
fn switching_faces_restarts_a_dressed_always_only() {
    for (binds, expected) in [(&[5][..], Some(at_ms(700))), (&[], None)] {
        let mut st = faces(ALWAYS, binds);
        st.show(0, 0);
        st.tick(600);
        st.show(1, 700);
        assert_eq!(five(&st), (expected, None), "{binds:?}");
    }
}

/// pattern定義の `stop` で止めた `bind+always` は、外して入れ直すと最初のコマから繰り返す。
#[test]
fn an_always_stopped_by_a_pattern_restarts_after_redressing() {
    let lines = format!(
        "{ALWAYS}animation6.interval,runonce\nanimation6.pattern0,overlay,103,0\n\
         animation6.pattern1,overlay,103,600\nanimation6.pattern2,stop,5\n"
    );
    let mut st = faces(&lines, &[5]);
    st.show(0, 0);
    st.tick(550);
    assert_eq!(five(&st), (Some(at_ms(0)), Some(102)));
    for t in [700, 1600] {
        st.tick(t);
        assert_eq!(five(&st), (None, None), "{t}");
    }
    dress(&mut st, false, 2000);
    assert_eq!(five(&st), (None, None));
    assert_eq!(shown(dress(&mut st, true, 3000)), (true, None));
    assert_eq!(five(&st), (Some(at_ms(3000)), None));
}

// ── bind+runonce ────────────────────────────────────────────────────────

/// 有効になった時刻から 1 回だけ再生し、最後のコマは二重の有効化でもほかの番号の変化でも残って始め直さない。外すと
/// 消え、入れ直すともう 1 回。
#[test]
fn a_bound_runonce_plays_once_per_dress_and_keeps_its_last_frame() {
    let mut st = faces(&anim(5, "bind+runonce"), &[]);
    let me = scope();
    st.show(0, 0);
    assert_eq!(st.tick(500), []);

    assert_eq!(shown(dress(&mut st, true, 1000)), (true, Some(101)));
    assert_eq!(five(&st), (Some(at_ms(1000)), Some(101)));
    st.tick(1600);
    assert_eq!(five(&st), (None, Some(102)));

    let logs = capture_logs(|| {
        assert_eq!(dress(&mut st, true, 1700), None, "二重の有効化");
        for (on, at) in [(true, 1800), (false, 1900)] {
            assert_eq!(shown(bind(&mut st, &me, 7, on, at)), (true, Some(102)));
        }
        assert_eq!(st.tick(2500), []);
    });
    assert_eq!(count(&logs, "runonce を鳴らした"), 0, "{logs:#?}");

    assert_eq!(shown(dress(&mut st, false, 3000)), (false, None));
    assert_eq!(st.tick(3100), []);
    assert_eq!(shown(dress(&mut st, true, 4000)), (true, Some(101)));
    assert_eq!(five(&st).0, Some(at_ms(4000)));
    // 再生の途中で外しても止まって消える。
    let logs = capture_logs(|| assert_eq!(shown(dress(&mut st, false, 4200)), (false, None)));
    assert_eq!(count(&logs, STOPPED), 1, "{logs:#?}");
    assert_eq!(st.tick(4700), []);
    assert_eq!(five(&st), (None, None));
}

/// 有効な状態で面に入ると、入るたびにその時刻から 1 回。無効なら始まらない。
#[test]
fn entering_a_face_plays_a_bound_runonce_only_when_dressed() {
    for (binds, dressed) in [(&[5][..], true), (&[], false)] {
        let mut st = faces(&anim(5, "bind+runonce"), binds);
        for (sid, at) in [(0, 0), (1, 1000)] {
            st.show(sid, at);
            let expected = (dressed.then(|| at_ms(at)), dressed.then_some(101));
            assert_eq!(five(&st), expected, "{binds:?} {sid}");
            st.tick(at + 600);
        }
    }
}

// ── 抽選・周期・文字 ────────────────────────────────────────────────────

/// 無効の間は境目を越えても乱数を引かず `Show` も 0 件。有効になった次の境目から引く。
#[test]
fn an_undressed_lottery_draws_nothing_and_shows_nothing() {
    for interval in ["bind+sometimes", "bind+rarely", "bind+runonce+random,5"] {
        let mut st = faces(&anim(5, interval), &[]);
        let probe = rig_draws(&mut st, &[0]);
        st.show(0, 0);
        for t in [0, 1000, 2000, 3000] {
            assert_eq!(st.tick(t), [], "{interval} {t}");
        }
        assert_eq!((calls(&probe), five(&st)), (0, (None, None)), "{interval}");

        dress(&mut st, true, 3200);
        st.tick(4000);
        assert_eq!(calls(&probe), 1, "{interval}");
        assert_eq!(five(&st), (Some(at_ms(4000)), Some(101)), "{interval}");
        st.tick(4400);
        dress(&mut st, false, 4500);
        assert_eq!(five(&st), (None, None), "{interval}");
        assert_eq!(st.tick(5000), [], "{interval}");
        assert_eq!(calls(&probe), 1, "{interval}");
    }
}

/// 見えた時に 1 回、その後は抽選で再生する。1 回の再生中の境目では引かない。`bind` が無ければ着せ替えが無くても
/// 同じ。
#[test]
fn one_play_comes_first_then_the_lottery_takes_over() {
    for (interval, binds) in [
        ("bind+runonce+random,5", &[5][..]),
        ("runonce+random,5", &[]),
    ] {
        let mut st = faces(&anim(5, interval), binds);
        let probe = rig_draws(&mut st, &[1, 0]);
        st.tick(0);
        let logs = capture_logs(|| {
            st.show(0, 700);
            assert_eq!(five(&st), (Some(at_ms(700)), Some(101)), "{interval}");
            st.tick(1000);
            assert_eq!(calls(&probe), 0, "{interval}: 1 回の再生中");
            assert_eq!(five(&st).0, Some(at_ms(700)), "{interval}");
            st.tick(2000);
            assert_eq!(five(&st), (None, Some(102)), "{interval}: 外れ");
            st.tick(3000);
            assert_eq!(
                five(&st),
                (Some(at_ms(3000)), Some(101)),
                "{interval}: 当たり"
            );
            st.tick(4000);
        });
        assert_eq!(calls(&probe), 3, "{interval}");
        assert_eq!(count(&logs, "runonce を鳴らした"), 1, "{interval}");
        assert_eq!(count(&logs, "抽選発火"), 1, "{interval}");
    }
}

/// 周期は有効になった時刻から数え、無効の間に過ぎた周を後から鳴らさない。先の 1 回をつなぐと有効になった時刻にも
/// 鳴り、その再生中に来た周は見送る。
#[test]
fn bound_periods_count_from_the_dress() {
    let long = |interval: &str| {
        format!(
            "animation5.interval,{interval}\nanimation5.pattern0,overlay,101,0\n\
             animation5.pattern1,overlay,102,1500\n"
        )
    };
    for (lines, starts) in [
        (anim(5, "bind+periodic,1"), vec![4300, 5300]),
        (anim(5, "bind+runonce+periodic,1"), vec![3300, 4300, 5300]),
        (long("bind+runonce+periodic,1"), vec![3300, 5300]),
    ] {
        let mut st = faces(&lines, &[]);
        st.show(0, 0);
        let mut seen = Vec::new();
        for t in [1100, 2200, 3200] {
            assert_eq!(st.tick(t), [], "{lines}");
        }
        dress(&mut st, true, 3300);
        seen.extend(five(&st).0);
        let logs = capture_logs(|| {
            for t in [3400, 4250, 4350, 5250, 5350] {
                st.tick(t);
                seen.extend(five(&st).0);
            }
        });
        seen.dedup();
        let starts: Vec<_> = starts.into_iter().map(at_ms).collect();
        assert_eq!(seen, starts, "{lines}");
        assert_eq!(
            count(&logs, "periodic を鳴らした"),
            starts.iter().filter(|&&at| at != at_ms(3300)).count(),
            "{lines}: 同じ周を 2 度鳴らさない"
        );
        dress(&mut st, false, 5400);
        assert_eq!(st.tick(7000), [], "{lines}");
    }
}

/// 文字は有効になった後に現れた分だけを数える（1 字 50ms で 1000 から 9 字。1060 までの 2 字は数えない）。
#[test]
fn bound_talk_counts_glyphs_after_the_dress() {
    for (interval, first) in [
        ("bind+talk,3", None),
        ("bind+runonce+talk,3", Some(at_ms(1060))),
    ] {
        let short = format!(
            "animation5.interval,{interval}\nanimation5.pattern0,overlay,101,0\n\
             animation5.pattern1,overlay,-1,40\n"
        );
        let mut st = faces(&short, &[]);
        st.show(0, 0);
        st.hear(1000, text(dola::TimeSpan::ZERO, "0", NINE));
        assert_eq!(st.tick(1055), []);
        dress(&mut st, true, 1060);
        assert_eq!(five(&st).0, first, "{interval}");
        for (t, at) in [
            (1160, None),
            (1210, Some(1200)),
            (1310, None),
            (1360, Some(1350)),
        ] {
            st.tick(t);
            assert_eq!(five(&st).0, at.map(at_ms), "{interval} {t}");
        }
        dress(&mut st, false, 1380);
        st.hear(1500, text(dola::TimeSpan::ZERO, "0", NINE));
        assert_eq!(st.tick(2500), [], "{interval}");
        assert_eq!(five(&st), (None, None), "{interval}");
    }
}

// ── 無効の間の呼び出し ──────────────────────────────────────────────────

/// 無効の間に `start` で呼ばれた再生は、合図の評価でも刻みでも、絵に出ずに同じ評価の中で止まる。有効なら動く。
/// `bind+random` は合図の評価では頭のコマを出し、次の刻みで止まる。
#[test]
fn a_call_while_undressed_is_stopped_before_it_is_drawn() {
    let bound = [
        anim(5, "bind+runonce"),
        anim(5, "bind+runonce+random,5"),
        anim(5, "bind+sometimes"),
        ALWAYS.to_string(),
    ];
    for wait in [0, 300] {
        let caller = format!(
            "animation6.interval,runonce\nanimation6.pattern0,overlay,103,0\n\
             animation6.pattern1,overlay,103,{wait}\nanimation6.pattern2,start,5\n"
        );
        for lines in &bound {
            let mut st = faces(&format!("{lines}{caller}"), &[]);
            let logs = capture_logs(|| {
                st.show(0, 0);
                assert!(five(&st) == (None, None) && rests(&st), "{lines} {wait}");
                assert_eq!(st.tick(400), [], "{lines} {wait}");
            });
            assert_eq!(five(&st), (None, None), "{lines} {wait}");
            assert_eq!(count(&logs, STOPPED), 1, "{lines} {wait}: {logs:#?}");
        }
        let mut st = faces(&format!("{}{caller}", anim(5, "bind+sometimes")), &[5]);
        st.show(0, 0);
        st.tick(400);
        assert_eq!(five(&st), (Some(at_ms(wait)), Some(101)), "{wait}");
    }

    let caller = "animation6.interval,runonce\nanimation6.pattern0,start,5\n";
    let mut st = faces(&format!("{}{caller}", anim(5, "bind+random,5")), &[]);
    st.show(0, 0);
    assert_eq!(five(&st), (Some(at_ms(0)), Some(101)));
    assert_eq!(st.tick(400).len(), 1);
    assert_eq!(five(&st), (None, None));
}

// ── 呼び出しの語 `move` ─────────────────────────────────────────────────

/// 着せ替えの組み合わせの animation の `move` は有効の間に働き、無効の間に `start` で呼ばれたときは
/// `bind+random` と同じく絵を出さない。
#[test]
fn a_move_in_a_bound_combination_is_handled_like_bind_random() {
    let lines = |interval: &str| {
        format!(
            "animation5.interval,{interval}\nanimation5.pattern0,move,0,0,2,4\n\
             animation5.pattern1,overlay,102,500\n"
        )
    };
    let shifts = |st: &mut Stage| {
        let mut all = st.rt.take_shifts();
        all.extend(st.tick(100));
        all.into_iter()
            .filter(|c| matches!(c, DisplayCommand::MoveShift { .. }))
            .count()
    };
    let called_undressed = |interval: &str| {
        let caller = "animation6.interval,runonce\nanimation6.pattern0,start,5\n";
        let mut st = faces(&format!("{}{caller}", lines(interval)), &[]);
        st.show(0, 0);
        let moved = shifts(&mut st);
        assert!(rests(&st), "{interval}: 無効の間は絵を出さない");
        moved
    };
    for interval in ["bind+runonce", "bind+always"] {
        let mut st = faces(&lines(interval), &[]);
        st.show(0, 0);
        dress(&mut st, true, 10);
        assert_eq!(shifts(&mut st), 1, "{interval}: 有効なら働く");
        assert_eq!(
            called_undressed(interval),
            called_undressed("bind+random,2"),
            "{interval}"
        );
    }
}
