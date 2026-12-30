//! 本体の口の束（`BODY_SYSTEMS`）が据わること・据わらないときの倒れ方と、`register_body` が足す系の並びと走る位置を確かめるテスト。

use std::any::TypeId;

use bevy_ecs::schedule::{InternedSystemSet, NodeId, Schedules, SystemSet};
use bevy_ecs::system::{IntoSystem, System};
use bevy_ecs::world::World;
use log_capture_kit::capture;
use tracing::Level;
use wintf::AppExit;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;
use wintf::ecs::world::EcsWorld;

use areka_input::input_slot::InputSlot;
use areka_session::body_systems::BodySystems;
use areka_session::ghost_session::register_systems;
use areka_session::ghost_switch_test_support::input_drain_types;

use crate::body_register::register_body;
use crate::reactor::ReactorPumped;

fn registered_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_systems(&mut world, crate::BODY_SYSTEMS);
    register_body(&mut world);
    world
}

/// 本体の束で登録すると、束が資源として据わる。
#[test]
fn register_systems_installs_body_systems() {
    let world = registered_world();

    assert!(
        world.get_resource::<BodySystems>().is_some(),
        "register_systems の後に BodySystems の資源が無い"
    );
}

/// 束の無い World では `body_systems_missing` の error を 1 行残す。
#[test]
fn missing_body_systems_logs_one_error() {
    let world = World::new();

    let (_, events) = capture(|| BodySystems::of(&world));

    assert_eq!(
        super::levels_of(&events, "body_systems_missing"),
        vec![Level::ERROR]
    );
}

/// `Input` の段で、インストール → 更新 → MCP の汲み出しの系がこの順に 1 つずつ並ぶ
/// （系の名は bevy の `debug` の機能が無いと読めないので、型で引く）。
#[test]
fn register_body_registers_install_update_mcp_in_order() {
    let world = registered_world();
    let wanted: [TypeId; 3] = [
        IntoSystem::into_system(crate::install::desk::drain).system_type(),
        IntoSystem::into_system(crate::update::desk::drain).system_type(),
        IntoSystem::into_system(crate::mcp::drain).system_type(),
    ];
    let input = world
        .resource::<Schedules>()
        .get(Input)
        .expect("Input の段が在る");

    let found: Vec<TypeId> = input
        .graph()
        .systems
        .iter()
        .map(|(_, system, _)| system.system_type())
        .filter(|ty| wanted.contains(ty))
        .collect();

    assert_eq!(
        found, wanted,
        "Input の段の (install, update, mcp) の汲み出しの系の並びが登録の順でない"
    );
}

/// 説明書の読み込みの結果を取り出す系が `Input` の段に 1 つ並ぶ。
#[test]
fn register_body_registers_the_readme_load_drain() {
    let world = registered_world();
    let wanted =
        IntoSystem::into_system(crate::menu::readme_window::drain_readme_loads).system_type();
    let input = world
        .resource::<Schedules>()
        .get(Input)
        .expect("Input の段が在る");

    let found = input
        .graph()
        .systems
        .iter()
        .filter(|(_, system, _)| system.system_type() == wanted)
        .count();

    assert_eq!(found, 1);
}

