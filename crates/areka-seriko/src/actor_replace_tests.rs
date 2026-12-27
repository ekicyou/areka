//! 定義の差し替えの依頼（[`SerikoMsg::Replace`]）の決定論テスト。
//!
//! 依頼はアクターの受信の閉包が捌くので、`spawn_seriko` の実のアクターへ cue・tick・依頼を
//! 同じ inbox で送り、出力先の記録の並びで確かめる（tick は注入の絶対時刻・乱数は常に発火）。

use super::shell_arm::log_shell_fallback;
use super::test_support::*;
use super::*;
use crate::looper::tests::{always_fire, cfg, pattern_of, table_single};
use crate::output::{DisplayCommand, MockSurfaceOutput, RebaseKind, RebasedShow};
use crate::table::AnimationTable;
use areka_emo_compose::BindSet;
use areka_parsers::shell::Interval;
use dola::cue::{ActorKey, CueSink};
use dola::time::testing::{at_ms, ms};
use std::collections::BTreeMap;

/// 別名 1 件（`key` → `id`）の解決層。
fn resolver_of(key: &str, id: u32) -> SurfaceResolver {
    SurfaceResolver::new(BTreeMap::from([(key.to_string(), vec![id])]))
}

/// `\![bind,腕,伸び,1]` の cue。
fn arm_on_cue(scope: &str) -> TalkCue {
    carrier_cue(scope, "bind", &["腕", "伸び", "1"])
}

/// 記録の中の `Rebased` の位置をすべて返す。
fn rebased_positions(records: &[DisplayCommand]) -> Vec<usize> {
    records
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, DisplayCommand::Rebased { .. }))
        .map(|(i, _)| i)
        .collect()
}

/// 指令の pattern に面 `sid` のコマが載っているか（pattern を持たない指令は偽）。
fn carries_frame(cmd: &DisplayCommand, sid: u32) -> bool {
    match cmd {
        DisplayCommand::Show { .. } | DisplayCommand::ShowBalloon { .. } => pattern_of(cmd)
            .get(0)
            .is_some_and(|frame| frame.surface_id == sid),
        _ => false,
    }
}

/// シェルの差し替え: 同じ面・新しい既定の着せ替えの `Rebased` が 1 件。前に処理した指令は前に、
/// 古い表のループの指令は後に 0 件。新しい表・新しい別名表で続く。
#[test]
fn shell_replace_emits_one_rebased_with_same_surface_and_new_default_binds() {
    // 古い表: 面 2100 で 2106 → 150ms 後に 2110。
    let old = table_single(
        2100,
        0,
        Interval::Random { k: 4 },
        &[(2106, 0), (2110, 150)],
    );
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        resolver_of("通常", 2100),
        crate::DefaultBinds::uniform(BindSet::from_ids([1100, 1207])),
        arm_bind_resolver(),
        cfg(old, always_fire()),
        out,
    );

    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "通常")); // Show 2100
    sink.send_tick(at_ms(0));
    sink.send_tick(at_ms(1000)); // 古い表で発火（2106）
    CueSink::emit(&mut sink, arm_on_cue("0")); // 動的な着せ替え {1100,1207,1302}

    let new = table_single(2100, 0, Interval::Random { k: 4 }, &[(3000, 0)]);
    assert!(sink.send_replace(
        SerikoReplace::Shell {
            epoch: 7,
            at: at_ms(1000),
            resolver: resolver_of("笑顔", 2200),
            static_binds: crate::DefaultBinds::uniform(BindSet::from_ids([1500])),
            bind_resolver: BindResolver::empty(),
            shell_table: new,
            fallback: crate::ShellSurfaceFallback::default(),
            text_routing: crate::TextRouting::default(),
            naming_defaults: NamingDefaults::default(),
            keep: super::test_support::keep_both(),
        },
        no_facts()
    ));
    sink.send_tick(at_ms(1150)); // 古い表なら 2110 が出る時刻
    sink.send_tick(at_ms(2000)); // 新しい表で発火（3000）
    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "笑顔")); // 新しい別名表で引ける
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().expect("records mutex poisoned").clone();
    let at = rebased_positions(&recorded);
    assert_eq!(at.len(), 1, "Rebased はちょうど 1 件: {recorded:?}");
    assert_eq!(
        recorded[at[0]],
        DisplayCommand::Rebased {
            epoch: 7,
            kind: RebaseKind::Shell,
            shows: vec![RebasedShow {
                scope: ActorKey::from("0"),
                surface_id: Some(2100),
                binds: BindSet::from_ids([1500]),
            }],
        },
        "同じ面・新しい既定の着せ替え（動的な着せ替えは持ち越さない）"
    );

    let (before, after) = recorded.split_at(at[0]);
    // 前に処理した指令（cue の Show・古い表のコマ・着せ替えの Show）はすべて前に出る。
    assert_eq!(before.len(), 3, "前の指令は 3 件: {before:?}");
    assert!(before.iter().any(|c| carries_frame(c, 2106)));
    // 古い表のループの指令は後に 0 件。
    assert!(
        !after
            .iter()
            .any(|c| carries_frame(c, 2106) || carries_frame(c, 2110)),
        "古い表のコマは Rebased の後に 0 件: {after:?}"
    );
    // 新しい表で始め直し、新しい既定の着せ替えで出る。
    assert!(
        after.iter().any(|c| carries_frame(c, 3000)
            && matches!(c, DisplayCommand::Show { binds, .. } if *binds == BindSet::from_ids([1500]))),
        "新しい表のコマが新しい既定の着せ替えで出る: {after:?}"
    );
    // 新しい別名表で引けた面が出る。
    assert!(
        after.iter().any(|c| matches!(
            c,
            DisplayCommand::Show {
                surface_id: 2200,
                ..
            }
        )),
        "新しい別名表が効く: {after:?}"
    );
}

