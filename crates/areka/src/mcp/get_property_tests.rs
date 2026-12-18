//! `get_property` の決定論テスト（11 本）。
//!
//! - 実行系が無い（空の World）: `NG:Property system is not available`（isError: true）で答え、
//!   `event = "mcp_get_property_unavailable"` の `warn!` をちょうど 1 件残す。
//! - 本物の実行系を 1 回だけ起こし、ゴースト自身の問い手・全体・別の問い手・空の値を載せてから
//!   8 つの名前を聞く（値・空の値・無い名前・問い手の選び方・名前を手直ししない）。
//! - `mod scope_rect` の 2 本: 窓の矩形を MCP とゴーストの道が同じに答えること・`reload` の後も
//!   新しい読み口で答えること。
//! - `mod scope_monitor` の 2 本: 窓が居るモニターの値を MCP とゴーストの道が同じに答えること・
//!   `reload` の後も新しい読み口で答えること。
//! - `mod balloon_boot`: 起動の最初の台本の合図が受け口へ流れる時点に、装着の前でも起動のスコープの
//!   バルーンの値を台本の読みが返すこと。
//! - `mod balloon_props` の 3 本: バルーンの値を MCP と台本の道が同じに答えること・同じ台本の中で
//!   `\b[2]` の直後の読みが面 2 の値になること・`reload` の後も新しい読み口で答えること。
//!
//! どれも `handle` を直に呼び、答えは返った直後に `try_answer` で取り出す（その場で答える）。
//! `ghost_name` はすべて省略。英字の大小違いの名前は `BASEWARE.NAME` の 1 つだけ（大小を畳んで `areka`）。前に空白のある ` baseware.name` は空白を削らず「無い名前」のまま。

use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_mcp::ToolOutcome;
use areka_mcp::tools::{ToolCall, ToolRequest};
use areka_placement::seat::GhostSeatId;
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_seats_test_support::session_for_test;
use areka_sylphya::AskerId;
use log_capture_kit::capture;

use super::*;
use crate::mcp::kanade_fake_test_support::{ghost, try_outcome};
use crate::session_tests::events_named;

fn runtime_of(world: &World) -> &areka_ghost::GhostRuntime {
    session_for_test(&world)
        .and_then(|session| session.runtime())
        .expect("置き場に実行系がある")
}

/// `handle` を 1 回呼び、返った直後の答えを取り出す（まだ答えていなければ None）。
fn ask(world: &mut World, ghost: &ActiveGhost, property_name: &str) -> Option<ToolOutcome> {
    let args = Args {
        property_name: property_name.to_string(),
        ghost_name: None,
    };
    let (req, pending) = ToolRequest::new(ToolCall::GetProperty(args.clone()));
    handle(world, ghost, args, req.reply);
    try_outcome(&pending)
}

#[test]
fn answers_unavailable_and_warns_once_without_a_runtime() {
    let mut world = World::new();

    let (answer, events) = capture(|| ask(&mut world, &ghost(), "baseware.name"));

    let warned: Vec<_> = events_named(&events, "mcp_get_property_unavailable")
        .into_iter()
        .map(|e| {
            (
                e.level,
                e.field_str("ghost").map(str::to_owned),
                e.field_str("property_name").map(str::to_owned),
            )
        })
        .collect();
    assert_eq!(
        (answer, warned),
        (
            Some(outcome::ng("Property system is not available")),
            vec![(
                tracing::Level::WARN,
                Some("Emily/Phase4.5".to_owned()),
                Some("baseware.name".to_owned())
            )]
        ),
        "（その場の答え・記録の段と欄 ghost・property_name）"
    );
}

