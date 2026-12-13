//! 部品の、着せ替えの組み合わせの始まり・止まりの檻。
//!
//! 面 0 と面 1 は部品 100 を置き、面 2 は置かず、面 3 は 1500 の経過で部品 100 を絵に出す（刻みの途中で見え始める
//! 部品）。番号 5 が部品の組み合わせ、番号 7 は animation の無い着せ替え。合図の踏み方は一番上の檻と同じ。

use dola::time::testing::at_ms;

use super::bind_tests::{anim, bare_stage, bind};
use super::bind_top_tests::{ALWAYS, STOPPED, calls, rig_draws};
use super::talk_tests::{NINE, Stage};
use super::tests::part_clock;
use super::*;
use crate::parts::PartAnim;
use crate::test_support::{capture_logs, count, part_frames, scope, text};

/// 部品 100 の行が `lines` の舞台。
fn stage(lines: &str, binds: &[u32]) -> Stage {
    bare_stage(
        &format!(
            "surface0\n{{\nelement0,overlay,100,0,0\n}}\n\
             surface1\n{{\nelement0,overlay,100,0,0\n}}\nsurface2\n{{\n}}\n\
             surface3\n{{\nanimation9.interval,runonce\nanimation9.pattern0,overlay,103,0\n\
             animation9.pattern1,overlay,100,1500\n}}\n\
             surface100\n{{\n{lines}}}\n\
             surface101\n{{\n}}\nsurface102\n{{\n}}\nsurface103\n{{\n}}\n"
        ),
        binds,
    )
}

fn clock(st: &Stage, id: u32) -> Option<PartAnim> {
    part_clock(&st.rt, Slot::Shell, 100, id)
}

/// 部品の番号 `id` の（再生の開始の時刻, 欄のコマ）。
fn play(st: &Stage, id: u32) -> (Option<TimePoint>, Option<u32>) {
    let started = match clock(st, id) {
        Some(PartAnim::Playing { started_at, .. }) => Some(started_at),
        _ => None,
    };
    let cells = part_frames(st.states.current_pattern(&scope(), Slot::Shell), 100);
    let frame = cells.iter().find(|(i, _)| *i == id).map(|(_, sid)| *sid);
    (started, frame)
}

fn five(st: &Stage) -> (Option<TimePoint>, Option<u32>) {
    play(st, 5)
}

/// 番号 5 を付ける（`on`）か外し、出た `Show` に載った部品の番号 5 のコマを返す。
fn dress(st: &mut Stage, on: bool, at: i64) -> Option<u32> {
    match bind(st, &scope(), 5, on, at).expect("Show が出る") {
        DisplayCommand::Show { binds, pattern, .. } => {
            assert_eq!(binds.contains(5), on);
            let cells = part_frames(&pattern, 100);
            cells.iter().find(|(i, _)| *i == 5).map(|(_, sid)| *sid)
        }
        other => panic!("Show を期待: {other:?}"),
    }
}

// ── bind+always ─────────────────────────────────────────────────────────

/// 無効の間は時計が生まれず 1 枚も出ない。有効にした合図の時刻から繰り返し、外した合図の `Show` で消えて戻らない。
#[test]
fn a_bound_always_part_runs_only_while_dressed() {
    let mut st = stage(ALWAYS, &[]);
    st.show(0, 0);
    for t in [0, 600, 1100, 1700] {
        assert_eq!(st.tick(t), [], "{t}");
        assert_eq!(five(&st), (None, None));
    }
    assert_eq!(dress(&mut st, true, 1800), None);
    for (t, frame) in [(2200, None), (2400, Some(102)), (2900, None)] {
        st.tick(t);
        assert_eq!(five(&st), (Some(at_ms(1800)), frame), "{t}");
    }
    st.tick(3400);
    let logs = capture_logs(|| {
        assert_eq!(dress(&mut st, false, 3500), None);
        assert_eq!(five(&st), (None, None));
        for t in [4400, 5000] {
            assert_eq!(st.tick(t), [], "{t}");
        }
    });
    assert_eq!(count(&logs, STOPPED), 1, "{logs:#?}");
    // 遅れて届いた合図でも合図の時刻から始まり、今のコマが載る。
    assert_eq!(dress(&mut st, true, 4400), Some(102));
    assert_eq!(five(&st).0, Some(at_ms(4400)));
}

/// 見え続けている部品は一番上の面が替わっても巻き戻らない。無効なら替わっても始まらない。
#[test]
fn switching_the_top_does_not_rewind_a_visible_bound_always_part() {
    for (binds, expected) in [(&[5][..], Some(at_ms(0))), (&[], None)] {
        let mut st = stage(ALWAYS, binds);
        st.show(0, 0);
        st.tick(300);
        st.show(1, 600);
        let frame = expected.map(|_| 102);
        assert_eq!(five(&st), (expected, frame), "{binds:?}");
    }
}