/// バルーンの差し替え: シェル側（面・着せ替え・ループの進行）は変えず、各スコープのバルーンの
/// 選んだ面（`\b` が無ければ 0）を `Rebased` で 1 件出す。
#[test]
fn balloon_replace_keeps_shell_side_and_reports_balloon_surfaces() {
    let shell = table_single(
        2100,
        0,
        Interval::Random { k: 4 },
        &[(2106, 0), (2110, 150)],
    );
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        resolver_of("通常", 2100),
        crate::DefaultBinds::uniform(BindSet::from_ids([1100, 1207])),
        arm_bind_resolver(),
        cfg(shell, always_fire()),
        out,
    );

    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "通常"));
    CueSink::emit(
        &mut sink,
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "5".into() },
            ms(0),
        ),
    );
    CueSink::emit(&mut sink, emote_cue(ms(0), "1", "-1")); // scope 1 はシェルだけ（非表示）
    sink.send_tick(at_ms(0));
    sink.send_tick(at_ms(1000)); // シェルのループが発火（2106）
    CueSink::emit(&mut sink, arm_on_cue("0"));

    assert!(sink.send_replace(
        SerikoReplace::Balloon {
            epoch: 9,
            at: at_ms(1000),
            balloon_tables: BTreeMap::from([(ActorKey::from("0"), AnimationTable::empty())]),
            keep: super::test_support::keep_both(),
        },
        no_facts()
    ));
    sink.send_tick(at_ms(1150)); // シェルのループは続く（2110）
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().expect("records mutex poisoned").clone();
    let at = rebased_positions(&recorded);
    assert_eq!(at.len(), 1, "Rebased はちょうど 1 件: {recorded:?}");
    assert_eq!(
        recorded[at[0]],
        DisplayCommand::Rebased {
            epoch: 9,
            kind: RebaseKind::Balloon,
            shows: vec![
                RebasedShow {
                    scope: ActorKey::from("0"),
                    surface_id: Some(5),
                    binds: BindSet::default(),
                },
                RebasedShow {
                    scope: ActorKey::from("1"),
                    surface_id: Some(0),
                    binds: BindSet::default(),
                },
            ],
        },
        "バルーンの選んだ面（`\\b` が無ければ 0）"
    );
    // シェル側は不変: 古い表のループが続き、動的な着せ替えも保たれる。
    let after = &recorded[at[0] + 1..];
    assert_eq!(after.len(), 1, "後の指令はシェルのループの 1 件: {after:?}");
    assert!(carries_frame(&after[0], 2110), "シェルのループは続く");
    assert!(
        matches!(&after[0], DisplayCommand::Show { surface_id: 2100, binds, .. }
            if *binds == BindSet::from_ids([1100, 1207, 1302])),
        "シェルの面と着せ替えは不変: {:?}",
        after[0]
    );
}

