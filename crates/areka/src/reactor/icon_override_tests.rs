//! `reactor::icon_override` の決定論テスト。

use std::path::Path;

use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_current::{
    BalloonDecision, BalloonRoute, ConfigInputs, CurrentGhost, GhostDecision, GhostRoute,
    GhostSeatCurrent,
};
use areka_placement::seat::{GhostSeat, GhostSeatIndex, GhostSeatNames, forget_seat};
use areka_reactor::IconId;
use log_capture_kit::{CapturedEvent, capture, events_named};
use temp_path_kit::TempPath;

use super::super::seat_icons::{self, FakeTray, TrayCall};
use super::*;

const KEPT: Effect = Effect::Kept;
const REPLACED: Effect = Effect::Replaced;
const RESTORED: Effect = Effect::Restored;

fn script(picture: Option<&str>, text: Option<&str>) -> ScriptIcon {
    ScriptIcon {
        picture: picture.map(PathBuf::from),
        text: text.map(str::to_owned),
    }
}

fn set(picture: PictureChange, text: Option<&str>) -> IconChange {
    IconChange::Set {
        picture,
        text: text.map(str::to_owned),
    }
}

fn replace(path: &str) -> PictureChange {
    PictureChange::Replace(PathBuf::from(path))
}

fn own(tip: &str, image: Option<&str>) -> OwnIcon {
    OwnIcon {
        label: "sakura".to_owned(),
        dir: PathBuf::from("ghost"),
        tip: tip.to_owned(),
        image: image.map(PathBuf::from),
    }
}

fn restored(had: bool) -> Effect {
    if had { RESTORED } else { KEPT }
}

#[test]
fn apply_covers_every_combination() {
    for had_picture in [false, true] {
        for had_text in [false, true] {
            let old_picture = had_picture.then_some("old.png");
            let old_text = had_text.then_some("old");
            let cases = [
                (
                    set(PictureChange::Restore, None),
                    (None, old_text),
                    (restored(had_picture), KEPT),
                ),
                (
                    set(PictureChange::Restore, Some("new")),
                    (None, Some("new")),
                    (restored(had_picture), REPLACED),
                ),
                (
                    set(replace("new.png"), None),
                    (Some("new.png"), old_text),
                    (REPLACED, KEPT),
                ),
                (
                    set(replace("new.png"), Some("new")),
                    (Some("new.png"), Some("new")),
                    (REPLACED, REPLACED),
                ),
                (
                    IconChange::Reset,
                    (None, None),
                    (restored(had_picture), restored(had_text)),
                ),
            ];
            for (change, (picture, text), (picture_effect, text_effect)) in cases {
                let mut icon = script(old_picture, old_text);
                let applied = icon.apply(change.clone());
                let context = format!("{had_picture} {had_text} {change:?}");
                assert_eq!(icon, script(picture, text), "{context}");
                assert_eq!(
                    applied,
                    Applied {
                        picture: picture_effect,
                        text: text_effect
                    },
                    "{context}"
                );
                assert_eq!(
                    applied.changed(),
                    picture_effect != KEPT || text_effect != KEPT,
                    "{context}"
                );
                assert_eq!(
                    icon.is_empty(),
                    picture.is_none() && text.is_none(),
                    "{context}"
                );
            }
        }
    }
}

#[test]
fn replacing_with_the_same_path_counts_as_replaced() {
    let mut icon = script(Some("a.png"), None);
    let applied = icon.apply(set(replace("a.png"), None));
    assert_eq!(applied.picture, REPLACED);
    assert!(applied.changed());
}

#[test]
fn compose_picks_picture_and_text_separately() {
    let own = own("areka/sakura", Some("own.ico"));
    let cases = [
        (None, None, "areka/sakura", "own.ico"),
        (Some("new.png"), None, "areka/sakura", "new.png"),
        (None, Some("hello"), "hello", "own.ico"),
        (Some("new.png"), Some("hello"), "hello", "new.png"),
    ];
    for (picture, text, tip, image) in cases {
        let seat = SeatIcon {
            own: own.clone(),
            script: script(picture, text),
        };
        assert_eq!(
            compose(&seat.own, &seat.script),
            TrayIcon {
                label: "sakura".to_owned(),
                tip: tip.to_owned(),
                image: Some(PathBuf::from(image)),
            }
        );
    }
}

#[test]
fn override_stays_over_a_swapped_own_value_and_reset_reveals_it() {
    let minimized = own("minimized", Some("minimize.ico"));
    let mut icon = script(Some("new.png"), Some("hello"));
    let shown = compose(&minimized, &icon);
    assert_eq!(
        (shown.tip.as_str(), shown.image),
        ("hello", Some(PathBuf::from("new.png")))
    );

    icon.apply(IconChange::Reset);
    let shown = compose(&minimized, &icon);
    assert_eq!((shown.tip, shown.image), (minimized.tip, minimized.image));
}