#[test]
fn reads_values_through_the_ghost_own_asker_on_a_real_runtime() {
    use crate::sample_test_support::switch_rig;
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.boot("A");
    let (publisher, own) = {
        let runtime = runtime_of(&rig.world);
        (
            runtime.sylphya_publisher().clone(),
            ghost_asker_id(&runtime.mount().shiori.dir),
        )
    };
    let someone_else = AskerId::new("someone-else");
    publisher.set(own.clone(), "test.key".into(), "ghost".into());
    publisher.publish_static(
        own.clone(),
        vec![],
        vec![("test.key".into(), "global".into())],
    );
    publisher.set(someone_else.clone(), "test.key".into(), "other".into());
    publisher.set(someone_else, "test.other_only".into(), "other".into());
    publisher.set(own, "test.empty".into(), String::new());
    publisher
        .barrier_within(SPIN_WAIT)
        .expect("載せた値が反映される");

    let ghost = crate::mcp::resolve::active(&rig.world)
        .into_iter()
        .next()
        .expect("起動中のゴーストがある");
    let names = [
        "baseware.name",
        "test.key",
        "test.other_only",
        "test.empty",
        "currentghost.name",
        "",
        " baseware.name",
        "BASEWARE.NAME",
    ];
    let answers: Vec<_> = names
        .iter()
        .map(|name| ask(&mut rig.world, &ghost, name))
        .collect();
    let down = rig.shutdown();

    let not_found = || Some(outcome::ng("Cannot find such property name."));
    assert_eq!(
        (answers, down),
        (
            vec![
                Some(outcome::value("areka")),
                Some(outcome::value("ghost")),
                not_found(),
                Some(outcome::value("")),
                not_found(),
                not_found(),
                not_found(),
                Some(outcome::value("areka")),
            ],
            true
        ),
        "（{names:?} への答え・降ろせた）"
    );
}

/// 台本の再生中でも `currentghost.status` は無い名前のまま（`scriptbusy` を答える口ではない）。
#[test]
fn currentghost_status_stays_unknown_during_script_playback() {
    use crate::sample_test_support::switch_rig;
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    let kanade = session_for_test(&rig.world)
        .and_then(|session| session.kanade())
        .expect("kanade の送り口がある")
        .clone();
    let (reply, rx) = areka_actor::reply_channel();
    kanade
        .send(areka_kanade::KanadeMsg::StatusQuery { reply })
        .expect("kanade に届く");
    let status = rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("状態の返事が届く");
    assert!(status.script_busy, "起動の台詞の再生中: {status:?}");

    let ghost = crate::mcp::resolve::active(&rig.world)
        .into_iter()
        .next()
        .expect("起動中のゴーストがある");
    let answer = ask(&mut rig.world, &ghost, "currentghost.status");
    let down = rig.shutdown();
    assert_eq!(
        (answer, down),
        (Some(outcome::ng("Cannot find such property name.")), true)
    );
}

// ---- 窓の矩形 ----

mod scope_rect {
    use std::sync::Arc;
    use std::sync::mpsc;

    use areka_ghost::prop_get_sink::PropGetCueSink;
    use areka_ghost::sylphya_wiring::ghost_asker_id;
    use areka_kanade::KanadeMsg;
    use areka_runtime::consumer_ledger::test_support::carrier_cue;
    use areka_sakura::contract::CueSink;
    use wintf::ecs::WindowHandle;

    use super::*;
    use crate::sample_test_support::switch_rig;
    use areka_placement::follow::OffsetBase;
    use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
    use areka_placement::source::GhostTitles;

    use areka_session::ghost_session::ghost_session_scope_rect::{
        ScopeRectReadSeam, ScreenRect, WindowKey,
    };
    use areka_session::ghost_session::{RuntimeRebuild, rebuild_runtime_in_place};
    use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

    /// 窓の印ごとに違う矩形（左＝印の値）を返す偽の OS で、答えの数からどの窓を引いたか分かる。
    fn rect_of(raw: isize) -> ScreenRect {
        let x = raw as i32;
        ScreenRect {
            left: x,
            top: 0,
            right: x + 1,
            bottom: 1,
        }
    }

    fn fake_handle(raw: usize) -> WindowHandle {
        WindowHandle::from_raw(raw as *mut std::ffi::c_void)
    }