/// バルーンの差し替え: seriko が `\s`・`\b` を見ていないスコープも、新しい表の鍵（装着の全スコープ）
/// から面 0 で載る（起動時の装着は全スコープのバルーンを面 0 で確立している）。
#[test]
fn balloon_replace_reports_unseen_scopes_from_new_tables_with_surface_zero() {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        resolver_of("通常", 2100),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        out,
    );

    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "通常")); // seriko が見たのは scope 0 だけ
    assert!(sink.send_replace(
        SerikoReplace::Balloon {
            epoch: 3,
            at: at_ms(0),
            balloon_tables: BTreeMap::from([
                (ActorKey::from("0"), AnimationTable::empty()),
                (ActorKey::from("1"), AnimationTable::empty()),
            ]),
            keep: super::test_support::keep_both(),
        },
        no_facts()
    ));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().expect("records mutex poisoned").clone();
    let at = rebased_positions(&recorded);
    assert_eq!(at.len(), 1, "Rebased はちょうど 1 件: {recorded:?}");
    let DisplayCommand::Rebased { shows, .. } = &recorded[at[0]] else {
        unreachable!("rebased_positions は Rebased だけを返す");
    };
    assert!(
        shows.contains(&RebasedShow {
            scope: ActorKey::from("1"),
            surface_id: Some(0),
            binds: BindSet::default(),
        }),
        "見ていない scope 1 も面 0 で載る: {shows:?}"
    );
}

/// 殻を経ずに `handle_message` へじかに届いた依頼は `error!` を 1 件残して捨てる（状態・発行は不変）。
#[test]
fn replace_reaching_handle_message_directly_logs_error_and_is_dropped() {
    let resolver = tiny_resolver();
    let mut states = fresh_states();
    let mut loop_runtime = inert_runtime();
    let mut out = MockSurfaceOutput::new();
    let records = out.records();

    let (logs, flow) = capture_logs_flow(|| {
        handle_message(
            &resolver,
            &BindResolver::empty(),
            &mut states,
            &mut loop_runtime,
            &mut out,
            SerikoMsg::Replace {
                replace: Box::new(SerikoReplace::Balloon {
                    epoch: 1,
                    at: at_ms(0),
                    balloon_tables: BTreeMap::new(),
                    keep: super::test_support::keep_both(),
                }),
                balloon_faces: BTreeMap::new(),
            },
        )
    });

    assert_eq!(flow, ControlFlow::Continue(()), "ループは続く");
    assert_eq!(
        logs.matches("level=ERROR").count(),
        1,
        "error! は 1 件: {logs}"
    );
    assert!(records.lock().unwrap().is_empty(), "発行は 0 件");
}

/// シェルの差し替え: 新しいシェルに無い面を出していたスコープは、`Rebased` が最初から戻り先の面を
/// 載せ、seriko の今の面も同じになる。非表示のスコープは替えない。
#[test]
fn shell_replace_rebased_carries_fallback_surface_for_missing_current_surface() {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        resolver_of("通常", 2100),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        out,
    );

    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "通常")); // scope 0 は面 2100
    CueSink::emit(&mut sink, emote_cue(ms(0), "1", "-1")); // scope 1 は非表示
    assert!(sink.send_replace(
        SerikoReplace::Shell {
            epoch: 4,
            at: at_ms(0),
            resolver: resolver_of("通常", 5),
            static_binds: crate::DefaultBinds::uniform(BindSet::default()),
            bind_resolver: BindResolver::empty(),
            shell_table: AnimationTable::empty(),
            fallback: crate::ShellSurfaceFallback {
                renumber: Default::default(),
                surface_ids: [0, 5, 10].into_iter().collect(),
                candidates: BTreeMap::from([
                    (ActorKey::from("0"), vec![5, 0]),
                    (ActorKey::from("1"), vec![10]),
                ]),
            },
            text_routing: crate::TextRouting::default(),
            naming_defaults: NamingDefaults::default(),
            keep: super::test_support::keep_both(),
        },
        no_facts()
    ));
    // 今の面が 5 になっていれば、同じ面の再指定は冪等で出ない。
    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "通常"));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().expect("records mutex poisoned").clone();
    let at = rebased_positions(&recorded);
    assert_eq!(at.len(), 1, "Rebased はちょうど 1 件: {recorded:?}");
    assert_eq!(
        recorded[at[0]],
        DisplayCommand::Rebased {
            epoch: 4,
            kind: RebaseKind::Shell,
            shows: vec![
                RebasedShow {
                    scope: ActorKey::from("0"),
                    surface_id: Some(5),
                    binds: BindSet::default(),
                },
                RebasedShow {
                    scope: ActorKey::from("1"),
                    surface_id: None,
                    binds: BindSet::default(),
                },
            ],
        },
        "無い面 2100 は戻り先の 5 で最初から載る・非表示は替えない"
    );
    assert_eq!(
        recorded.len(),
        at[0] + 1,
        "seriko の今の面も 5（再指定は出ない）: {recorded:?}"
    );
}

