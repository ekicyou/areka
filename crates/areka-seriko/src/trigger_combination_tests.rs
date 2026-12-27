//! 着せ替えの起点と「先に 1 回」の判定の決定論テスト。
//!
//! 文字が現れる時刻は序数からの偽の写しで渡し、判定の時刻は開始の時刻と見分けられるよう後ろに置く。

use super::*;
use crate::test_support::{capture_logs, count, scope};
use LoopTrigger::{Periodic, Random, Runonce, Talk};
use dola::time::testing::{at_ms, ms};
use std::num::NonZeroU32;

const PERIODIC: LoopTrigger = Periodic { period: ms(1000) };
const RANDOM: LoopTrigger = Random { k: 1 };
const TALK: LoopTrigger = Talk {
    every: NonZeroU32::new(3).expect("正"),
};

/// 番号 3 の animation（コマ列は判定が読まないので空）。
fn anim(trigger: LoopTrigger, needs_bind: bool, once_first: bool) -> LoopAnimation {
    LoopAnimation {
        id: 3,
        gate: 3,
        trigger,
        needs_bind,
        once_first,
        hover: None,
        options: Default::default(),
        frames: Vec::new(),
    }
}

/// 番号 3 が時刻 `at` に、文字を `counted` 数え終えたところで有効になった控え。
fn on(at: i64, counted: u64) -> BindsOn {
    BindsOn::from([(
        3,
        BindOn {
            at: at_ms(at),
            counted,
        },
    )])
}

fn armed_at(at: i64) -> Armed {
    Armed::arm(at_ms(at), true, None)
}

/// 序数 `g` の文字が 50 ms おきに現れる偽の写し（0 文字目が 1000 ms）。
fn every_50ms(g: u64) -> TimePoint {
    at_ms(1000 + g as i64 * 50)
}

/// 判定 1 回（呼び手と同じ順）: 始まった語と開始の時刻を古い順に返す。
fn judge(
    armed: &mut Armed,
    anim: &LoopAnimation,
    now: i64,
    playing: bool,
    talk: Option<&TalkWindow<'_>>,
    binds_on: Option<&BindsOn>,
) -> Vec<(LoopTrigger, TimePoint)> {
    armed
        .next_starts(anim, at_ms(now), talk, binds_on)
        .into_iter()
        .filter_map(|at| Some((armed.commit(anim, at, playing, binds_on)?, at)))
        .collect()
}

/// 序数 0 から数え始めた面で、`counted` 文字から `now_seen` 文字へ進んだ刻みの開始の時刻（面の見え始めは
/// 1000）。
fn talk_starts(
    anim: &LoopAnimation,
    (counted, now_seen): (u64, u64),
    binds_on: Option<&BindsOn>,
) -> Vec<TimePoint> {
    let window = TalkWindow {
        since: at_ms(1000),
        counted,
        prev_seen: counted,
        now_seen,
        wall: &every_50ms,
    };
    armed_at(1000).next_starts(anim, at_ms(90_000), Some(&window), binds_on)
}

// ── 起点 ─────────────────────────────────────────────────────────────────

/// 着せ替えが要れば、見え始めと有効になった時刻の遅い方。無効（控えに無い・控えが無い）か隠れていれば
/// 起点は無い。要らなければ、同じ番号の着せ替えが在っても見え始めのまま。
#[test]
fn origin_is_the_later_of_visible_and_dressed() {
    let (bound, free) = (anim(Runonce, true, false), anim(Runonce, false, false));
    let mut armed = armed_at(1000);

    assert_eq!(
        armed.origin(&bound, Some(&on(400, 0)), None),
        Some(at_ms(1000))
    );
    assert_eq!(
        armed.origin(&bound, Some(&on(1000, 0)), None),
        Some(at_ms(1000))
    );
    assert_eq!(
        armed.origin(&bound, Some(&on(2500, 0)), None),
        Some(at_ms(2500))
    );
    assert_eq!(
        armed.origin(&bound, Some(&BindsOn::new()), None),
        None,
        "無効"
    );
    assert_eq!(armed.origin(&bound, None, None), None, "控えが無い");
    assert_eq!(
        armed.origin(&free, Some(&on(2500, 0)), None),
        Some(at_ms(1000))
    );
    assert_eq!(armed.origin(&free, None, None), Some(at_ms(1000)));

    armed.hide();
    assert_eq!(
        armed.origin(&bound, Some(&on(2500, 0)), None),
        None,
        "隠れている"
    );
}