    fn placement(scope: usize) -> ScopePlacement {
        ScopePlacement {
            scope,
            char_pos: PointPx { x: 1483, y: 733 },
            char_size: SizePx { w: 434, h: 687 },
            balloon_pos: PointPx { x: 1071, y: 708 },
            balloon_size: SizePx { w: 223, h: 158 },
            balloon_offset: PointPx { x: -412, y: -25 },
            balloon_offset_base: OffsetBase::unpinned(PointPx { x: -412, y: -25 }),
            balloon_limit: true,
            anchor: Anchor::Bottom,
            balloon_keyword_base: None,
        }
    }

    fn booted_rig() -> SwitchRig {
        boot_with_windows(switch_rig(vec![(
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
        )]))
    }

    /// 起動の前に偽の OS と、スコープ 0・1 の窓の一式（キャラクター 0x10・0x11、バルーン 0x20・0x21）を
    /// 窓なしで入れた A の試験台を起こし、定常に着かせる。
    pub(super) fn boot_with_windows(mut rig: SwitchRig) -> SwitchRig {
        rig.plant_boot_record("A");
        rig.world
            .insert_resource(ScopeRectReadSeam(Arc::new(|k: WindowKey| {
                Some(rect_of(k.0))
            })));
        let gw = areka_placement::test_support::spawn_first_seat_windows(
            &mut rig.world,
            &[placement(0), placement(1)],
            &GhostTitles::from_scope_titles([(0, "s".to_string()), (1, "k".to_string())]),
        );
        for (scope, ch, ba) in [(0, 0x10, 0x20), (1, 0x11, 0x21)] {
            rig.world
                .entity_mut(gw.char_window(scope).unwrap())
                .insert(fake_handle(ch));
            rig.world
                .entity_mut(gw.balloon_window(scope).unwrap())
                .insert(fake_handle(ba));
        }
        rig.boot("A");
        assert!(rig.wait_steady(), "A が定常に着く");
        rig
    }

    const NAMES: [&str; 4] = [
        "currentghost.scope(0).rect",
        "currentghost.scope(1).rect",
        "currentghost.balloon.scope(0).rect",
        "currentghost.balloon.scope(2).rect",
    ];

    /// 同じ時点に MCP の `handle` と、本番のゴーストの道（`\![get,property]` の受け口
    /// `PropGetCueSink` が kanade へ頼む返し）が同じ値を返す。MCP の値なしは「無い名前」、
    /// ゴーストの道では空の文字列（ゴーストの道は値なしと空を区別しない）。
    ///
    /// # 非空虚性
    /// 結線（`wire`）を外すと両方の道が全部値なしで赤。受け口を別の実行系の読み口で組むと、
    /// ゴーストの道の矩形が空で赤。
    #[test]
    fn mcp_and_ghost_paths_answer_the_same_window_rects() {
        let mut rig = booted_rig();
        let (tx, rx) = mpsc::channel();
        {
            let runtime = runtime_of(&rig.world);
            let asker = ghost_asker_id(&runtime.mount().shiori.dir);
            let (writes, _) = areka_ghost::prop_write_queue::spawn_prop_write_queue(
                areka_ghost::prop_write_queue::ghost_layer_port(
                    runtime.sylphya_reader().clone(),
                    asker.clone(),
                ),
            );
            let mut sink = PropGetCueSink::new(runtime.sylphya_reader().clone(), asker, tx, writes);
            let tokens: Vec<&str> = ["property", "OnRectProbe"]
                .into_iter()
                .chain(NAMES)
                .collect();
            sink.emit(carrier_cue("get", &tokens));
        }
        let ghost = crate::mcp::resolve::active(&rig.world)
            .into_iter()
            .next()
            .expect("起動中のゴーストがある");

        let mcp: Vec<_> = NAMES
            .iter()
            .map(|n| ask(&mut rig.world, &ghost, n))
            .collect();
        let shiori: Vec<_> = rx
            .try_iter()
            .map(|m| match m {
                KanadeMsg::PropertyEvent { id, references } => (id, references),
                _ => panic!("PropertyEvent 以外が届いた"),
            })
            .collect();
        let down = rig.shutdown();

        assert_eq!(
            (mcp, shiori, down),
            (
                vec![
                    Some(outcome::value("16,0,17,1")),
                    Some(outcome::value("17,0,18,1")),
                    Some(outcome::value("32,0,33,1")),
                    Some(outcome::ng("Cannot find such property name.")),
                ],
                vec![(
                    "OnRectProbe".to_string(),
                    ["16,0,17,1", "17,0,18,1", "32,0,33,1", ""]
                        .map(str::to_string)
                        .to_vec()
                )],
                true
            ),
            "（{NAMES:?} への MCP の答え・ゴーストの道の返し・降ろせた）"
        );
    }