/// 書き換えの記録はスコープごとに 1 件・事象名で見分けられる。
#[test]
fn shell_fallback_outcomes_log_one_warn_each() {
    let (logs, ()) = capture_logs_flow(|| {
        log_shell_fallback(&crate::ShellFallbackOutcome::FellBack {
            scope: ActorKey::from("0"),
            missing: 2100,
            to: 5,
        });
        log_shell_fallback(&crate::ShellFallbackOutcome::Hidden {
            scope: ActorKey::from("1"),
            missing: 11,
            tried: vec![10],
        });
    });
    assert_eq!(logs.matches("level=WARN").count(), 2, "{logs}");
    assert_eq!(
        logs.matches("shell_switch_surface_fell_back").count(),
        1,
        "{logs}"
    );
    assert_eq!(
        logs.matches("shell_switch_surface_hidden").count(),
        1,
        "{logs}"
    );
}

/// 役者を止めた後の差し替えの依頼は受け手が無いので偽を返す（呼び手が `error!` を残す）。
#[test]
fn replace_after_actor_stopped_returns_false() {
    let (sink, handle) = spawn_seriko(
        resolver_of("通常", 2100),
        crate::DefaultBinds::uniform(BindSet::from_ids([1100])),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    );
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    assert!(!sink.send_replace(
        SerikoReplace::Shell {
            epoch: 1,
            at: at_ms(0),
            resolver: resolver_of("通常", 2100),
            static_binds: crate::DefaultBinds::uniform(BindSet::from_ids([1100])),
            bind_resolver: BindResolver::empty(),
            shell_table: AnimationTable::empty(),
            fallback: crate::ShellSurfaceFallback::default(),
            text_routing: crate::TextRouting::default(),
            naming_defaults: NamingDefaults::default(),
            keep: super::test_support::keep_both(),
        },
        no_facts()
    ));
}

/// 箱の表が効いた知らせは、最後のシェルの差し替えの材料を当てる（知らせの届かなかった前の差し替えの
/// 材料ではない）。前の差し替え（と起動の構成）は面 10 に箱 `fuda` を持ち、最後の差し替えは箱を持たない。
/// 面 0 の「あい」（1000・1050）の後に面 10 へ替えて（1000 までの 1 字の次から数える）「うえお」を出すと、
/// 箱が無ければ同じ普通のバルーンに 1100・1150・1200 と続き、3 字目の 1150 で口が鳴る（箱が在れば
/// `fuda` の頭から 1000・1050・1100 で 1050 に鳴り、1160 には終わっている）。
#[test]
fn box_table_notice_applies_the_material_of_the_last_shell_replace() {
    use crate::looper::talk_route_tests::{SURFACES, routing, shell_text};
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let mut config = cfg(
        crate::test_support::table_of(&shell_text(SURFACES)),
        always_fire(),
    );
    config.text_routing = routing();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        crate::DefaultBinds::uniform(BindSet::from_ids([])),
        BindResolver::empty(),
        config,
        out,
    );
    for (epoch, text_routing) in [(1, routing()), (2, crate::TextRouting::default())] {
        assert!(sink.send_replace(
            SerikoReplace::Shell {
                epoch,
                at: at_ms(0),
                resolver: SurfaceResolver::new(BTreeMap::new()),
                static_binds: crate::DefaultBinds::uniform(BindSet::from_ids([])),
                bind_resolver: BindResolver::empty(),
                shell_table: crate::test_support::table_of(&shell_text(SURFACES)),
                fallback: crate::ShellSurfaceFallback::default(),
                text_routing,
                naming_defaults: NamingDefaults::default(),
                keep: super::test_support::keep_both(),
            },
            no_facts()
        ));
    }
    sink.send_text_routing_applied(at_ms(0));

    sink.send_tick(at_ms(1000));
    for cue in [
        emote_cue(ms(0), "0", "0"),
        clear_all(),
        text(ms(0), "0", "あい"),
        emote_cue(ms(0), "0", "10"),
        text(ms(0), "0", "うえお"),
    ] {
        CueSink::emit(&mut sink, fired(at_ms(1000), cue));
    }
    sink.send_tick(at_ms(1060));
    sink.send_tick(at_ms(1160));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().expect("records mutex poisoned").clone();
    let last = recorded.last().expect("指令が在る");
    assert!(
        matches!(last, DisplayCommand::Show { surface_id: 10, .. }) && carries_frame(last, 601),
        "1160 の刻みで口が鳴り始める: {recorded:?}"
    );
}

