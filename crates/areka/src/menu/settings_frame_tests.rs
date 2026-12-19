use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;
use log_capture_kit::capture;

use super::*;
use crate::menu::plan::{self, PlanEntry};

fn ctx(seat: GhostSeatId, scope: u32) -> MenuContext {
    MenuContext { seat, scope }
}

#[test]
fn the_item_is_a_fixed_always_enabled_leaf_with_a_replaceable_name() {
    let item = settings_item(&World::new(), &ctx(GhostSeatId::FIRST, 0));
    assert_eq!(
        (
            item.label.as_str(),
            item.caption_resource,
            item.enabled,
            item.checked
        ),
        ("設定…", Some("configurationbutton.caption"), true, None)
    );
    assert!(matches!(item.body, ItemBody::Action(_)));
}

#[test]
fn the_plan_puts_settings_right_before_info_with_the_same_name_for_every_menu_kind() {
    let world = World::new();
    let c = ctx(GhostSeatId::FIRST, 0);
    let plan = plan::build(
        vec![
            (Frame::Settings, settings_item(&world, &c)),
            (Frame::Info, super::super::info_frame::info_item(&world, &c)),
        ],
        &captions::interpret(Ok(vec![]), None, 0).captions,
    );
    assert!(matches!(
        &plan.entries[0],
        PlanEntry::Item { label, enabled: true, .. } if label == "設定…"
    ));
    assert!(matches!(&plan.entries[1], PlanEntry::Submenu { label, .. } if label == "情報"));
}

#[test]
fn choosing_it_asks_the_window_desk_for_the_menu_owner_seat() {
    let mut world = World::new();
    let seat = (0..2)
        .map(|i| {
            areka_placement::seat::GhostSeatIndex::allocate(
                &mut world,
                areka_placement::seat::GhostSeatNames {
                    name: format!("g{i}"),
                    sakura_name: format!("s{i}"),
                },
            )
            .0
        })
        .last()
        .unwrap();
    assert_ne!(seat, GhostSeatId::FIRST);
    let ItemBody::Action(action) = settings_item(&world, &ctx(seat, 1)).body else {
        panic!("葉のはず");
    };
    let ((), events) = capture(|| action(&mut world, &ctx(seat, 1)));
    let requested: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("settings_window_requested"))
        .collect();
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].field("origin"), Some("menu"));
    assert_eq!(requested[0].field("seat"), Some(seat.to_string().as_str()));
}
