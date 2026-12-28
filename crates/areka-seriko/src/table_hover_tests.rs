//! 表が hover の語を引き金と名前へ写し、読まない形とどこにも無い名前に `warn!` を残す檻。

use areka_emo_compose::{BindSet, EmoWorld};
use dola::time::testing::ms;
use log_capture_kit::{LineFormat, capture_lines};

use super::super::{AnimationTable, LapLength, LoopTrigger};
use crate::table::SlotGates;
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

/// 待ちが範囲のループの形は、単独の `always` と同じ周の決め方になる（最小の待ちが 0 でも止まった絵にしない）。
#[test]
fn a_ranged_hover_loop_laps_like_a_lone_always() {
    let lines = |interval: &str| {
        format!(
            "surface7\n{{\ncollision0,0,0,10,10,閉じる\n\
             animation3.interval,{interval}\n\
             animation3.pattern0,overlay,10,0-500,0,0\n\
             animation3.pattern1,overlay,11,0-500,0,0\n}}\n"
        )
    };
    let trigger = |interval: &str| {
        let (table, logs) = shell_table_and_logs(&lines(interval));
        let [anim] = table.animations(7) else {
            panic!("{interval} は 1 本採る: {logs:?}");
        };
        anim.trigger
    };
    assert_eq!(trigger("hover,閉じる"), trigger("always"));
    assert!(matches!(
        trigger("hover,閉じる"),
        LoopTrigger::Always {
            lap: LapLength::Paced,
            ..
        }
    ));
}

/// 始める門は名前の完全一致を見る。続ける門はループの形だけが名前を見る。部品と書き出しの門は閉じている。
#[test]
fn hover_gates_match_the_name_exactly() {
    let binds = BindSet::default();
    let gates = |hover| SlotGates {
        binds: &binds,
        hover,
    };
    for (interval, once) in [("hover,閉じる", false), ("hover+runonce,閉じる", true)] {
        let (table, _) = shell_table_and_logs(&surface7_with(interval));
        let [anim] = table.animations(7) else {
            panic!("{interval} は 1 本採る");
        };
        assert!(anim.may_start(&gates(Some("閉じる"))), "{interval}");
        assert!(anim.may_continue(&gates(Some("閉じる"))), "{interval}");
        for other in [None, Some("閉じ"), Some("閉じる "), Some("頭")] {
            assert!(!anim.may_start(&gates(other)), "{interval} {other:?}");
            assert_eq!(
                anim.may_continue(&gates(other)),
                once,
                "{interval} {other:?}"
            );
        }
        assert_eq!(anim.has_word(), once, "{interval}");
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

fn keys_and_logs(shell: &str, keys: &[(u32, u32, &str)]) -> Vec<String> {
    let mut groups = areka_parsers::package::BindGroupDefaults::new();
    for &(scope, group, name) in keys {
        groups
            .entry(scope)
            .or_default()
            .hover
            .insert(group, areka_parsers::shell::CollisionName::new(name.into()));
    }
    let binds = crate::DefaultBinds::from_groups(&groups);
    let world = EmoWorld::build(&areka_parsers::shell::parse(shell));
    let table = AnimationTable::from_world(&world);
    capture_lines(LineFormat::LevelTargetFields, || {
        table.check_hover_keys(&binds)
    })
    .1
}

/// 名前が無い鍵と bind の animation が無い組は、鍵ごとにそれぞれ 1 回ずつ `warn!` を出し、そろった鍵は黙る。
#[test]
fn hover_keys_warn_once_per_missing_name_and_missing_bind_animation() {
    let shell = "surface7\n{\ncollision0,0,0,10,10,閉じる\n\
                 animation30.interval,bind\n\
                 animation30.pattern0,overlay,10,50,0,0\n\
                 animation31.interval,bind+runonce\n\
                 animation31.pattern0,overlay,11,50,0,0\n\
                 animation32.interval,bind+random,5\n\
                 animation32.pattern0,overlay,12,50,0,0\n}\n";
    let logs = keys_and_logs(
        shell,
        &[
            (0, 30, "閉じる"),
            (0, 31, "閉じる"),
            (0, 32, "閉じる"),
            (1, 40, "頭"),
            (1, 30, "閉じる"),
        ],
    );
    let w = warns(&logs);
    assert_eq!(w.len(), 2, "{logs:?}");
    assert!(!w.iter().any(|l| l.contains("group=32")), "{logs:?}");
    assert!(
        w.iter().any(|l| l.contains("hover_region_unknown")
            && l.contains("scope=1")
            && l.contains("group=40")
            && l.contains("region=\"頭\"")),
        "{logs:?}"
    );
    assert!(
        w.iter()
            .any(|l| l.contains("hover_bindgroup_without_bind_animation")
                && l.contains("scope=1")
                && l.contains("group=40")),
        "{logs:?}"
    );
}

/// 番号だけが同じ相手のアニメーションは、自前の組に当たるものに数えない。
#[test]
fn a_lent_animation_of_the_same_number_does_not_serve_an_own_hover_key() {
    let mut world = EmoWorld::build(&areka_parsers::shell::parse(
        "surface7\n{\ncollision0,0,0,10,10,閉じる\nanimation30.interval,bind\n\
         animation30.pattern0,overlay,10,0,0,0\n}\n",
    ));
    let lender = areka_parsers::shell::LenderId(1);
    let lenders = areka_emo_compose::Lenders::new(
        "home".into(),
        Vec::new(),
        [(7, (lender, 7))].into(),
        [((lender, 30), 1030)].into(),
    );
    world.set_lenders(std::sync::Arc::new(lenders), Default::default());
    let table = AnimationTable::from_world(&world);
    let mut groups = areka_parsers::package::BindGroupDefaults::new();
    let name = areka_parsers::shell::CollisionName::new("閉じる".into());
    groups.entry(0).or_default().hover.insert(30, name);
    let (_, logs) = capture_lines(LineFormat::LevelTargetFields, || {
        table.check_hover_keys(&crate::DefaultBinds::from_groups(&groups))
    });
    assert_eq!(count(&logs, "hover_bindgroup_without_bind_animation"), 1);
}