/// 面 0 の `runonce`: すぐ 201 → 400 ms で 202 → 400 ms で消える。
const RUNONCE: &str = "surface0
{
animation0.interval,runonce
    animation0.pattern0,overlay,201,0,0,0
    animation0.pattern1,overlay,202,400,0,0
    animation0.pattern2,overlay,-1,400,0,0
}
surface201
{
}
surface202
{
}
";

/// シェルの差し替えの後の `runonce` は依頼の時刻 1000 で鳴る: 頭のコマは `Rebased` の直後に出て、
/// 500 ms 空けた最初の刻み 1500 には 2 コマ目 202 が出ている。
#[test]
fn shell_replace_rings_runonce_at_the_request_time_however_late_the_first_tick_is() {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        resolver_of("通常", 0),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        cfg(AnimationTable::empty(), always_fire()),
        out,
    );

    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "通常"));
    sink.send_tick(at_ms(0));
    assert!(sink.send_replace(
        SerikoReplace::Shell {
            epoch: 5,
            at: at_ms(1000),
            resolver: resolver_of("通常", 0),
            static_binds: crate::DefaultBinds::uniform(BindSet::default()),
            bind_resolver: BindResolver::empty(),
            shell_table: crate::test_support::table_of(RUNONCE),
            fallback: crate::ShellSurfaceFallback::default(),
            text_routing: crate::TextRouting::default(),
            naming_defaults: NamingDefaults::default(),
            keep: super::test_support::keep_both(),
        },
        no_facts()
    ));
    sink.send_tick(at_ms(1500));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().expect("records mutex poisoned").clone();
    let at = rebased_positions(&recorded);
    assert_eq!(at.len(), 1, "Rebased はちょうど 1 件: {recorded:?}");
    let after = &recorded[at[0] + 1..];
    assert!(
        after.first().is_some_and(|c| carries_frame(c, 201)),
        "頭のコマは Rebased の直後: {recorded:?}"
    );
    assert!(
        after.last().is_some_and(|c| carries_frame(c, 202)),
        "1500 の刻みは依頼の時刻から 500 ms: {recorded:?}"
    );
}

/// バルーンの差し替えの後の `runonce` も依頼の時刻 1000 で鳴る: 頭のコマは `Rebased` の直後に出て、
/// 500 ms 空けた最初の刻み 1500 には 2 コマ目 202 が出ている。
#[test]
fn balloon_replace_rings_runonce_at_the_request_time_however_late_the_first_tick_is() {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        resolver_of("通常", 0),
        crate::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        cfg(AnimationTable::empty(), always_fire()),
        out,
    );

    CueSink::emit(
        &mut sink,
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "5".into() },
            ms(0),
        ),
    );
    sink.send_tick(at_ms(0));
    assert!(sink.send_replace(
        SerikoReplace::Balloon {
            epoch: 5,
            at: at_ms(1000),
            balloon_tables: BTreeMap::from([(
                ActorKey::from("0"),
                crate::test_support::table_of(&RUNONCE.replace("surface0", "surface5")),
            )]),
            keep: super::test_support::keep_both(),
        },
        no_facts()
    ));
    sink.send_tick(at_ms(1500));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let recorded = records.lock().expect("records mutex poisoned").clone();
    let at = rebased_positions(&recorded);
    assert_eq!(at.len(), 1, "Rebased はちょうど 1 件: {recorded:?}");
    let after = &recorded[at[0] + 1..];
    assert!(
        after.first().is_some_and(|c| carries_frame(c, 201)),
        "頭のコマは Rebased の直後: {recorded:?}"
    );
    assert!(
        after.last().is_some_and(|c| carries_frame(c, 202)),
        "1500 の刻みは依頼の時刻から 500 ms: {recorded:?}"
    );
}