/// 有効になった時刻と文字の数えの控えは、番号でなく鍵で引く。
#[test]
fn dressed_time_and_count_are_looked_up_by_the_key() {
    let lent = |trigger| LoopAnimation {
        gate: 1003,
        ..anim(trigger, true, false)
    };
    let by_key = |at, counted| BindsOn::from([(1003, on(at, counted)[&3])]);
    let armed = armed_at(1000);
    assert_eq!(
        armed.origin(&lent(Runonce), Some(&by_key(2500, 0)), None),
        Some(at_ms(2500))
    );
    assert_eq!(
        armed.origin(&lent(Runonce), Some(&on(2500, 0)), None),
        None,
        "番号だけが同じ"
    );
    assert_eq!(
        talk_starts(&lent(TALK), (4, 9), Some(&by_key(1160, 4))),
        talk_starts(&anim(TALK, true, false), (4, 9), Some(&on(1160, 4)))
    );
}

/// `bind+runonce` は無効の間は鳴らず印も付かない。有効になった時刻に 1 回だけ始まる。
#[test]
fn bound_runonce_starts_once_at_the_dressed_time() {
    let a = anim(Runonce, true, false);
    let mut armed = armed_at(1000);
    let dressed = on(2500, 0);

    assert_eq!(
        judge(&mut armed, &a, 2000, false, None, Some(&BindsOn::new())),
        []
    );
    assert_eq!(
        judge(&mut armed, &a, 2516, false, None, Some(&dressed)),
        [(Runonce, at_ms(2500))]
    );
    assert_eq!(judge(&mut armed, &a, 2532, false, None, Some(&dressed)), []);
}

/// `bind+periodic` の周は遅い方の時刻から数える。無効の間に過ぎた周は、有効になっても鳴らない。
#[test]
fn bound_periodic_counts_laps_from_the_later_time() {
    let p = anim(PERIODIC, true, false);
    let mut armed = armed_at(1000);
    assert_eq!(judge(&mut armed, &p, 5400, false, None, None), [], "無効");

    let late = on(5500, 0);
    for now in [5500, 6000, 6499] {
        assert_eq!(judge(&mut armed, &p, now, false, None, Some(&late)), []);
    }
    assert_eq!(
        judge(&mut armed, &p, 6510, false, None, Some(&late)),
        [(PERIODIC, at_ms(6500))]
    );
    assert_eq!(judge(&mut armed, &p, 6520, false, None, Some(&late)), []);
    assert_eq!(
        judge(&mut armed, &p, 7510, false, None, Some(&late)),
        [(PERIODIC, at_ms(7500))],
        "判定済みの周も遅い方の時刻から数える"
    );

    assert_eq!(
        judge(
            &mut armed_at(1000),
            &p,
            2010,
            false,
            None,
            Some(&on(300, 0))
        ),
        [(PERIODIC, at_ms(2000))],
        "先に有効なら見え始めから"
    );
}

// ── 文字の数え ───────────────────────────────────────────────────────────

/// 見え始めより後に有効になったら、その時までに数え終えた文字の次から数える（無効の間の区切りは鳴らない）。
#[test]
fn bound_talk_counts_only_glyphs_after_dressing() {
    let t = anim(TALK, true, false);
    let dressed = on(1160, 4);

    assert_eq!(talk_starts(&t, (2, 4), None), [], "無効の間の 3 文字目");
    assert_eq!(talk_starts(&t, (4, 6), Some(&dressed)), [], "6 文字目");
    assert_eq!(
        talk_starts(&t, (6, 11), Some(&dressed)),
        [every_50ms(6), every_50ms(9)],
        "有効になってから 3 文字目と 6 文字目"
    );
    assert_eq!(
        talk_starts(&t, (2, 7), Some(&dressed)),
        [every_50ms(6)],
        "刻みの間に有効になった: 窓の頭の 2 文字は有効になる前"
    );
    assert_eq!(talk_starts(&t, (2, 3), Some(&dressed)), [], "数えの手前");
}

/// 見え始めの時刻以前に有効になっていたら控えの数は使わない。着せ替えの要らない `talk` と、どの窓でも同じ
/// 答えになる。
#[test]
fn bound_talk_dressed_before_visible_equals_plain_talk() {
    let (bound, plain) = (anim(TALK, true, false), anim(TALK, false, false));
    let elsewhere = on(1160, 4);
    for counted in 0..8 {
        for now_seen in 0..14 {
            let window = (counted, now_seen);
            let expected = talk_starts(&plain, window, None);
            for at in [400, 1000] {
                assert_eq!(
                    talk_starts(&bound, window, Some(&on(at, 2))),
                    expected,
                    "{at} {window:?}"
                );
            }
            assert_eq!(
                talk_starts(&plain, window, Some(&elsewhere)),
                expected,
                "着せ替えの要らない animation は控えを読まない: {window:?}"
            );
        }
    }
    assert_eq!(
        talk_starts(&plain, (2, 7), None),
        [every_50ms(2), every_50ms(5)]
    );
}

// ── 先の 1 回 ────────────────────────────────────────────────────────────