/// `descript` を書いた検体のゴーストのフォルダ。`pictures` は `ghost\master` に置く。
fn ghost(label: &str, descript: &str, pictures: &[&str]) -> (TempPath, PathBuf) {
    let tmp = TempPath::under_target(label);
    let dir = tmp.child("ghost");
    std::fs::create_dir_all(master(&dir)).unwrap();
    write_descript(&dir, descript);
    for picture in pictures {
        std::fs::write(master(&dir).join(picture), b"x").unwrap();
    }
    (tmp, dir)
}

fn master(dir: &Path) -> PathBuf {
    dir.join("ghost").join("master")
}

fn write_descript(dir: &Path, descript: &str) {
    let text = format!("charset,UTF-8\r\n{descript}\r\n");
    std::fs::write(master(dir).join("descript.txt"), text).unwrap();
}

fn names(name: &str) -> GhostSeatNames {
    GhostSeatNames {
        name: name.to_owned(),
        sakura_name: "s".to_owned(),
    }
}

fn current(dir: &Path) -> GhostSeatCurrent {
    GhostSeatCurrent(CurrentGhost {
        cfg: ConfigInputs {
            ghost_root: dir.to_path_buf(),
            balloon_root: dir.join("balloon"),
        },
        ghost: GhostDecision {
            route: GhostRoute::Default,
            dir: dir.to_path_buf(),
            folder: None,
        },
        balloon: BalloonDecision {
            route: BalloonRoute::Default,
            dir: dir.join("balloon"),
            folder: None,
        },
    })
}

/// 席の変化の observer と代役の通知領域を持つ World に、ゴーストの居る席を 1 つ作る。
fn seated(name: &str, dir: &Path) -> (World, Entity) {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    super::super::register(&mut world);
    world.init_resource::<FakeTray>();
    let (_, entity) = GhostSeatIndex::allocate(&mut world, names(name));
    world.entity_mut(entity).insert(current(dir));
    take(&mut world);
    (world, entity)
}

fn take(world: &mut World) -> Vec<TrayCall> {
    std::mem::take(&mut world.resource_mut::<FakeTray>().0)
}

fn apply(world: &mut World, seat: Entity, change: IconChange) {
    world
        .get_mut::<SeatIcon>(seat)
        .expect("席に元の値が在る")
        .script
        .apply(change);
}

fn shown(world: &World, seat: Entity, label: &str, tip: &str, image: PathBuf) -> TrayCall {
    TrayCall::Set(
        IconId(world.get::<GhostSeat>(seat).unwrap().id.get()),
        TrayIcon {
            label: label.to_owned(),
            tip: tip.to_owned(),
            image: Some(image),
        },
    )
}

#[test]
fn rewriting_the_name_keeps_the_override_and_renews_only_the_other_side() {
    let (_tmp, dir) = ghost("icon_override_rename", "icon,a.ico", &["a.ico", "b.ico"]);
    let script_picture = master(&dir).join("script.png");
    let cases = [
        (
            set(PictureChange::Replace(script_picture.clone()), None),
            "areka/Emily2",
            script_picture.clone(),
        ),
        (
            set(PictureChange::Restore, Some("hello")),
            "hello",
            master(&dir).join("b.ico"),
        ),
        (
            set(
                PictureChange::Replace(script_picture.clone()),
                Some("hello"),
            ),
            "hello",
            script_picture,
        ),
    ];
    for (change, tip, image) in cases {
        write_descript(&dir, "icon,a.ico");
        let (mut world, seat) = seated("Emily", &dir);
        apply(&mut world, seat, change);
        let before = world.get::<SeatIcon>(seat).unwrap().script.clone();

        write_descript(&dir, "icon,b.ico");
        world.entity_mut(seat).insert(names("Emily2"));

        let expected = shown(&world, seat, "Emily2", tip, image);
        assert_eq!(take(&mut world), [expected]);
        assert_eq!(
            *world.get::<SeatIcon>(seat).unwrap(),
            SeatIcon {
                own: OwnIcon {
                    label: "Emily2".to_owned(),
                    dir: dir.clone(),
                    tip: "areka/Emily2".to_owned(),
                    image: Some(master(&dir).join("b.ico")),
                },
                script: before,
            }
        );
    }
}

#[test]
fn resetting_after_the_name_and_icon_changed_shows_the_new_values() {
    let (_tmp, dir) = ghost("icon_override_reset", "icon,a.ico", &["a.ico", "b.ico"]);
    let (mut world, seat) = seated("Emily", &dir);
    let script_picture = master(&dir).join("script.png");
    apply(
        &mut world,
        seat,
        set(
            PictureChange::Replace(script_picture.clone()),
            Some("hello"),
        ),
    );
    seat_icons::send_current(&mut world, seat);
    let expected = shown(&world, seat, "Emily", "hello", script_picture);
    assert_eq!(take(&mut world), [expected]);

    write_descript(&dir, "icon,b.ico");
    world.entity_mut(seat).insert(names("Emily2"));
    take(&mut world);
    apply(&mut world, seat, IconChange::Reset);
    seat_icons::send_current(&mut world, seat);

    let expected = shown(
        &world,
        seat,
        "Emily2",
        "areka/Emily2",
        master(&dir).join("b.ico"),
    );
    assert_eq!(take(&mut world), [expected]);
}

