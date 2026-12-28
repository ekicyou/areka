use areka_placement::seat::GhostSeatId;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use temp_path_kit::TempPath;

use super::*;

fn ctx() -> MenuContext {
    MenuContext {
        seat: GhostSeatId::FIRST,
        scope: 0,
    }
}

/// 記憶の置き場を `app` にして起動した World。
fn booted(app: &TempPath) -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    crate::os_notification::install_for_test(&mut world, app.child("app"));
    world
}

fn checked(world: &World) -> Option<bool> {
    os_notification_item(world, &ctx()).checked
}

fn choose(world: &mut World) {
    let ItemBody::Action(action) = os_notification_item(world, &ctx()).body else {
        panic!("葉のはず");
    };
    action(world, &ctx());
}

#[test]
fn the_check_follows_the_choice_and_choosing_it_switches_and_is_remembered() {
    let app = TempPath::under_target("os-notification-menu");
    let mut world = booted(&app);
    let item = os_notification_item(&world, &ctx());
    assert_eq!(
        (item.label.as_str(), item.caption_resource, item.enabled),
        ("通知を受け取る", None, true)
    );
    assert_eq!(checked(&world), Some(false));

    choose(&mut world);
    assert_eq!(checked(&world), Some(true));
    assert_eq!(checked(&booted(&app)), Some(true));

    choose(&mut world);
    assert_eq!(checked(&world), Some(false));
}
