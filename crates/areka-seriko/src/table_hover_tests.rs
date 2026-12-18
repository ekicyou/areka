//! 表が hover の語を引き金と名前へ写し、読まない形とどこにも無い名前に `warn!` を残す檻。

use areka_emo_compose::{BindSet, EmoWorld};
use dola::time::testing::ms;
use log_capture_kit::{LineFormat, capture_lines};

use super::super::{AnimationTable, LapLength, LoopTrigger};
use crate::test_support::{count, table_and_logs, warns};

const UNKNOWN: &str = "hover_region_unknown";

/// 面 7 に当たり判定「閉じる」を置き、animation 3（待ち 0・50・30）の間隔の語だけを差し替えた本文。
fn surface7_with(interval: &str) -> String {
    format!(
        "surface7\n{{\ncollision0,0,0,10,10,閉じる\n\
         animation3.interval,{interval}\n\
         animation3.pattern0,overlay,10,0,0,0\n\
         animation3.pattern1,overlay,11,50,0,0\n\
         animation3.pattern2,overlay,-1,30,0,0\n}}\n"
    )
}

fn shell_table_and_logs(text: &str) -> (AnimationTable, Vec<String>) {
    let world = EmoWorld::build(&areka_parsers::shell::parse(text));
    capture_lines(LineFormat::LevelTargetFields, || {
        AnimationTable::from_shell_world(&world)
    })
}

/// ループの形は単独の `always`、1 回の形は単独の `runonce` と同じ引き金で、名前を書いたまま持つ。
#[test]
fn hover_words_map_to_always_and_runonce_with_the_region() {
    let always = LoopTrigger::Always {
        lap: LapLength::Fixed(ms(80)),
        laps: None,
    };
    let cases = [
        ("hover,閉じる", always),
        ("hover+runonce,閉じる", LoopTrigger::Runonce),
        ("runonce+hover,閉じる", LoopTrigger::Runonce),
    ];
    for (interval, trigger) in cases {
        let (table, logs) = shell_table_and_logs(&surface7_with(interval));
        let [anim] = table.animations(7) else {
            panic!("{interval} は 1 本採る: {logs:?}");
        };
        assert_eq!(
            (
                anim.id,
                anim.trigger,
                anim.needs_bind,
                anim.once_first,
                anim.hover.as_deref()
            ),
            (3, trigger, false, false, Some("閉じる")),
            "{interval}"
        );
        assert_eq!(anim.frames.len(), 3, "{interval}");
        assert!(warns(&logs).is_empty(), "{interval}: {logs:?}");
    }
}

/// 名前を見る門ができるまで、hover の animation は着せ替えの門でも引き金の判定でも閉じている。
#[test]
fn hover_animations_stay_closed_without_the_name_gate() {
    for interval in ["hover,閉じる", "hover+runonce,閉じる"] {
        let (table, _) = shell_table_and_logs(&surface7_with(interval));
        let [anim] = table.animations(7) else {
            panic!("{interval} は 1 本採る");
        };
        assert!(!anim.dressed(&BindSet::from_ids([3])), "{interval}");
        assert!(!anim.has_word(), "{interval}");
    }
}

/// 読まない 3 つの形は採らず、面・animation の番号・元の綴り・新しい理由つきの `warn!` を 1 行残す。
#[test]
fn refused_hover_forms_warn_once_with_spelling_and_reason() {
    let cases = [
        ("hover", "当たり判定の名前が無い"),
        ("hover,", "当たり判定の名前が無い"),
        ("hover,閉じる,1", "名前 1 つだけ"),
        ("bind+hover,閉じる", "つなげるのは `runonce` だけ"),
        ("hover+always,閉じる", "つなげるのは `runonce` だけ"),
        ("hover+random,5", "つなげるのは `runonce` だけ"),
    ];
    for (interval, reason) in cases {
        let (table, logs) = table_and_logs(&surface7_with(interval));
        assert!(table.animations(7).is_empty(), "{interval}");
        let w = warns(&logs);
        assert_eq!(w.len(), 1, "{interval}: {logs:?}");
        assert!(
            w[0].contains("surface_id=7")
                && w[0].contains("animation_id=3")
                && w[0].contains(reason)
                && w[0].contains("hover_interval_refused"),
            "{interval}: {}",
            w[0]
        );
    }
}

/// どの面にも無い名前は、名前・面・animation の番号つきの `warn!` を読み込み 1 回につき 1 回出す。
/// 名前は大文字・小文字を区別して比べ、ほかの面の当たり判定の名前でも当たる。
#[test]
fn unknown_region_warns_once_per_load() {
    let text = "surface7\n{\ncollision0,0,0,10,10,閉じる\n\
                animation3.interval,hover,Head\n\
                animation3.pattern0,overlay,10,50,0,0\n\
                animation4.interval,hover+runonce,頭\n\
                animation4.pattern0,overlay,11,0,0,0\n}\n\
                surface8\n{\ncollision0,0,0,10,10,head\n\
                collision1,0,0,10,10,頭\n}\n";
    let (table, logs) = shell_table_and_logs(text);
    assert_eq!(table.animations(7).len(), 2);
    assert_eq!(count(&logs, UNKNOWN), 1, "{logs:?}");
    let w = warns(&logs);
    assert_eq!(w.len(), 1, "{logs:?}");
    assert!(
        w[0].contains("region=\"Head\"")
            && w[0].contains("surface_id=7")
            && w[0].contains("animation_id=3"),
        "{}",
        w[0]
    );

    let (_, again) = shell_table_and_logs(text);
    assert_eq!(count(&again, UNKNOWN), 1, "{again:?}");
}

/// バルーンの表（`from_world`）では名前を照合しない。
#[test]
fn balloon_tables_do_not_check_regions() {
    let (table, logs) = table_and_logs(
        "surface7\n{\nanimation3.interval,hover,どこにも無い\n\
         animation3.pattern0,overlay,10,50,0,0\n}\n",
    );
    assert_eq!(table.animations(7).len(), 1);
    assert_eq!(count(&logs, UNKNOWN), 0, "{logs:?}");
}
