//! 表が interval の `+` の組み合わせを引き金と印へ写し、動かさないものに `warn!` を残す檻。
//!
//! 入力は `surfaces.txt` の本文そのもの（解析を経る実経路）で組む。

use std::num::NonZeroU32;

use areka_emo_compose::BindSet;
use dola::time::testing::ms;

use super::super::{LapLength, LoopTrigger};
use crate::table::SlotGates;
use crate::test_support::{count, table_and_logs, table_of, warns};

const ADOPTED: &str = "interval の組み合わせを採録";

/// 面 7 の animation 3（待ち 0・50・30）の間隔の語だけを差し替えた本文。
fn surface7_with(interval: &str) -> String {
    format!(
        "surface7\n{{\nanimation3.interval,{interval}\n\
         animation3.pattern0,overlay,10,0,0,0\n\
         animation3.pattern1,overlay,11,50,0,0\n\
         animation3.pattern2,overlay,-1,30,0,0\n}}\n"
    )
}

fn always_80() -> LoopTrigger {
    LoopTrigger::Always {
        lap: LapLength::Fixed(ms(80)),
        laps: None,
    }
}

fn talk(every: u32) -> LoopTrigger {
    LoopTrigger::Talk {
        every: NonZeroU32::new(every).expect("正"),
    }
}

/// 動く組み合わせは、始める語を単独で書いたときの引き金と 2 つの印で採り、採った記録を 1 行残す。
#[test]
fn combinations_are_adopted_with_the_word_trigger_and_marks() {
    let ten_secs = LoopTrigger::Periodic { period: ms(10_000) };
    // (間隔の語, 引き金, 着せ替えが要るか, 先に 1 回鳴らすか)
    let cases = [
        ("bind+always", always_80(), true, false),
        ("always+bind", always_80(), true, false),
        ("bind+runonce", LoopTrigger::Runonce, true, false),
        ("bind+sometimes", LoopTrigger::Random { k: 2 }, true, false),
        ("bind+rarely", LoopTrigger::Random { k: 4 }, true, false),
        ("bind+periodic,10", ten_secs, true, false),
        ("talk+bind,3", talk(3), true, false),
        (
            "bind+runonce+random,5",
            LoopTrigger::Random { k: 5 },
            true,
            true,
        ),
        (
            "sometimes+runonce+bind",
            LoopTrigger::Random { k: 2 },
            true,
            true,
        ),
        (
            "bind+runonce+rarely",
            LoopTrigger::Random { k: 4 },
            true,
            true,
        ),
        ("bind+runonce+periodic,10", ten_secs, true, true),
        ("bind+runonce+talk,3", talk(3), true, true),
        (
            "runonce+random,5",
            LoopTrigger::Random { k: 5 },
            false,
            true,
        ),
        (
            "runonce+sometimes",
            LoopTrigger::Random { k: 2 },
            false,
            true,
        ),
        ("runonce+rarely", LoopTrigger::Random { k: 4 }, false, true),
        ("runonce+periodic,10", ten_secs, false, true),
        ("runonce+talk,3", talk(3), false, true),
    ];
    for (interval, trigger, needs_bind, once_first) in cases {
        let (table, logs) = table_and_logs(&surface7_with(interval));
        let [anim] = table.animations(7) else {
            panic!("{interval} は 1 本採る: {logs:?}");
        };
        assert_eq!(
            (anim.id, anim.trigger, anim.needs_bind, anim.once_first),
            (3, trigger, needs_bind, once_first),
            "{interval}"
        );
        assert_eq!(anim.frames.len(), 3, "{interval}");
        assert_eq!(table.has_bound(), needs_bind, "{interval}");

        let adopted: Vec<_> = logs.iter().filter(|l| l.contains(ADOPTED)).collect();
        assert_eq!(adopted.len(), 1, "{interval}: {logs:?}");
        assert!(
            adopted[0].contains("level=DEBUG")
                && adopted[0].contains("surface_id=7")
                && adopted[0].contains("animation_id=3")
                && adopted[0].contains(&format!("trigger={trigger:?}")),
            "{interval}: {}",
            adopted[0]
        );
        assert!(warns(&logs).is_empty(), "{interval}: {logs:?}");
    }
}