/// 起点で 1 回始まり、その後はつないだ語の決まりで始まる。遅れた判定では両方が古い順に返る。
#[test]
fn once_first_starts_at_the_origin_then_follows_the_joined_word() {
    let p = anim(PERIODIC, false, true);
    let mut armed = armed_at(1000);
    assert_eq!(
        judge(&mut armed, &p, 1016, false, None, None),
        [(Runonce, at_ms(1000))]
    );
    assert_eq!(judge(&mut armed, &p, 1032, false, None, None), []);
    assert_eq!(
        judge(&mut armed, &p, 2010, false, None, None),
        [(PERIODIC, at_ms(2000))]
    );

    assert_eq!(
        judge(&mut armed_at(1000), &p, 3100, false, None, None),
        [(Runonce, at_ms(1000)), (PERIODIC, at_ms(3000))],
        "遅れた判定"
    );

    let bound = anim(PERIODIC, true, true);
    let mut armed = armed_at(1000);
    assert_eq!(judge(&mut armed, &bound, 2100, false, None, None), []);
    assert_eq!(
        judge(&mut armed, &bound, 3510, false, None, Some(&on(2500, 0))),
        [(Runonce, at_ms(2500)), (PERIODIC, at_ms(3500))],
        "有効になった時刻から"
    );
}

/// 抽選とつないだ「先に 1 回」が返すのは 1 回だけ（抽選は別の所が引く）。
#[test]
fn once_first_with_a_lottery_word_yields_only_the_first_start() {
    let r = anim(RANDOM, false, true);
    let mut armed = armed_at(1000);
    assert_eq!(
        judge(&mut armed, &r, 1016, false, None, None),
        [(Runonce, at_ms(1000))]
    );
    assert_eq!(judge(&mut armed, &r, 9000, false, None, None), []);
}

/// 再生中に来た先の 1 回とつないだ語の回は見送り、再生が終わっても鳴らない。
#[test]
fn starts_judged_while_playing_are_skipped_for_good() {
    let p = anim(PERIODIC, false, true);
    let mut armed = armed_at(1000);
    assert_eq!(judge(&mut armed, &p, 2010, true, None, None), []);
    assert_eq!(judge(&mut armed, &p, 2900, false, None, None), []);
    assert_eq!(
        judge(&mut armed, &p, 3000, false, None, None),
        [(PERIODIC, at_ms(3000))],
        "次の周"
    );
}

/// 起点へ丸めた区切りは先の 1 回と重なるので、始まるのも記録も `runonce` の 1 件だけ。
#[test]
fn boundary_clamped_to_the_origin_merges_into_the_first_start() {
    let t = anim(TALK, false, true);
    let mut part = armed_at(1160);
    let window = TalkWindow {
        since: at_ms(1000),
        counted: 1,
        prev_seen: 1,
        now_seen: 7,
        wall: &every_50ms,
    };
    let mut started = Vec::new();
    let logs = capture_logs(|| {
        started = judge(&mut part, &t, 1310, false, Some(&window), None);
        for &(word, at) in &started {
            log_fired(t.id, word, at, &scope(), Slot::Shell, None);
        }
    });
    assert_eq!(
        started,
        [(Runonce, at_ms(1160)), (TALK, at_ms(1250))],
        "3 文字目（1100）は起点へ丸まって重なる"
    );
    let first: Vec<_> = logs
        .iter()
        .filter(|l| l.contains(&format!("started_at={}", at_ms(1160))))
        .collect();
    assert_eq!(first.len(), 1, "{logs:#?}");
    assert!(
        first[0].contains("level=INFO") && first[0].contains("runonce を鳴らした"),
        "{logs:#?}"
    );
    assert_eq!(count(&logs, "talk を鳴らした"), 1, "{logs:#?}");
}

// ── 番号 1 つを忘れる ────────────────────────────────────────────────────

/// 忘れた番号は印も周も無い状態へ戻り、新しい起点から始まる。ほかの番号の印は残る。
#[test]
fn forget_clears_only_the_given_animation() {
    let p = anim(PERIODIC, true, true);
    let other = LoopAnimation {
        id: 4,
        gate: 4,
        ..anim(Runonce, false, false)
    };
    let mut armed = armed_at(1000);
    let first = on(1000, 0);
    judge(&mut armed, &p, 5000, false, None, Some(&first));
    judge(&mut armed, &other, 5000, false, None, None);
    assert_eq!(judge(&mut armed, &p, 5500, false, None, Some(&first)), []);

    armed.forget(3);
    assert_eq!(
        judge(&mut armed, &p, 7010, false, None, Some(&on(6000, 0))),
        [(Runonce, at_ms(6000)), (PERIODIC, at_ms(7000))],
        "古い周（4 周目まで判定済み）を引き継がない"
    );
    assert_eq!(judge(&mut armed, &other, 7010, false, None, None), []);
}