    /// `reload`（実行系をその場で作り直す道）の後、MCP の `handle` が新しい sylphya の読み口で同じ窓の
    /// 矩形を答える。前の実行系にだけ載せた `test.marker` が後で無い名前になることで、
    /// 答えが新しい読み口から来たと分かる。
    ///
    /// # 非空虚性
    /// `rewire_runtime_consumers` の `wire` を外すと、作り直した後の矩形が「無い名前」で赤。
    #[test]
    fn reload_answers_the_same_rect_through_the_new_reader() {
        let mut rig = booted_rig();
        {
            let runtime = runtime_of(&rig.world);
            let publisher = runtime.sylphya_publisher();
            publisher.set(
                ghost_asker_id(&runtime.mount().shiori.dir),
                "test.marker".into(),
                "old".into(),
            );
            publisher
                .barrier_within(SPIN_WAIT)
                .expect("載せた値が反映される");
        }
        let ghost = crate::mcp::resolve::active(&rig.world)
            .into_iter()
            .next()
            .expect("起動中のゴーストがある");
        let ask_both =
            |rig: &mut SwitchRig| [NAMES[0], "test.marker"].map(|n| ask(&mut rig.world, &ghost, n));
        let before = ask_both(&mut rig);
        let rebuilt = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
        let after = ask_both(&mut rig);
        let down = rig.shutdown();

        assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
        let rect = || Some(outcome::value("16,0,17,1"));
        assert_eq!(
            (before, after, down),
            (
                [rect(), Some(outcome::value("old"))],
                [rect(), Some(outcome::ng("Cannot find such property name."))],
                true
            ),
            "（作り直す前の答え・作り直した後の答え・降ろせた）"
        );
    }
}

// ---- 窓が居るモニターの値 ----

mod scope_monitor {
    use std::sync::Arc;
    use std::sync::mpsc;

    use areka_ghost::prop_get_sink::PropGetCueSink;
    use areka_ghost::sylphya_wiring::ghost_asker_id;
    use areka_kanade::KanadeMsg;
    use areka_runtime::consumer_ledger::test_support::carrier_cue;
    use areka_sakura::contract::CueSink;
    use areka_session::ghost_session::ghost_session_scope_monitor::{
        MonitorReading, ScopeMonitorReadSeam,
    };
    use areka_session::ghost_session::ghost_session_scope_rect::ScreenRect;
    use areka_session::ghost_session::{RuntimeRebuild, rebuild_runtime_in_place};
    use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

    use super::scope_rect::boot_with_windows;
    use super::*;
    use crate::sample_test_support::switch_rig;

    const NAMES: [&str; 8] = [
        "currentghost.scope(0).currentmonitor.rect",
        "currentghost.scope(0).currentmonitor.work",
        "currentghost.scope(0).currentmonitor.primary",
        "currentghost.scope(0).currentmonitor.bpp",
        "currentghost.scope(2).currentmonitor.rect",
        "currentghost.scope(2).currentmonitor.work",
        "currentghost.scope(2).currentmonitor.primary",
        "currentghost.scope(2).currentmonitor.bpp",
    ];

    fn booted_rig() -> SwitchRig {
        let mut rig = switch_rig(vec![(
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
        )]);
        rig.world
            .insert_resource(ScopeMonitorReadSeam(Arc::new(|r: ScreenRect| {
                Some(MonitorReading {
                    rect: ScreenRect {
                        left: r.left - 1,
                        top: 0,
                        right: r.right + 1,
                        bottom: 2,
                    },
                    work: r,
                    primary: true,
                    bpp: Some(32),
                })
            })));
        boot_with_windows(rig)
    }