/// `bind+random,数値` は専用の引き金のまま印を付けず、記録の行も足さない。
#[test]
fn bind_random_keeps_its_trigger_without_marks_or_lines() {
    for interval in ["bind+random,5", "random+bind,5"] {
        let (table, logs) = table_and_logs(&surface7_with(interval));
        let [anim] = table.animations(7) else {
            panic!("{interval} は 1 本採る: {logs:?}");
        };
        assert_eq!(
            (anim.trigger, anim.needs_bind, anim.once_first),
            (LoopTrigger::BindRandom { k: 5 }, false, false),
            "{interval}"
        );
        assert!(!table.has_bound() && !table.is_continuous(), "{interval}");
        assert!(logs.is_empty(), "{interval}: {logs:?}");
    }
}

/// 動かさない組み合わせは採らず、面・animation の番号・元の綴り・理由つきの `warn!` を 1 行だけ残す。
#[test]
fn refused_combinations_warn_once_with_spelling_and_reason() {
    let cases = [
        ("bind+", "語が無い"),
        ("+always", "語が無い"),
        ("bind++always", "語が無い"),
        ("bind+never", "知らない語"),
        ("bind+yen-e", "知らない語"),
        ("bind+hoge", "知らない語"),
        ("Bind+always", "知らない語"),
        ("bind+bind", "同じ語を 2 度"),
        ("bind+always+always", "同じ語を 2 度"),
        ("always+runonce", "`always` につなげるのは `bind` だけ"),
        (
            "bind+always+random,5",
            "`always` につなげるのは `bind` だけ",
        ),
        ("bind+random+periodic,5", "数値を取る語が 2 つ以上"),
        ("bind+sometimes+rarely", "始める語が 2 つ以上"),
        ("bind+sometimes+talk,3", "始める語が 2 つ以上"),
        ("random,5+bind", "末尾に書く"),
        ("bind+random,5+runonce", "末尾に書く"),
        ("bind+periodic", "数値が無いか"),
        ("bind+talk,0", "数値が無いか"),
        ("bind+random,0", "数値が無いか"),
        ("bind+random,abc", "数値が無いか"),
    ];
    for (interval, reason) in cases {
        let (table, logs) = table_and_logs(&surface7_with(interval));
        assert!(table.is_empty(), "{interval}: {logs:?}");
        assert!(!table.has_bound() && !table.is_continuous(), "{interval}");
        assert_eq!(logs.len(), 1, "{interval} の記録は 1 行だけ: {logs:?}");
        let line = &logs[0];
        for part in [
            "level=WARN",
            "surface_id=7",
            "animation_id=3",
            &format!("vocab=\"{interval}\""),
            "reason=",
            reason,
        ] {
            assert!(line.contains(part), "{interval} に {part}: {line}");
        }
    }
}

/// `warn!` は表を 1 回組むごとに、サーフェスと animation の組ごとに 1 行。ほかの animation は採る。
#[test]
fn refused_combinations_warn_per_animation_and_leave_the_rest() {
    let animation = |id: u32, interval: &str| {
        format!(
            "animation{id}.interval,{interval}\nanimation{id}.pattern0,overlay,10,0,0,0\n\
             animation{id}.pattern1,overlay,-1,50,0,0\n"
        )
    };
    let text = format!(
        "surface1\n{{\n{}{}{}}}\nsurface2\n{{\n{}}}\n",
        animation(1, "bind+never"),
        animation(2, "bind+always"),
        animation(3, "bind+talk"),
        animation(1, "bind+never"),
    );
    for _ in 0..2 {
        let (table, logs) = table_and_logs(&text);
        let ids: Vec<u32> = table.animations(1).iter().map(|a| a.id).collect();
        assert_eq!(ids, vec![2], "動く組み合わせだけを採る");
        assert!(table.animations(2).is_empty());
        let w = warns(&logs);
        assert_eq!(w.len(), 3, "{logs:?}");
        for (surface, anim) in [(1, 1), (1, 3), (2, 1)] {
            let ids = [
                format!("surface_id={surface} "),
                format!("animation_id={anim} "),
            ];
            assert_eq!(
                w.iter()
                    .filter(|l| ids.iter().all(|id| l.contains(id.as_str())))
                    .count(),
                1,
                "面 {surface} の animation {anim}: {w:?}"
            );
        }
    }
}