/// pattern定義の `stop` で止めた部品の `bind+always` は、外して入れ直すと最初のコマから繰り返す。
#[test]
fn a_stopped_always_part_restarts_after_redressing() {
    let lines = format!(
        "{ALWAYS}animation6.interval,runonce\nanimation6.pattern0,overlay,103,0\n\
         animation6.pattern1,overlay,103,600\nanimation6.pattern2,stop,5\n"
    );
    let mut st = stage(&lines, &[5]);
    st.show(0, 0);
    st.tick(550);
    assert_eq!(five(&st), (Some(at_ms(0)), Some(102)));
    for t in [700, 1600] {
        st.tick(t);
        assert_eq!(five(&st), (None, None), "{t}");
    }
    dress(&mut st, false, 2000);
    assert_eq!(dress(&mut st, true, 3000), None);
    assert_eq!(five(&st).0, Some(at_ms(3000)));
}

/// 外した合図から次の刻みまでに別の合図が来ても、外した再生の働きのコマは当てない。
#[test]
fn an_undressed_part_does_not_call_before_the_next_tick() {
    let lines = format!(
        "animation5.interval,bind+always\nanimation5.pattern0,overlay,101,0\n\
         animation5.pattern1,overlay,102,100\nanimation5.pattern2,start,6\n\
         animation5.pattern3,overlay,101,400\n{}",
        anim(6, "never")
    );
    for (undress, expected) in [(false, Some(at_ms(100))), (true, None)] {
        let mut st = stage(&lines, &[5]);
        st.show(0, 0);
        if undress {
            dress(&mut st, false, 50);
        }
        bind(&mut st, &scope(), 7, true, 150);
        assert_eq!(play(&st, 6).0, expected, "{undress}");
    }
}

// ── bind+runonce ────────────────────────────────────────────────────────

/// 有効になった時刻から 1 回だけ再生し、最後のコマは二重の有効化でもほかの番号の変化でも残って始め直さない。外すと
/// 消え、入れ直すともう 1 回。
#[test]
fn a_bound_runonce_part_plays_once_per_dress_and_keeps_its_last_frame() {
    let mut st = stage(&anim(5, "bind+runonce"), &[]);
    let me = scope();
    st.show(0, 0);
    assert_eq!(st.tick(500), []);
    assert_eq!(dress(&mut st, true, 1000), Some(101));
    assert_eq!(five(&st).0, Some(at_ms(1000)));
    st.tick(1600);
    let logs = capture_logs(|| {
        assert_eq!(bind(&mut st, &me, 5, true, 1700), None, "二重の有効化");
        for (on, at) in [(true, 1800), (false, 1900)] {
            bind(&mut st, &me, 7, on, at);
            assert_eq!(five(&st), (None, Some(102)));
        }
        assert_eq!(st.tick(2500), []);
    });
    assert_eq!(count(&logs, "runonce を鳴らした"), 0, "{logs:#?}");

    assert_eq!(dress(&mut st, false, 3000), None);
    assert_eq!(st.tick(3100), []);
    assert_eq!(dress(&mut st, true, 4000), Some(101));
    assert_eq!(five(&st).0, Some(at_ms(4000)));
    assert_eq!(dress(&mut st, false, 4200), None);
    assert_eq!(st.tick(4700), []);
    assert_eq!(five(&st), (None, None));
}

// ── 抽選・周期・文字 ────────────────────────────────────────────────────

/// 無効の間は境目を越えても乱数を引かず `Show` も 0 件。有効になった次の境目から引く。
#[test]
fn an_undressed_lottery_part_draws_nothing_and_shows_nothing() {
    for interval in ["bind+sometimes", "bind+rarely", "bind+runonce+random,5"] {
        let mut st = stage(&anim(5, interval), &[]);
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
        assert_eq!(dress(&mut st, false, 4300), None, "{interval}");
        assert_eq!(st.tick(5000), [], "{interval}");
        assert_eq!(calls(&probe), 1, "{interval}");
    }
}