    const VALUES: [&str; 4] = ["15,0,18,2", "16,0,17,1", "1", "32"];

    /// 同じ時点に MCP の `handle` と、ゴーストの道（`PropGetCueSink`）が同じ値を返す。窓の無い
    /// スコープは MCP が「無い名前」、ゴーストの道が空の文字列。英字の大小違いの名前も同じ値。
    ///
    /// # 非空虚性
    /// 4 つの名前の登録を外すと両方の道が値なしで赤。受け口を別の実行系の読み口で組むと
    /// ゴーストの道の値が空で赤。
    #[test]
    fn mcp_and_ghost_paths_answer_the_same_monitor_values() {
        let mut rig = booted_rig();
        let (tx, rx) = mpsc::channel();
        {
            let runtime = runtime_of(&rig.world);
            let asker = ghost_asker_id(&runtime.mount().shiori.dir);
            let (writes, _) = areka_ghost::prop_write_queue::spawn_prop_write_queue(
                areka_ghost::prop_write_queue::ghost_layer_port(
                    runtime.sylphya_reader().clone(),
                    asker.clone(),
                ),
            );
            let mut sink = PropGetCueSink::new(runtime.sylphya_reader().clone(), asker, tx, writes);
            let tokens: Vec<&str> = ["property", "OnMonitorProbe"]
                .into_iter()
                .chain(NAMES)
                .collect();
            sink.emit(carrier_cue("get", &tokens));
        }
        let ghost = crate::mcp::resolve::active(&rig.world)
            .into_iter()
            .next()
            .expect("起動中のゴーストがある");

        let mcp: Vec<_> = NAMES
            .iter()
            .chain(&["CURRENTGHOST.SCOPE(0).CURRENTMONITOR.RECT"])
            .map(|n| ask(&mut rig.world, &ghost, n))
            .collect();
        let shiori: Vec<_> = rx
            .try_iter()
            .map(|m| match m {
                KanadeMsg::PropertyEvent { id, references } => (id, references),
                _ => panic!("PropertyEvent 以外が届いた"),
            })
            .collect();
        let down = rig.shutdown();

        let [rect, work, primary, bpp] = VALUES;
        let none = || Some(outcome::ng("Cannot find such property name."));
        assert_eq!(
            (mcp, shiori, down),
            (
                vec![
                    Some(outcome::value(rect)),
                    Some(outcome::value(work)),
                    Some(outcome::value(primary)),
                    Some(outcome::value(bpp)),
                    none(),
                    none(),
                    none(),
                    none(),
                    Some(outcome::value(rect)),
                ],
                vec![(
                    "OnMonitorProbe".to_string(),
                    [rect, work, primary, bpp, "", "", "", ""]
                        .map(str::to_string)
                        .to_vec()
                )],
                true
            ),
            "（{NAMES:?} への MCP の答え・ゴーストの道の返し・降ろせた）"
        );
    }

    /// `reload` の後、MCP の `handle` が新しい読み口で同じモニターの値を答える。前の実行系にだけ
    /// 載せた `test.marker` が後で無い名前になることで、答えが新しい読み口から来たと分かる。
    ///
    /// # 非空虚性
    /// `rewire_runtime_consumers` の `wire` を外すと、作り直した後の値が「無い名前」で赤。
    #[test]
    fn reload_answers_the_same_monitor_value_through_the_new_reader() {
        let mut rig = booted_rig();
        {
            let runtime = runtime_of(&rig.world);
            let publisher = runtime.sylphya_publisher();
            publisher.set(
                ghost_asker_id(&runtime.mount().shiori.dir),
                "test.marker".into(),
                "old".into(),
            );
            publisher
                .barrier_within(SPIN_WAIT)
                .expect("載せた値が反映される");
        }
        let ghost = crate::mcp::resolve::active(&rig.world)
            .into_iter()
            .next()
            .expect("起動中のゴーストがある");
        let ask_both =
            |rig: &mut SwitchRig| [NAMES[0], "test.marker"].map(|n| ask(&mut rig.world, &ghost, n));
        let before = ask_both(&mut rig);
        let rebuilt = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
        let after = ask_both(&mut rig);
        let down = rig.shutdown();

        assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
        let rect = || Some(outcome::value(VALUES[0]));
        assert_eq!(
            (before, after, down),
            (
                [rect(), Some(outcome::value("old"))],
                [rect(), Some(outcome::ng("Cannot find such property name."))],
                true
            ),
            "（作り直す前の答え・作り直した後の答え・降ろせた）"
        );
    }
}