/// コマなし・待ちの合計 0 は、単独の語と同じ理由の `warn!` 1 行で採らず、採った記録も残さない。
#[test]
fn empty_and_zero_lap_combinations_fall_to_the_single_word_warns() {
    let cases = [
        ("bind+always", "", "コマ列が空のアニメは非採録"),
        ("bind+runonce", "", "コマ列が空のアニメは非採録"),
        ("runonce+random,5", "", "コマ列が空のアニメは非採録"),
        (
            "bind+always",
            "animation2.pattern0,overlay,30,0,0,0\nanimation2.pattern1,overlay,31,0,0,0\n",
            "待ち時間の合計が 0",
        ),
        (
            "bind+always",
            "animation2.pattern0,import,a.png,0,0,0\n",
            "待ち時間の合計が 0",
        ),
    ];
    for (interval, patterns, reason) in cases {
        let text = format!("surface7\n{{\nanimation2.interval,{interval}\n{patterns}}}\n");
        let (table, logs) = table_and_logs(&text);
        assert!(table.animations(7).is_empty(), "{interval}: {logs:?}");
        assert!(!table.has_bound() && !table.is_continuous(), "{interval}");
        let reasons: Vec<_> = warns(&logs)
            .into_iter()
            .filter(|l| l.contains(reason))
            .collect();
        assert_eq!(reasons.len(), 1, "{interval}: {logs:?}");
        assert!(
            reasons[0].contains("surface_id=7") && reasons[0].contains("animation_id=2"),
            "{interval}: {}",
            reasons[0]
        );
        assert_eq!(count(&logs, ADOPTED), 0, "{interval}: {logs:?}");
    }
}

/// 抽選だけの組み合わせでも、着せ替えが要るなら刻みが要る（無効にした更新で絵を消すため）。
#[test]
fn bound_lottery_makes_the_table_continuous() {
    let bound = table_of(&surface7_with("bind+sometimes"));
    assert!(!bound.has_animated_parts() && !bound.has_triggers());
    assert!(bound.has_bound() && bound.is_continuous());
    assert!(!table_of(&surface7_with("sometimes")).is_continuous());
}

/// 3 語の判定を通るのは 3 語と「先に 1 回」。着せ替えの条件は、要るものだけが自分の番号で見る。
#[test]
fn word_and_dressed_queries_follow_the_marks() {
    let (on, off) = (BindSet::from_ids([3]), BindSet::from_ids([4]));
    // (間隔の語, 3 語の判定を通るか, 無効でも条件を満たすか)
    let cases = [
        ("bind+always", false, false),
        ("bind+sometimes", false, false),
        ("bind+runonce", true, false),
        ("bind+talk,3", true, false),
        ("bind+runonce+random,5", true, false),
        ("runonce+random,5", true, true),
        ("bind+random,5", false, true),
        ("random,5", false, true),
        ("always", false, true),
        ("runonce", true, true),
        ("periodic,3", true, true),
    ];
    for (interval, word, without_bind) in cases {
        let table = table_of(&surface7_with(interval));
        let anim = &table.animations(7)[0];
        assert_eq!(anim.has_word(), word, "{interval}");
        let gates = |binds| SlotGates { binds, hover: None };
        assert!(anim.may_start(&gates(&on)), "{interval}");
        assert_eq!(anim.may_start(&gates(&off)), without_bind, "{interval}");
    }
}

/// `+` の無い語の記録には、組み合わせの行が混ざらない。
#[test]
fn single_words_leave_no_combination_lines() {
    for interval in ["always", "runonce", "talk,3", "sometimes", "yen-e", "never"] {
        let (_, logs) = table_and_logs(&surface7_with(interval));
        assert_eq!(count(&logs, "組み合わせ"), 0, "{interval}: {logs:?}");
    }
}
