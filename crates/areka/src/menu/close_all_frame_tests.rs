//! 1 体の World での「終了」と「すべて終了」の決定論テスト。

use std::sync::mpsc::{Receiver, channel};

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::{CloseReason, KanadeMsg};
use areka_placement::seat::{GhostSeatId, SeatMapForTest};
use areka_runtime::hit_region::HitRegion;
use bevy_ecs::world::World;

use super::super::captions::CaptionMap;
use super::super::plan::{PlanEntry, build};
use super::super::{Frame, ItemBody, MenuContext, MenuItem, staged_menu, wire_menu};

fn no_region(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (x, y),
    }
}

/// 席 1 つと入力の結線を持ち、メニューを結線して「すべて終了」を登記した World と、入力の送り先の受け端。
fn one_seat_world() -> (World, Receiver<KanadeMsg>) {
    let mut world = World::new();
    let (menu_tx, _menu_rx) = channel();
    wire_menu(&mut world, menu_tx);
    super::register(&mut world);
    let (tx, rx) = channel();
    areka_placement::test_support::ensure_first_seat(&mut world);
    world.init_resource::<areka_interface::seat_closing::SeatClosing>();
    world.put_first_seat_map(MouseWiring::new(tx, RegionSource::Mock(no_region)));
    (world, rx)
}

fn item_of(world: &World, frame: Frame) -> MenuItem {
    staged_menu(world)
        .registry
        .snapshot(
            world,
            &MenuContext {
                seat: GhostSeatId::FIRST,
                scope: 0,
            },
        )
        .into_iter()
        .find_map(|(f, item)| (f == frame).then_some(item))
        .unwrap_or_else(|| panic!("{frame:?} は登記済み"))
}

fn choose(world: &mut World, frame: Frame, scope: u32) {
    let ItemBody::Action(action) = item_of(world, frame).body else {
        panic!("{frame:?} は葉のはず");
    };
    action(
        world,
        &MenuContext {
            seat: GhostSeatId::FIRST,
            scope,
        },
    );
}

/// 「すべて終了」は既定名と `quitbutton.caption` を持つ、常に選べる葉。
#[test]
fn the_close_all_item_carries_its_caption_resource_and_is_always_enabled() {
    let (world, _rx) = one_seat_world();

    let item = item_of(&world, Frame::CloseAll);

    assert_eq!(
        (
            item.label.as_str(),
            item.caption_resource,
            item.enabled,
            item.checked
        ),
        ("すべて終了", Some("quitbutton.caption"), true, None)
    );
    assert!(matches!(item.body, ItemBody::Action(_)));
}

/// 項目名は、返らないとき・空のときは「すべて終了」、返ればそのまま（`&` も素通し）。
#[test]
fn the_close_all_label_follows_the_resource_and_falls_back_when_absent_or_empty() {
    let (world, _rx) = one_seat_world();

    for (answer, shown) in [
        (None, "すべて終了"),
        (Some(""), "すべて終了"),
        (Some("みんな帰る(&Q)"), "みんな帰る(&Q)"),
    ] {
        let mut captions = CaptionMap::default();
        if let Some(answer) = answer {
            captions.insert("quitbutton.caption", answer.to_string());
        }
        let item = item_of(&world, Frame::CloseAll);

        let plan = build(vec![(Frame::CloseAll, item)], &captions);

        assert!(
            matches!(&plan.entries[..], [PlanEntry::Item { label, .. }] if label == shown),
            "{answer:?}: {:?}",
            plan.entries
        );
    }
}

/// 1 体のとき「終了」と「すべて終了」のどちらも、窓のスコープを載せた `UserAll` をちょうど 1 件送る。
#[test]
fn with_one_ghost_both_close_items_send_one_user_all() {
    for frame in [Frame::Close, Frame::CloseAll] {
        for scope in [0, 1] {
            let (mut world, rx) = one_seat_world();

            choose(&mut world, frame, scope);

            let sent: Vec<Option<CloseReason>> = rx
                .try_iter()
                .map(|m| match m {
                    KanadeMsg::CloseRequest { reason } => Some(reason),
                    _ => None,
                })
                .collect();
            assert!(
                matches!(
                    sent.as_slice(),
                    [Some(CloseReason::UserAll { scope: s })] if *s == scope
                ),
                "{frame:?} scope={scope}: {sent:?}"
            );
        }
    }
}
