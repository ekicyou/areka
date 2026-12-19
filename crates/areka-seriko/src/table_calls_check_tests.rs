//! 8 語の誤りを読み込みのときに 1 度だけ記録する檻。
//!
//! 入力は `surfaces.txt` の本文そのもの（解析を経る実経路）で組む。

use std::collections::BTreeMap;

use areka_emo_compose::BindSet;
use dola::TimeSpan;
use dola::time::testing::at_ms;
use log_capture_kit::{LineFormat, capture_lines};

use super::FrameAct;
use crate::looper::{LoopRuntime, SerikoLoopConfig};
use crate::output::DisplayCommand;
use crate::resolve::SurfaceTarget;
use crate::state::{ScopeStates, Slot};
use crate::test_support::{KINDS, count, table_and_logs, warns};

/// 6 種の誤りを 1 件ずつ持つ面 10。
const SIX_KINDS: &str = "surface10\n{\n\
    animation0.interval,random,2\n\
    animation0.pattern0,overlay,100,50,0,0\n\
    animation0.pattern1,start,abc\n\
    animation0.pattern2,parallelstart,(1,7)\n\
    animation0.pattern3,insert,1\n\
    animation1.interval,bind\n\
    animation1.pattern0,overlay,101,0,0,0\n\
    animation1.pattern1,move,0,10,3,5\n\
    animation1.pattern2,insert,9\n\
    animation2.interval,bind\n\
    animation2.pattern0,overlay,102,0,0,0\n\
    animation2.pattern1,insert,2\n}\n";

/// 6 種がそれぞれ 1 度だけ、面・animation・pattern・語・原文の欄つきで出る。
#[test]
fn each_kind_is_warned_once_with_its_place() {
    let (_, logs) = table_and_logs(SIX_KINDS);
    for kind in KINDS {
        assert_eq!(count(&logs, kind), 1, "{kind}: {logs:#?}");
    }
    let warns = warns(&logs);
    assert_eq!(warns.len(), 6, "ほかの WARN は無い: {warns:#?}");
    let unreadable = warns.iter().find(|l| l.contains("要件 2.5")).unwrap();
    for field in [
        "surface_id=10",
        "animation_id=0",
        "pattern=1",
        "word=\"start\"",
        "target=\"abc\"",
    ] {
        assert!(unreadable.contains(field), "{field}: {unreadable}");
    }
    let missing = warns.iter().find(|l| l.contains("要件 5.1")).unwrap();
    assert!(missing.contains("missing=7"), "{missing}");
}

/// 純 `bind` の `move` は何もしないコマになる（待ち・X・Y も 0）。
#[test]
fn move_in_pure_bind_becomes_inert() {
    let (table, _) = table_and_logs(SIX_KINDS);
    let anim = table.animations(10).iter().find(|a| a.id == 1).unwrap();
    let f = &anim.frames[1];
    assert_eq!(
        (&f.act, f.wait.min(), f.x, f.y),
        (&FrameAct::Inert, TimeSpan::ZERO, 0, 0)
    );
    // 抽選で動く animation の呼び出しはそのまま働く（相手の欠けは実行時にその相手だけ何もしない）。
    let caller = table.animations(10).iter().find(|a| a.id == 0).unwrap();
    assert_eq!(
        caller.frames[2].act,
        FrameAct::Start {
            targets: [1, 7].into(),
            pick_one: false
        }
    );
}

/// `bind+always`・`bind+runonce` の `insert` は差し込み手にも相手にもならず、組ごとに 1 度だけ記録される。
#[test]
fn insert_with_a_bound_combination_is_warned_once() {
    for interval in ["bind+always", "bind+runonce"] {
        let hand = format!(
            "surface10\n{{\n\
            animation0.interval,{interval}\n\
            animation0.pattern0,overlay,100,100,0,0\n\
            animation0.pattern1,insert,1\n\
            animation1.interval,bind\n\
            animation1.pattern0,overlay,101,0,0,0\n}}\n"
        );
        let (_, logs) = table_and_logs(&hand);
        assert_eq!(warns(&logs).len(), 1, "{interval}: {logs:#?}");
        assert_eq!(count(&logs, "要件 6.6"), 1, "{interval}: {logs:#?}");

        let target = format!(
            "surface10\n{{\n\
            animation0.interval,bind\n\
            animation0.pattern0,insert,1\n\
            animation1.interval,{interval}\n\
            animation1.pattern0,overlay,101,100,0,0\n}}\n"
        );
        let (_, logs) = table_and_logs(&target);
        assert_eq!(warns(&logs).len(), 1, "{interval}: {logs:#?}");
        assert_eq!(count(&logs, "要件 6.5"), 1, "{interval}: {logs:#?}");
    }
}

/// 誤りの無い呼び出しと差し込みは何も記録しない。
#[test]
fn sound_calls_log_nothing() {
    let text = "surface10\n{\n\
        animation0.interval,random,2\n\
        animation0.pattern0,alternativestart,(1,2)\n\
        animation0.pattern1,move,-1,10,0,5\n\
        animation1.interval,bind\n\
        animation1.pattern0,insert,3\n\
        animation2.interval,never\n\
        animation2.pattern0,overlay,102,10,0,0\n\
        animation3.interval,bind\n\
        animation3.pattern0,overlay,103,0,0,0\n}\n";
    let (_, logs) = table_and_logs(text);
    assert!(warns(&logs).is_empty(), "{logs:#?}");
}

/// 表を作るたびに 1 度で、表を使って刻みを回しても増えない。
#[test]
fn ticks_add_no_warn() {
    let (table, logs) = table_and_logs(SIX_KINDS);
    assert_eq!(warns(&logs).len(), 6);
    let (shows, ticking) = capture_lines(LineFormat::LevelTargetFields, || {
        let mut rt = LoopRuntime::new(SerikoLoopConfig {
            shell_table: table,
            balloon_tables: BTreeMap::new(),
            rng: Box::new(|_| 0),
            pick_rng: crate::seeded_rng(0),
            wait_rng: crate::seeded_rng(0),
            text_routing: crate::TextRouting::default(),
            naming_defaults: Default::default(),
        });
        let mut states = ScopeStates::new(crate::DefaultBinds::uniform(BindSet::from_ids([1, 2])));
        let scope = areka_sakura::ActorKey::from("0");
        states.apply(&scope, SurfaceTarget::Show(10));
        rt.on_surface_changed(
            &scope,
            Slot::Shell,
            0,
            crate::stop_log::StopCause::SurfaceChanged,
            at_ms(0),
        );
        rt.refresh(&scope, Slot::Shell, at_ms(0), &mut states);
        (0..10_000)
            .step_by(100)
            .flat_map(|now| rt.on_tick(at_ms(now), &mut states))
            .filter(|c| matches!(c, DisplayCommand::Show { .. }))
            .count()
    });
    assert!(shows >= 1, "刻みの道を通って Show が出る");
    for kind in KINDS {
        assert_eq!(count(&ticking, kind), 0, "{kind}: {ticking:#?}");
    }
}