/// 抽選の境目の刻みで新しく見えた部品は、抽選せずに見えた時刻から先の 1 回を鳴らし、次の境目から抽選する。同じ部品の
/// ほかの抽選は、その刻みでも今までどおり引く。
#[test]
fn the_first_play_of_a_newly_shown_part_never_loses_to_the_lottery() {
    for (interval, binds) in [
        ("bind+runonce+random,5", &[5][..]),
        ("runonce+random,5", &[]),
    ] {
        let lines = format!("{}{}", anim(5, interval), anim(6, "random,5"));
        let mut st = stage(&lines, binds);
        let probe = rig_draws(&mut st, &[0, 0]);
        st.show(3, 0);
        st.tick(1000);
        assert_eq!((calls(&probe), clock(&st, 5)), (0, None), "{interval}");
        let logs = capture_logs(|| {
            st.tick(2100);
            assert_eq!(calls(&probe), 1, "{interval}: 番号 6 の分だけ");
            assert_eq!(play(&st, 6).0, Some(at_ms(2100)), "{interval}");
            assert_eq!(five(&st), (None, Some(102)), "{interval}: 1500 からの 1 回");
            st.tick(3000);
            assert_eq!(five(&st), (Some(at_ms(3000)), Some(101)), "{interval}");
        });
        assert_eq!(count(&logs, "runonce を鳴らした"), 1, "{interval}");
        // 番号 6 と、次の境目の番号 5。
        assert_eq!(count(&logs, "抽選発火"), 2, "{interval}: {logs:#?}");
    }
}

/// 周期は有効になった時刻から数え、無効の間に過ぎた周を後から鳴らさない。先の 1 回をつなぐと有効になった時刻にも
/// 鳴る。
#[test]
fn bound_periods_of_a_part_count_from_the_dress() {
    for (interval, starts) in [
        ("bind+periodic,1", vec![4300, 5300]),
        ("bind+runonce+periodic,1", vec![3300, 4300, 5300]),
    ] {
        let mut st = stage(&anim(5, interval), &[]);
        st.show(0, 0);
        for t in [1100, 2200, 3200] {
            assert_eq!(st.tick(t), [], "{interval}");
        }
        dress(&mut st, true, 3300);
        let mut seen = Vec::from_iter(five(&st).0);
        let logs = capture_logs(|| {
            for t in [3400, 4250, 4350, 5250, 5350] {
                st.tick(t);
                seen.extend(five(&st).0);
            }
        });
        seen.dedup();
        let starts: Vec<_> = starts.into_iter().map(at_ms).collect();
        assert_eq!(seen, starts, "{interval}");
        assert_eq!(
            count(&logs, "periodic を鳴らした"),
            2,
            "{interval}: 同じ周を 2 度鳴らさない"
        );
        dress(&mut st, false, 5400);
        assert_eq!(st.tick(7000), [], "{interval}");
    }
}

/// 文字は有効になった後に現れた分だけを数える（1 字 50ms で 1000 から 9 字。1060 までの 2 字は数えない）。
#[test]
fn bound_talk_of_a_part_counts_glyphs_after_the_dress() {
    for (interval, first) in [
        ("bind+talk,3", None),
        ("bind+runonce+talk,3", Some(at_ms(1060))),
    ] {
        let mut st = stage(
            &format!(
                "animation5.interval,{interval}\nanimation5.pattern0,overlay,101,0\n\
                 animation5.pattern1,overlay,-1,40\n"
            ),
            &[],
        );
        st.show(0, 0);
        st.hear(1000, text(dola::TimeSpan::ZERO, "0", NINE));
        assert_eq!(st.tick(1055), []);
        dress(&mut st, true, 1060);
        assert_eq!(five(&st).0, first, "{interval}");
        for (t, at) in [(1160, None), (1210, Some(1200)), (1360, Some(1350))] {
            st.tick(t);
            assert_eq!(five(&st).0, at.map(at_ms), "{interval} {t}");
        }
        dress(&mut st, false, 1380);
        st.hear(1500, text(dola::TimeSpan::ZERO, "0", NINE));
        assert_eq!(st.tick(2500), [], "{interval}");
    }
}

// ── 見え直し ────────────────────────────────────────────────────────────

/// 見えなくなった部品の先の 1 回は、再生中の時計ごと捨てられ、見え直した時刻から鳴り直す。
#[test]
fn a_part_shown_again_plays_its_first_play_again() {
    for (interval, binds) in [
        ("bind+runonce", &[5][..]),
        ("bind+runonce+random,5", &[5]),
        ("runonce+random,5", &[]),
        ("bind+runonce+periodic,9", &[5]),
    ] {
        let mut st = stage(&anim(5, interval), binds);
        st.show(0, 100);
        assert_eq!(five(&st).0, Some(at_ms(100)), "{interval}");
        st.show(2, 300);
        assert_eq!(clock(&st, 5), None, "{interval}");
        st.show(0, 400);
        assert_eq!(five(&st), (Some(at_ms(400)), Some(101)), "{interval}");
    }
}

