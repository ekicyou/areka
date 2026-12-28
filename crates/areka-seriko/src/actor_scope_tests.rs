//! 名指しの既定の面: 面の指令をまだ受けていないスコープにだけ、シェルに在る最初の候補を出す。

use super::test_support::*;
use super::*;
use crate::TextRouting;
use crate::output::MockSurfaceOutput;
use areka_emo_compose::BindSet;
use areka_sakura::SURFACE_FOLLOWS_MARK;
use dola::time::testing::ms;

/// シェルに 0・10・214 が在り、スコープ 2 は descript に 99（シェルに無い）→ 214 と書かれ、
/// 書かれていないスコープは 10。
fn rig() -> ActorRig {
    ActorRig::with_config(SerikoLoopConfig {
        text_routing: TextRouting {
            surface_ids: [0, 10, 214].into(),
            ..TextRouting::default()
        },
        naming_defaults: NamingDefaults {
            written: [(ActorKey::from("2"), vec![99, 214])].into(),
            others: vec![10],
        },
        ..SerikoLoopConfig::disabled()
    })
}

fn named(scope: &str) -> TalkCue {
    carrier_cue(scope, SCOPE_TAG_CARRIER, &[])
}

fn shown(cmds: &[DisplayCommand]) -> Vec<(&str, u32)> {
    cmds.iter()
        .map(|c| match c {
            DisplayCommand::Show {
                scope, surface_id, ..
            } => (scope.as_str(), *surface_id),
            other => panic!("Show を期待: {other:?}"),
        })
        .collect()
}

#[test]
fn naming_an_undecided_scope_shows_the_first_candidate_in_the_shell() {
    let mut rig = rig();
    assert_eq!(shown(&rig.hear(named("2"))), [("2", 214)]);
    assert_eq!(shown(&rig.hear(named("3"))), [("3", 10)]);
}

#[test]
fn naming_again_after_the_default_shows_nothing() {
    let mut rig = rig();
    assert_eq!(shown(&rig.hear(named("3"))), [("3", 10)]);
    assert!(rig.hear(named("3")).is_empty());
}

#[test]
fn a_carrier_marked_surface_follows_shows_nothing() {
    let mut rig = rig();
    let cue = carrier_cue("3", SCOPE_TAG_CARRIER, &[SURFACE_FOLLOWS_MARK]);
    assert!(rig.hear(cue).is_empty());
    assert_eq!(shown(&rig.hear(emote_cue(ms(0), "3", "214"))), [("3", 214)]);
}

#[test]
fn a_hidden_scope_stays_hidden_when_named() {
    let mut rig = rig();
    rig.hear(emote_cue(ms(0), "3", "-1"));
    assert!(rig.hear(named("3")).is_empty());
}

#[test]
fn a_shown_scope_keeps_its_surface_when_named() {
    let mut rig = rig();
    rig.hear(emote_cue(ms(0), "3", "0"));
    assert!(rig.hear(named("3")).is_empty());
}

#[test]
fn no_candidate_in_the_shell_shows_nothing_and_warns() {
    let mut rig = ActorRig::with_config(SerikoLoopConfig {
        naming_defaults: NamingDefaults {
            written: BTreeMap::new(),
            others: vec![10],
        },
        ..SerikoLoopConfig::disabled()
    });
    let (logs, cmds) = capture_logs_flow(|| rig.hear(named("3")));
    assert!(cmds.is_empty());
    assert!(logs.contains("WARN"), "{logs}");
}

#[test]
fn without_naming_defaults_naming_shows_nothing() {
    let mut rig = ActorRig::with_config(SerikoLoopConfig::disabled());
    assert!(rig.hear(named("3")).is_empty());
}

/// シェルの差し替えの後の名指しは、文字の層が箱の表を受ける前でも、新しいシェルの候補と面で選ぶ。
#[test]
fn naming_after_a_shell_replace_uses_the_candidates_and_surfaces_of_the_new_shell() {
    use dola::cue::CueSink;
    use dola::time::testing::at_ms;
    let routing = |ids: &[u32]| TextRouting {
        surface_ids: ids.iter().copied().collect(),
        ..TextRouting::default()
    };
    let naming = |id| NamingDefaults {
        written: [(ActorKey::from("2"), vec![id])].into(),
        others: vec![10],
    };
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig {
            text_routing: routing(&[10, 70]),
            naming_defaults: naming(70),
            ..SerikoLoopConfig::disabled()
        },
        out,
    );
    CueSink::emit(&mut sink, named("2"));
    for (epoch, id, ids) in [(1, 80, &[80, 10][..]), (2, 10, &[10]), (3, 70, &[10])] {
        assert!(sink.send_replace(
            SerikoReplace::Shell {
                epoch,
                at: at_ms(0),
                resolver: SurfaceResolver::new(BTreeMap::new()),
                static_binds: crate::DefaultBinds::uniform(BindSet::default()),
                bind_resolver: BindResolver::empty(),
                shell_table: crate::table::AnimationTable::empty(),
                fallback: crate::ShellSurfaceFallback::default(),
                text_routing: routing(ids),
                naming_defaults: naming(id),
                keep: BTreeSet::new(),
            },
            no_facts()
        ));
        CueSink::emit(&mut sink, named("2"));
    }
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");
    let recorded = records.lock().unwrap().clone();
    let shows: Vec<_> = (recorded.into_iter())
        .filter(|c| matches!(c, DisplayCommand::Show { .. }))
        .collect();
    assert_eq!(shown(&shows), [("2", 70), ("2", 80), ("2", 10)]);
}