// ---- バルーンの値 ----

mod balloon_props {
    use std::sync::mpsc;

    use areka_ghost::prop_get_sink::PropGetCueSink;
    use areka_ghost::prop_write_queue::{ghost_layer_port, spawn_prop_write_queue};
    use areka_ghost::sylphya_wiring::ghost_asker_id;
    use areka_kanade::KanadeMsg;
    use areka_placement::seat::in_seat_map;
    use areka_runtime::balloon_face_cue::BalloonFaceCueSink;
    use areka_runtime::consumer_ledger::test_support::carrier_cue;
    use areka_runtime::frame::RuntimeWiring;
    use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TalkCue};
    use areka_session::ghost_session::{RuntimeRebuild, rebuild_runtime_in_place};
    use areka_session::ghost_switch_test_support::{
        BALLOON, FakeShiori, RigSample, SwitchRig, copy_tree, standard_script,
    };
    use temp_path_kit::TempPath;

    use super::scope_rect::boot_with_windows;
    use super::*;
    use crate::sample_test_support::acquire_emo2;

    const NAMES: [&str; 6] = [
        "currentghost.balloon.scope(0).validwidth",
        "currentghost.balloon.scope(0).vertical",
        "currentghost.balloon.scope(0).num",
        "currentghost.balloon.scope(0).x",
        "currentghost.balloon.count",
        "currentghost.balloon.name",
    ];

    /// 面 0 の答え（`NAMES` の順）。`x` はバルーンの窓の印 0x20 を左端に返す偽の OS の値。
    const FACE0: [&str; 6] = ["315", "0", "0", "32", "2", "kakukaku for emo-gs"];

    /// emo2 のバルーンに、書ける範囲の左を広げた縦書きの面 2 を足し、窓の一式を入れて起こす。
    fn booted_rig() -> SwitchRig {
        let sample = acquire_emo2();
        let dir = TempPath::under_target("get-property-balloon-face2");
        let balloon = dir.path().join(BALLOON);
        copy_tree(
            sample.balloon(BALLOON).expect("emo2 の同梱バルーン"),
            &balloon,
            None,
        );
        std::fs::copy(balloon.join("balloons0.png"), balloon.join("balloons2.png"))
            .expect("面 2 の絵を置く");
        let mut face2 =
            std::fs::read_to_string(balloon.join("balloons0s.txt")).expect("面 0 の設定");
        face2.push_str("\r\nvalidrect.left,60\r\nvertical,1\r\n");
        std::fs::write(balloon.join("balloons2s.txt"), face2).expect("面 2 の設定を置く");
        let sample = RigSample {
            root: sample.root().to_path_buf(),
            ghost: sample.folder().to_path_buf(),
            bundled_balloon: balloon,
            keep: Box::new((sample, dir)),
        };
        boot_with_windows(SwitchRig::with(
            sample,
            crate::BODY_SYSTEMS,
            vec![(
                "A",
                FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
            )],
        ))
    }

    fn face_cue(key: &str) -> TalkCue {
        TalkCue::scheduled(
            dola::TimePoint::ZERO,
            dola::TimeSpan::ZERO,
            ActorKey::from("0".to_owned()),
            CueCommand::BalloonSurface { key: key.into() },
            dola::TimeSpan::ZERO,
        )
    }

    /// 本番の面の受け口と読みの受け口の列へ、`cues` に続けて `\![get,property,OnProbe,names…]` を
    /// 1 つずつ全部の受け口へ配り、kanade へ頼まれた返しの値を取り出す。フレームは回さない。
    pub(super) fn script_reads(world: &World, cues: Vec<TalkCue>, names: &[&str]) -> Vec<String> {
        let runtime = runtime_of(world);
        let reader = runtime.sylphya_reader();
        let asker = ghost_asker_id(&runtime.mount().shiori.dir);
        let (writes, _) = spawn_prop_write_queue(ghost_layer_port(reader.clone(), asker.clone()));
        let (tx, rx) = mpsc::channel();
        let table = in_seat_map::<RuntimeWiring>(world, GhostSeatId::FIRST)
            .expect("席に結線がある")
            .property_tables()
            .balloon_props;
        let mut sinks: Vec<Box<dyn CueSink>> = vec![
            Box::new(PropGetCueSink::new(reader.clone(), asker, tx, writes)),
            Box::new(BalloonFaceCueSink::new(table)),
        ];
        let tokens: Vec<&str> = ["property", "OnProbe"]
            .into_iter()
            .chain(names.iter().copied())
            .collect();
        for cue in cues.into_iter().chain([carrier_cue("get", &tokens)]) {
            for sink in &mut sinks {
                sink.emit(cue.clone());
            }
        }
        match rx.try_recv() {
            Ok(KanadeMsg::PropertyEvent { id, references }) if id == "OnProbe" => references,
            _ => panic!("読みの返しが届かない"),
        }
    }

    fn mcp_reads(rig: &mut SwitchRig, names: &[&str]) -> Vec<Option<ToolOutcome>> {
        let ghost = crate::mcp::resolve::active(&rig.world)
            .into_iter()
            .next()
            .expect("起動中のゴーストがある");
        names
            .iter()
            .map(|n| ask(&mut rig.world, &ghost, n))
            .collect()
    }

    fn values(texts: &[&str]) -> Vec<Option<ToolOutcome>> {
        texts.iter().map(|t| Some(outcome::value(*t))).collect()
    }

    /// 同じ時点に MCP の `handle` と台本の道（`PropGetCueSink` が kanade へ頼む返し）が、面に依る値・
    /// 窓の位置・バルーンの数・名前の代表で同じ値を返す。
    #[test]
    fn mcp_and_script_paths_answer_the_same_balloon_values() {
        let mut rig = booted_rig();
        let script = script_reads(&rig.world, vec![], &NAMES);
        let mcp = mcp_reads(&mut rig, &NAMES);
        let down = rig.shutdown();

        assert_eq!(
            (mcp, script, down),
            (values(&FACE0), FACE0.map(str::to_owned).to_vec(), true),
            "（{NAMES:?} への MCP の答え・台本の道の返し・降ろせた）"
        );
    }

    /// フレームを 1 回も回さずに `\b[2]` の合図と続く読みの合図を受け口の列へ配ると、読みは面 2 の値を
    /// 返す（表示の面が UI に着くのを待たない）。
    ///
    /// # 非空虚性
    /// 列から面の受け口を外すと、後の読みが面 0 の値のままで赤。
    #[test]
    fn a_read_right_after_the_face_cue_answers_the_new_face() {
        let mut rig = booted_rig();
        let names = &NAMES[..3];
        let before = script_reads(&rig.world, vec![], names);
        let after = script_reads(&rig.world, vec![face_cue("2")], names);
        let down = rig.shutdown();

        assert_eq!(
            (before, after, down),
            (
                FACE0[..3].iter().map(|t| t.to_string()).collect(),
                // 面 2 は縦書きで折り返しの幅に縛られず、左端を 60 へずらした分だけ狭い。
                ["296", "1", "2"].map(str::to_owned).to_vec(),
                true
            ),
            "（{names:?} の合図の前の返し・`\\b[2]` の直後の返し・降ろせた）"
        );
    }

    /// SHIORI だけの読み直し（実行系をその場で作り直す道）の後も、MCP と台本の道が新しい読み口で同じ
    /// 値を返す。前の実行系にだけ載せた `test.marker` が後で無い名前になることで、答えが新しい読み口
    /// から来たと分かる。
    #[test]
    fn reload_answers_the_same_balloon_values_through_the_new_reader() {
        let mut rig = booted_rig();
        {
            let runtime = runtime_of(&rig.world);
            let publisher = runtime.sylphya_publisher();
            publisher.set(
                ghost_asker_id(&runtime.mount().shiori.dir),
                "test.marker".into(),
                "old".into(),
            );
            publisher
                .barrier_within(SPIN_WAIT)
                .expect("載せた値が反映される");
        }
        let with_marker: Vec<&str> = NAMES.into_iter().chain(["test.marker"]).collect();
        let before = mcp_reads(&mut rig, &with_marker);
        let rebuilt = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
        let after = mcp_reads(&mut rig, &with_marker);
        let script = script_reads(&rig.world, vec![], &NAMES);
        let down = rig.shutdown();

        assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
        let with = |last: Option<ToolOutcome>| {
            let mut answers = values(&FACE0);
            answers.push(last);
            answers
        };
        assert_eq!(
            (before, after, script, down),
            (
                with(Some(outcome::value("old"))),
                with(Some(outcome::ng("Cannot find such property name."))),
                FACE0.map(str::to_owned).to_vec(),
                true
            ),
            "（読み直す前の MCP の答え・読み直した後の MCP の答え・後の台本の道の返し・降ろせた）"
        );
    }
}