/// 本番の登録をした `Input` の段は輪なしで組め、配送 → 通知の受け取り → フォルダの追加 → 1 つ目の組（6 つ）→
/// 2 つ目の組（4 つ）→ areka-session の 6 つの取り出し（5 つ目と 6 つ目の間に窓を開く要求の取り出し）の順に走る。2 つの登録の順を入れ替えても同じである。
#[test]
fn body_systems_run_in_their_input_slots() {
    for session_first in [true, false] {
        let mut ecs = EcsWorld::new();
        let world = ecs.world_mut();
        world.insert_non_send(AppExit::new());
        if session_first {
            register_systems(world, crate::BODY_SYSTEMS);
            register_body(world);
        } else {
            register_body(world);
            register_systems(world, crate::BODY_SYSTEMS);
        }
        crate::roots::install(world);
        crate::os_notification::register(world);

        // 走った順だけでは、名前の指定を外しても偶然同じ順に並べば通るので、指定そのものも見る。
        {
            let schedules = world.resource::<Schedules>();
            let graph = schedules.get(Input).expect("Input の段が在る").graph();
            let drains = input_drain_types().map(|wanted| {
                let (key, system, _) = graph
                    .systems
                    .iter()
                    .find(|(_, system, _)| system.system_type() == wanted)
                    .expect("載っている");
                (key, system.default_system_sets()[0])
            });
            let named = |before: InternedSystemSet, after| {
                let before = graph.system_sets.get_key(before).expect("組が在る");
                graph
                    .dependency()
                    .graph()
                    .contains_edge(NodeId::Set(before), NodeId::System(after))
            };
            assert_eq!(
                drains.map(|(key, _)| named(InputSlot::AfterBalloonLeave.intern(), key)),
                [true; 6],
                "6 つの取り出しが 2 つ目の組の後と決めてあるか"
            );
            let chained: Vec<bool> = drains
                .windows(2)
                .map(|pair| named(pair[0].1, pair[1].0))
                .collect();
            let window_open_type =
                IntoSystem::into_system(crate::window_open_cue::drain).system_type();
            let (window_open, ..) = graph
                .systems
                .iter()
                .find(|(_, system, _)| system.system_type() == window_open_type)
                .expect("載っている");
            let open_drain = graph.system_sets.get_key(drains[5].1).expect("組が在る");
            assert_eq!(
                [
                    named(drains[4].1, window_open),
                    graph
                        .dependency()
                        .graph()
                        .contains_edge(NodeId::System(window_open), NodeId::Set(open_drain)),
                ],
                [true; 2],
                "窓を開く要求の取り出しが、切替の取り出しの後・外を開く要求の取り出しの前と決めてあるか"
            );
            assert_eq!(
                chained, [true; 5],
                "6 つの取り出しが 1 つ前の取り出しの後と決めてあるか"
            );
        }

        world.run_schedule(Input);

        let schedules = world.resource::<Schedules>();
        let input = schedules.get(Input).expect("Input の段が在る");
        let mut ran: Vec<_> = input
            .systems()
            .expect("1 回回したので組めている")
            .map(|(key, system)| (system.get_last_run().get(), key, system.system_type()))
            .collect();
        ran.sort_by_key(|(tick, ..)| *tick);
        let in_set = |set: InternedSystemSet| -> Vec<usize> {
            let keys = input.graph().systems_in_set(set).expect("組が在る");
            (0..ran.len())
                .filter(|at| keys.contains(&ran[*at].1))
                .collect()
        };
        let at = |system: TypeId| {
            ran.iter()
                .position(|(.., ty)| *ty == system)
                .expect("載っている")
        };

        let before = [
            at(IntoSystem::into_system(crate::settings::collect_written).system_type()),
            in_set(ReactorPumped.intern())[0],
            at(
                IntoSystem::into_system(crate::menu::readme_window::drain_readme_loads)
                    .system_type(),
            ),
            at(IntoSystem::into_system(crate::mcp::drain).system_type()),
            at(IntoSystem::into_system(crate::update::desk::drain).system_type()),
            at(IntoSystem::into_system(crate::install::desk::drain).system_type()),
        ];
        assert_eq!(
            in_set(InputSlot::BeforeChoiceDrain.intern()),
            before,
            "1 つ目の組の系と走った順（areka-session を先に登録: {session_first}）"
        );
        let after = in_set(InputSlot::AfterBalloonLeave.intern());
        let menu = [
            at(IntoSystem::into_system(crate::menu::trigger::poll_menu_query).system_type()),
            at(IntoSystem::into_system(crate::menu::reactor_show::poll_menu_outcome).system_type()),
            at(IntoSystem::into_system(crate::reactor::icon_actions::run).system_type()),
        ];
        assert_eq!(
            (after.len(), menu.iter().all(|at| after.contains(at))),
            (4, true),
            "(2 つ目の組の数, メニューの系が入っている)"
        );
        let mut order = vec![
            at(IntoSystem::into_system(dispatch_pointer_events).system_type()),
            at(IntoSystem::into_system(crate::os_notification::handle_deliveries).system_type()),
            at(IntoSystem::into_system(crate::roots::desk::drain).system_type()),
        ];
        order.extend(before);
        order.extend(after);
        order.extend(input_drain_types().map(at));
        // 切替の取り出しと、外を開く要求の取り出しの間。
        let window_open = IntoSystem::into_system(crate::window_open_cue::drain).system_type();
        order.insert(order.len() - 1, at(window_open));
        assert!(
            order.is_sorted(),
            "(配送, 通知, フォルダの追加, 1 つ目の組, 2 つ目の組, 6 つの取り出しと窓を開く要求の取り出し) の走った位置 {order:?}（areka-session を先に登録: {session_first}）"
        );
    }
}