fn balloon_cue(scope: &str, key: &str) -> TalkCue {
    cue(
        ms(0),
        scope,
        CueCommand::BalloonSurface { key: key.into() },
        ms(0),
    )
}

fn carries_balloon_frame(cmds: &[DisplayCommand], sid: u32) -> bool {
    cmds.iter().any(|c| {
        matches!(c, DisplayCommand::ShowBalloon { .. })
            && crate::looper::tests::pattern_of(c)
                .get(0)
                .is_some_and(|frame| frame.surface_id == sid)
    })
}

#[test]
fn an_added_scope_runs_its_balloon_animation() {
    use areka_parsers::shell::Interval;
    use dola::time::testing::at_ms;
    let mut rig = ActorRig::with_config(SerikoLoopConfig {
        rng: crate::looper::tests::always_fire(),
        ..SerikoLoopConfig::disabled()
    });
    let table =
        crate::looper::tests::table_single(5, 0, Interval::Random { k: 4 }, &[(6, 0), (7, 150)]);
    assert!(
        rig.send(SerikoMsg::ScopeAdded {
            actor: ActorKey::from("2"),
            balloon_table: Box::new(table),
        })
        .is_empty()
    );
    rig.hear(balloon_cue("2", "5"));
    rig.tick(at_ms(0));
    let fired = rig.tick(at_ms(1000));
    assert!(carries_balloon_frame(&fired, 6), "{fired:?}");
}

#[test]
fn send_scope_added_reaches_the_actor() {
    use areka_parsers::shell::Interval;
    use dola::cue::CueSink;
    use dola::time::testing::at_ms;
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig {
            rng: crate::looper::tests::always_fire(),
            ..SerikoLoopConfig::disabled()
        },
        out,
    );
    let table =
        crate::looper::tests::table_single(5, 0, Interval::Random { k: 4 }, &[(6, 0), (7, 150)]);
    assert!(sink.send_scope_added(ActorKey::from("2"), table));
    CueSink::emit(&mut sink, balloon_cue("2", "5"));
    sink.send_tick(at_ms(0));
    sink.send_tick(at_ms(1000));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");
    let recorded = records.lock().unwrap().clone();
    assert!(carries_balloon_frame(&recorded, 6), "{recorded:?}");
}

/// 残さないスコープは差し替えで面もバルーンの面も忘れ、次の `\s`・`\b` が同じ番号でも面を出す。
#[test]
fn a_scope_not_kept_by_a_replace_shows_its_surface_again() {
    use dola::cue::CueSink;
    use dola::time::testing::at_ms;
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        out,
    );
    let replace = |epoch| SerikoReplace::Shell {
        epoch,
        at: at_ms(0),
        resolver: SurfaceResolver::new(BTreeMap::new()),
        static_binds: crate::DefaultBinds::uniform(BindSet::default()),
        bind_resolver: BindResolver::empty(),
        shell_table: crate::table::AnimationTable::empty(),
        fallback: crate::ShellSurfaceFallback::default(),
        text_routing: TextRouting::default(),
        naming_defaults: NamingDefaults::default(),
        keep: [ActorKey::from("0")].into(),
    };
    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "10"));
    CueSink::emit(&mut sink, emote_cue(ms(0), "2", "10"));
    CueSink::emit(&mut sink, balloon_cue("2", "5"));
    assert!(sink.send_replace(replace(1), no_facts()));
    CueSink::emit(&mut sink, emote_cue(ms(0), "2", "10"));
    CueSink::emit(&mut sink, balloon_cue("2", "5"));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().unwrap().clone();
    let at = recorded
        .iter()
        .position(|c| matches!(c, DisplayCommand::Rebased { .. }))
        .expect("Rebased が出る");
    let DisplayCommand::Rebased { shows, .. } = &recorded[at] else {
        unreachable!()
    };
    assert!(
        shows.iter().all(|s| s.scope == ActorKey::from("0")),
        "{shows:?}"
    );
    let after = &recorded[at + 1..];
    assert!(
        after.iter().any(|c| matches!(c,
            DisplayCommand::Show { scope, surface_id: 10, .. } if scope.as_str() == "2")),
        "{after:?}"
    );
    assert!(
        after.iter().any(|c| matches!(c,
            DisplayCommand::ShowBalloon { scope, surface_id: 5, .. } if scope.as_str() == "2")),
        "{after:?}"
    );
}