// ---- 起動のスコープのバルーン ----

mod balloon_boot {
    use areka_placement::seat::in_seat_map;
    use areka_runtime::frame::RuntimeWiring;
    use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

    use super::balloon_props::script_reads;
    use super::*;
    use crate::sample_test_support::switch_rig;

    fn wiring(world: &World) -> &RuntimeWiring {
        in_seat_map::<RuntimeWiring>(world, GhostSeatId::FIRST).expect("席に結線がある")
    }

    fn installed_scopes(world: &World) -> Vec<u32> {
        let mut scopes: Vec<u32> = wiring(world).balloon_definitions.keys().copied().collect();
        scopes.sort_unstable();
        scopes
    }

    const NAMES: [&str; 6] = [
        "currentghost.balloon.scope(0).validwidth",
        "currentghost.balloon.scope(0).num",
        "currentghost.balloon.scope(0).vertical",
        "currentghost.balloon.scope(1).validwidth",
        "currentghost.balloon.scope(1).num",
        "currentghost.balloon.scope(1).vertical",
    ];

    /// 起動の最初の台本の合図（受け口 `BalloonLifecycleSink` が最初の合図で送る `TalkStarted`）は、
    /// UI のフレームを 1 つも回さずに受け口へ流れ、そのとき起動のスコープの定義の束はまだ装着されて
    /// いない（装着は `Update` のフレームの相で、台本の側にそれを待つ門が無い）。それでも台本の読みは
    /// 起動のスコープの幅・面の ID・書字方向の値を返す。
    ///
    /// # 非空虚性
    /// 台本の合図が装着を待つ形になると、フレームを回さない足場では合図が流れず待ちが打ち切りで赤。
    /// 装着より前に起動のスコープの値を表へ入れないと、読みが空の文字列で赤。
    #[test]
    fn first_boot_cue_reads_the_boot_scope_values_before_they_are_installed() {
        let mut rig = switch_rig(vec![(
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
        )]);
        rig.plant_boot_record("A");
        rig.boot("A");
        let at_seat = installed_scopes(&rig.world);
        let mut started = false;
        let flowed = rig.pump_talking_until(|rig| {
            started |= wiring(&rig.world)
                .lifecycle_rx
                .try_iter()
                .any(|s| matches!(s, TalkLifecycleSignal::TalkStarted { .. }));
            started
        });
        let at_first_cue = installed_scopes(&rig.world);
        let reads = script_reads(&rig.world, vec![], &NAMES);
        let down = rig.shutdown();

        assert_eq!(
            (at_seat, flowed, at_first_cue, reads, down),
            (
                vec![],
                true,
                vec![],
                ["315", "0", "0", "216", "0", "0"]
                    .map(str::to_owned)
                    .to_vec(),
                true
            ),
            "（席を据えた時の装着済みのスコープ・最初の合図が流れた・その時の装着済みのスコープ・{NAMES:?} の台本の読み・降ろせた）"
        );
    }
}