#[test]
fn resending_does_nothing_without_an_own_value_or_after_shutdown_started() {
    let (_tmp, dir) = ghost("icon_override_resend", "", &[]);
    let (mut world, seat) = seated("Emily", &dir);
    let (_, without_ghost) = GhostSeatIndex::allocate(&mut world, names("Teddy"));
    let gone = world.spawn_empty().id();
    world.despawn(gone);

    seat_icons::send_current(&mut world, without_ghost);
    seat_icons::send_current(&mut world, gone);
    assert!(take(&mut world).is_empty());

    seat_icons::send_current(&mut world, seat);
    assert_eq!(take(&mut world).len(), 1);

    world.insert_resource(FirstExit(ExitOrigin::Escape));
    take(&mut world);
    seat_icons::send_current(&mut world, seat);
    assert!(take(&mut world).is_empty());
}

const DISCARDED: &str = "tray_icon_script_discarded";

/// 捨てた記録がちょうど 1 件で、欄の中身が合う。
fn assert_discarded(
    events: &[CapturedEvent],
    seat: IconId,
    ghost: &str,
    reason: &str,
    (picture, text): (bool, bool),
) {
    let found = events_named(events, DISCARDED);
    let [event] = found.as_slice() else {
        panic!("{reason}: {found:?}");
    };
    assert_eq!(event.level, tracing::Level::INFO);
    assert_eq!(
        [
            event.field("seat"),
            event.field_str("ghost"),
            event.field_str("reason"),
            event.field("picture"),
            event.field("text"),
        ],
        [
            Some(seat.0.to_string().as_str()),
            Some(ghost),
            Some(reason),
            Some(picture.to_string().as_str()),
            Some(text.to_string().as_str()),
        ]
    );
}

fn icon_id(world: &World, seat: Entity) -> IconId {
    IconId(world.get::<GhostSeat>(seat).unwrap().id.get())
}

/// 絵だけ・文言だけ・両方の差し替えと、在った欄。
fn overrides() -> [(IconChange, (bool, bool)); 3] {
    [
        (set(replace("script.png"), None), (true, false)),
        (set(PictureChange::Restore, Some("hello")), (false, true)),
        (set(replace("script.png"), Some("hello")), (true, true)),
    ]
}

#[test]
fn reseating_sends_only_the_new_own_value_and_records_why() {
    let (tmp, dir) = ghost("icon_override_reseat", "icon,a.ico", &["a.ico"]);
    let moved = tmp.child("copy").join("GHOST");
    let other = tmp.child("other");
    for next in [&moved, &other] {
        std::fs::create_dir_all(master(next)).unwrap();
        write_descript(next, "icon,a.ico");
        std::fs::write(master(next).join("a.ico"), b"x").unwrap();
    }
    for (next, reason) in [
        (&dir, "ghost_reloaded"),
        (&moved, "ghost_reloaded"),
        (&other, "ghost_replaced"),
    ] {
        for (change, had) in overrides() {
            let (mut world, seat) = seated("Emily", &dir);
            apply(&mut world, seat, change);

            let ((), events) = capture(|| {
                world
                    .entity_mut(seat)
                    .insert((names("Teddy"), current(next)));
            });

            let image = master(next).join("a.ico");
            let expected = shown(&world, seat, "Teddy", "areka/Teddy", image);
            assert_eq!(take(&mut world), [expected], "{reason}");
            assert!(world.get::<SeatIcon>(seat).unwrap().script.is_empty());
            assert_discarded(&events, icon_id(&world, seat), "Emily", reason, had);
        }
    }
}

#[test]
fn closing_a_seat_records_the_lost_override_unless_shutdown_started() {
    let (_tmp, dir) = ghost("icon_override_close", "", &[]);
    for (change, had) in overrides() {
        for exiting in [false, true] {
            let (mut world, seat) = seated("Emily", &dir);
            apply(&mut world, seat, change.clone());
            if exiting {
                world.insert_resource(FirstExit(ExitOrigin::Escape));
            }
            let id = icon_id(&world, seat);
            let seat_id = world.get::<GhostSeat>(seat).unwrap().id;

            let ((), events) = capture(|| forget_seat(&mut world, seat_id));

            if exiting {
                assert!(events_named(&events, DISCARDED).is_empty(), "{events:?}");
            } else {
                assert_discarded(&events, id, "Emily", "seat_closed", had);
            }
        }
    }
}

#[test]
fn a_seat_without_an_override_records_nothing() {
    let (_tmp, dir) = ghost("icon_override_none", "", &[]);
    let (mut world, seat) = seated("Emily", &dir);
    let seat_id = world.get::<GhostSeat>(seat).unwrap().id;
    let ((), events) = capture(|| {
        world
            .entity_mut(seat)
            .insert((names("Teddy"), current(&dir)));
        forget_seat(&mut world, seat_id);
    });
    assert!(events_named(&events, DISCARDED).is_empty(), "{events:?}");
}