/// 面 10 の一番上: animation0 は抽選（5000 ms 続く）、animation1 は `always`。
const TOP: &str = "surface10
{
animation0.interval,random,1
    animation0.pattern0,overlay,201,0,0,0
    animation0.pattern1,overlay,202,5000,0,0
animation1.interval,always
    animation1.pattern0,overlay,203,0,0,0
    animation1.pattern1,overlay,204,100,0,0
}
surface201
{
}
surface202
{
}
surface203
{
}
surface204
{
}
";

/// 残さないスコープの再生は、忘れる前の面の表で animation ごとに「表の差し替えで捨てた」と記録する。
#[test]
fn forgetting_a_scope_logs_each_playing_top_animation() {
    use crate::looper::tests::{cfg, counting_rng, shown_shell_with_binds};
    use crate::test_support::{capture_logs, table_of};
    use dola::time::testing::at_ms;
    let (rng, _) = counting_rng(&[0; 8]);
    let mut rt = LoopRuntime::new(cfg(table_of(TOP), rng));
    let (mut states, _scope) = shown_shell_with_binds(10, BindSet::default());
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);

    let lines: Vec<String> = capture_logs(|| {
        scope_arm::forget_unkept(&BTreeSet::new(), &mut states, &mut rt);
    })
    .into_iter()
    .filter(|l| l.contains("loop 停止"))
    .collect();

    assert_eq!(lines.len(), 2, "{lines:#?}");
    for (line, level, id) in [
        (&lines[0], "level=INFO ", "animation_id=0"),
        (&lines[1], "level=DEBUG ", "animation_id=1"),
    ] {
        assert!(line.starts_with(level), "{line}");
        assert!(
            line.contains("message=seriko: loop 停止（表の差し替えで捨てた） "),
            "{line}"
        );
        for field in ["scope=\"0\"", "slot=Shell", id] {
            assert!(line.contains(field), "{field} in {line}");
        }
    }
}

/// 面 10 が子 100 を置き、100 の抽選（animation 0）が再生を続ける。
const PART: &str = "surface10
{
element0,overlay,100,0,0
}
surface100
{
animation0.interval,random,1
    animation0.pattern0,overlay,101,0,0,0
    animation0.pattern1,overlay,102,5000,0,0
}
";

#[test]
fn forgetting_a_scope_logs_each_playing_part_clock() {
    use crate::looper::tests::{cfg, counting_rng, shown_shell_with_binds};
    use crate::test_support::{capture_logs, table_of};
    use dola::time::testing::at_ms;
    let (rng, _) = counting_rng(&[0; 8]);
    let mut rt = LoopRuntime::new(cfg(table_of(PART), rng));
    let (mut states, _scope) = shown_shell_with_binds(10, BindSet::default());
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);

    let lines: Vec<String> = capture_logs(|| {
        scope_arm::forget_unkept(&BTreeSet::new(), &mut states, &mut rt);
    })
    .into_iter()
    .filter(|l| l.contains("part 停止"))
    .collect();

    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert!(
        lines[0].contains("message=seriko: part 停止（表の差し替えで捨てた） "),
        "{}",
        lines[0]
    );
    for field in ["scope=\"0\"", "slot=Shell", "part=100", "animation_id=0"] {
        assert!(lines[0].contains(field), "{field} in {}", lines[0]);
    }
}

#[test]
fn reshow_shows_the_current_surface_again_and_nothing_for_an_undecided_or_hidden_scope() {
    let mut rig = rig();
    rig.hear(emote_cue(ms(0), "2", "214"));
    rig.hear(emote_cue(ms(0), "3", "-1"));
    let reshow = |scope: &str| SerikoMsg::Reshow {
        actor: ActorKey::from(scope),
    };
    assert_eq!(shown(&rig.send(reshow("2"))), [("2", 214)]);
    assert!(rig.send(reshow("3")).is_empty(), "隠したスコープ");
    assert!(
        rig.send(reshow("4")).is_empty(),
        "面の決まっていないスコープ"
    );
}

#[test]
fn send_reshow_reaches_the_actor() {
    use dola::cue::CueSink;
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        out,
    );
    CueSink::emit(&mut sink, emote_cue(ms(0), "2", "10"));
    assert!(sink.send_reshow(ActorKey::from("2")));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");
    let recorded = records.lock().unwrap().clone();
    assert_eq!(shown(&recorded), [("2", 10), ("2", 10)]);
}