/// 見えていない間に付け外しした部品は、見えた時刻と有効に戻った時刻の遅い方から始まる。
#[test]
fn a_part_redressed_while_unseen_starts_from_the_later_time() {
    for interval in ["bind+runonce", "bind+runonce+random,5"] {
        // 面 3 の部品は 1500 に見える。1200 に戻せば 1500 から、1700 に戻せば 1700 から。
        for (on, expected) in [(1200, 1500), (1700, 1700)] {
            let mut st = stage(&anim(5, interval), &[5]);
            st.show(3, 0);
            dress(&mut st, false, 1100);
            dress(&mut st, true, on);
            st.tick(1800);
            assert_eq!(five(&st).0, Some(at_ms(expected)), "{interval} {on}");
        }
    }
    // 見えない間に付け外しした `bind+always` は見えた評価から。付け外しが無ければ単独の `always` と同じく続きから。
    for (redress, expected) in [(true, 2000), (false, 0)] {
        let mut st = stage(ALWAYS, &[5]);
        st.show(0, 0);
        st.show(2, 500);
        if redress {
            dress(&mut st, false, 1000);
            dress(&mut st, true, 1500);
        }
        st.show(0, 2000);
        assert_eq!(five(&st).0, Some(at_ms(expected)), "{redress}");
    }
}

// ── 無効の間の呼び出し ──────────────────────────────────────────────────

/// 無効の間に `start` で呼ばれた部品の再生は、新しく見えた合図・見えていた刻み・刻みの途中で見えた部品のどれでも
/// 1 度も絵に出ず、次の刻みまでに止まる。有効なら動く。`bind+random` は新しく見えた合図で頭のコマを出す。
#[test]
fn a_call_in_an_undressed_part_is_never_drawn() {
    let caller = |wait: i64| {
        format!(
            "animation6.interval,runonce\nanimation6.pattern0,overlay,103,0\n\
             animation6.pattern1,overlay,103,{wait}\nanimation6.pattern2,start,5\n"
        )
    };
    for (face, wait, called) in [(0, 0, 0), (0, 300, 300), (3, 0, 1500)] {
        for lines in [
            anim(5, "bind+runonce"),
            anim(5, "bind+sometimes"),
            ALWAYS.to_string(),
        ] {
            let lines = format!("{lines}{}", caller(wait));
            let mut st = stage(&lines, &[]);
            let logs = capture_logs(|| {
                st.show(face, 0);
                assert_eq!(five(&st).1, None, "{lines}");
                for t in [called + 50, called + 100, called + 600] {
                    st.tick(t);
                    assert_eq!(five(&st).1, None, "{lines} {t}");
                }
            });
            assert_eq!(clock(&st, 5), None, "{lines}");
            assert_eq!(count(&logs, STOPPED), 1, "{lines}: {logs:#?}");
        }
        let mut st = stage(
            &format!("{}{}", anim(5, "bind+sometimes"), caller(wait)),
            &[5],
        );
        st.show(face, 0);
        st.tick(called + 50);
        assert_eq!(five(&st), (Some(at_ms(called)), Some(101)), "{face} {wait}");
    }

    let mut st = stage(&format!("{}{}", anim(5, "bind+random,5"), caller(0)), &[]);
    st.show(0, 0);
    assert_eq!(five(&st), (Some(at_ms(0)), Some(101)));
    st.tick(50);
    assert_eq!(five(&st), (None, None));
}

// ── 静止の bind+always の先 ─────────────────────────────────────────────

/// 一番上の面 0 は待ちの合計 0 の `interval` の `always` で部品 100 を指し、部品 100 は自分の `runonce` を持つ舞台。
fn rest_stage(interval: &str, binds: &[u32]) -> Stage {
    bare_stage(
        &format!(
            "surface0\n{{\nanimation5.interval,{interval}\nanimation5.pattern0,overlay,100,0\n}}\n\
             surface100\n{{\nanimation6.interval,runonce\nanimation6.pattern0,overlay,101,0\n\
             animation6.pattern1,overlay,102,9000\n}}\n\
             surface101\n{{\n}}\nsurface102\n{{\n}}\n"
        ),
        binds,
    )
}

/// 静止の `bind+always` の先の部品の animation は、着せ替えが有効になった時刻（付け直せばその時刻）から始まり、
/// 単独の `always` の先は面が見えた時刻のまま。
#[test]
fn a_part_behind_a_resting_bound_always_starts_from_the_dress() {
    for (interval, first, second) in [
        ("bind+always", Some(at_ms(1500)), Some(at_ms(2600))),
        ("always", Some(at_ms(0)), Some(at_ms(0))),
    ] {
        let mut st = rest_stage(interval, &[]);
        st.show(0, 0);
        st.tick(500);
        dress(&mut st, true, 1500);
        st.tick(1600);
        assert_eq!(play(&st, 6).0, first, "{interval}");
        dress(&mut st, false, 2000);
        dress(&mut st, true, 2600);
        st.tick(2700);
        assert_eq!(play(&st, 6).0, second, "{interval}");
    }
}
