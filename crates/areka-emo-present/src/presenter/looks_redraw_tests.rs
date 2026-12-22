//! 値だけが変わったとき、計画を作り直さず、同じ呼び出しの中で描き直すこと。

use super::*;
use crate::display::arm_display_fault;
use crate::presenter::test_support::{
    applies, arrangement_of, field, mount_entities, paint_screen,
};
use crate::presenter::{NativeExtent, ShownPictureChanged, VisibilityOwnership};

use bevy_ecs::prelude::{DetectChanges, Entity, On, ResMut, Resource};
use wintf::ecs::{Arrangement, Visual, VisualDrawContent, VisualGroup, VisualTransform};

/// 土台の絵。
fn body() -> PicturePath {
    path(FACE, &[ELEMENT])
}

fn turned(rotate: f32) -> Look {
    Look {
        rotate,
        ..Look::default()
    }
}

fn try_set(
    presenter: &mut EmoPresenter,
    world: &mut World,
    looks: &[(PicturePath, Look)],
) -> PresentOutcome {
    presenter.set_target_looks(world, A, &looks.iter().cloned().collect())
}

/// `GraphicsCore` を外している間に `f` を呼ぶ。
fn without_device<R>(world: &mut World, f: impl FnOnce(&mut World) -> R) -> R {
    let gfx = world.remove_resource::<GraphicsCore>().expect("実の装置");
    let r = f(world);
    world.insert_resource(gfx);
    r
}

/// 画面の節のうち、前の `clear_trackers` の後に部品を書かれたもの。
fn written(presenter: &EmoPresenter, world: &World) -> Vec<Entity> {
    let mut nodes = screen(presenter, A).nodes;
    nodes.retain(|&e| {
        let r = world.entity(e);
        r.get_ref::<Visual>().is_some_and(|c| c.is_changed())
            || r.get_ref::<VisualDrawContent>()
                .is_some_and(|c| c.is_changed())
            || r.get_ref::<VisualGroup>().is_some_and(|c| c.is_changed())
            || r.get_ref::<VisualTransform>()
                .is_some_and(|c| c.is_changed())
            || r.get_ref::<Arrangement>().is_some_and(|c| c.is_changed())
    });
    nodes
}

fn rebuilds(presenter: &EmoPresenter, target: TargetId) -> u64 {
    let t = &presenter.targets[&target];
    t.budget.cumulative().node_rebuilds
}

/// 装着して、面 1000 を部品つきで表示したところ。
fn dressed() -> (World, EmoPresenter) {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    show_dressed(&mut presenter, &mut world, A);
    (world, presenter)
}

#[derive(Resource, Default)]
struct Notices(usize);

#[test]
fn a_value_change_is_drawn_in_the_same_call_without_the_display_path() {
    let (mut world, mut presenter) = dressed();
    world.init_resource::<Notices>();
    world.add_observer(|_: On<ShownPictureChanged>, mut n: ResMut<Notices>| n.0 += 1);
    let built = rebuilds(&presenter, A);
    set(&mut presenter, &mut world, A, &[(part(), faded(0.5))]);
    assert_eq!(opacities(&presenter, A), [1.0, 0.5]);
    assert_eq!(rebuilds(&presenter, A), built + 1, "較正: 節の形が変わる値");

    let window = presenter.targets[&A].window;
    let (surface, _) = mount_entities(&presenter, A);
    presenter.take_pending_resize(A);
    let nodes = screen(&presenter, A).nodes;
    let (plan, extent) = (
        presenter.shown_plan(A).cloned(),
        world.get::<NativeExtent>(window).copied(),
    );
    let (layout, built) = (arrangement_of(&world, surface), rebuilds(&presenter, A));
    world.clear_trackers();

    let ((), events) = capture(|| {
        for opacity in [0.4, 0.3, 0.2] {
            set(&mut presenter, &mut world, A, &[(part(), faded(opacity))]);
            assert_eq!(opacities(&presenter, A), [1.0, opacity]);
        }
    });

    assert_eq!(applies(&events), (0, 0), "計画を組むのは表示の道だけ");
    assert_eq!(events.len(), 0, "{events:?}");
    assert_eq!(screen(&presenter, A).nodes, nodes, "節は作り直さない");
    assert_eq!(rebuilds(&presenter, A), built);
    assert_eq!(
        written(&presenter, &world),
        nodes[1..],
        "土台の絵の節は書かない"
    );
    assert_eq!(presenter.shown_plan(A), plan.as_ref());
    assert_eq!(world.get::<NativeExtent>(window).copied(), extent);
    assert_eq!(arrangement_of(&world, surface), layout);
    assert_eq!(presenter.take_pending_resize(A), None);
    assert_eq!(world.resource::<Notices>().0, 0);

    // 対照: 捨てた合成メモは表示の道が組み直し、知らせも出る。
    invalidate_ok(&mut presenter, &mut world, A);
    let ((), events) = capture(|| {
        set(&mut presenter, &mut world, A, &[(part(), faded(0.1))]);
    });
    assert_eq!(applies(&events), (1, 1));
    assert_eq!(world.resource::<Notices>().0, 1);
    assert_eq!(opacities(&presenter, A), [1.0, 0.1]);
    assert_eq!(presenter.shown_plan(A), plan.as_ref());
}

#[test]
fn the_same_values_write_nothing_even_after_the_plan_is_thrown_away() {
    let (mut world, mut presenter) = dressed();
    let broken = Look {
        translate: (f32::NAN, 0.0),
        ..turned(30.0)
    };
    let looks = [(body(), broken), (part(), faded(0.5))];
    set(&mut presenter, &mut world, A, &looks);
    let before = screen(&presenter, A);
    world.clear_trackers();

    set(&mut presenter, &mut world, A, &looks);
    assert_eq!(written(&presenter, &world), []);
    assert_eq!(screen(&presenter, A), before);

    // 描き直そうとすれば、装置が無いので `Err` になる。
    invalidate_ok(&mut presenter, &mut world, A);
    let outcome = without_device(&mut world, |world| try_set(&mut presenter, world, &looks));
    assert!(outcome.is_ok(), "{outcome:?}");
}

/// 有限でない値は絵を変えないが、来たその時に記録する。
#[test]
fn a_value_that_turns_non_finite_is_recorded_at_once_and_only_once() {
    let (mut world, mut presenter) = dressed();
    set(&mut presenter, &mut world, A, &[(part(), faded(0.5))]);
    let before = screen(&presenter, A);
    let broken = Look {
        rotate: f32::NAN,
        ..faded(0.5)
    };
    world.clear_trackers();
    let ((), events) = capture(|| {
        for _ in 0..3 {
            set(&mut presenter, &mut world, A, &[(part(), broken)]);
        }
    });
    let fields: Vec<String> = warnings(&events).into_iter().map(|w| w.1).collect();
    assert_eq!(fields, ["Rotate"]);
    assert_eq!(screen(&presenter, A), before);
    assert_eq!(written(&presenter, &world), []);
}

#[test]
fn only_the_last_picture_and_values_of_a_frame_remain() {
    let (mut world, mut presenter) = dressed();
    let other = path(OTHER, &[ELEMENT]);
    set(&mut presenter, &mut world, A, &[(body(), faded(0.5))]);

    show_ok(&mut presenter, &mut world, A, OTHER);
    assert_eq!(opacities(&presenter, A), [1.0, 1.0], "前の面の値は移らない");
    for opacity in [0.75, 0.25] {
        let looks = [(body(), faded(0.5)), (other.clone(), faded(opacity))];
        set(&mut presenter, &mut world, A, &looks);
    }
    assert_eq!(opacities(&presenter, A), [0.25, 1.0]);

    // 同じフレームに戻れば、描かれていなかった絵の値も初めから効く。
    show_dressed(&mut presenter, &mut world, A);
    assert_eq!(opacities(&presenter, A), [0.5, 1.0]);
    set(&mut presenter, &mut world, A, &[(part(), faded(0.25))]);
    assert_eq!(opacities(&presenter, A), [1.0, 0.25]);
}

#[test]
fn removing_or_neutral_values_bring_back_the_plain_items_at_once() {
    let (mut world, mut presenter) = dressed();
    let plain = screen(&presenter, A).items;
    let valued = [(body(), turned(30.0)), (part(), faded(0.5))];
    let neutral = [(body(), Look::default()), (part(), Look::default())];
    for back in [&neutral[..], &[]] {
        set(&mut presenter, &mut world, A, &valued);
        assert_ne!(screen(&presenter, A).items, plain);
        set(&mut presenter, &mut world, A, back);
        assert_eq!(screen(&presenter, A).items, plain);
    }
}

#[test]
fn values_refused_without_a_device_are_drawn_by_the_same_values_later() {
    let (mut world, mut presenter) = dressed();
    let old = [(part(), turned(10.0))];
    let new = [(part(), turned(30.0))];
    let plain = screen(&presenter, A).items;
    set(&mut presenter, &mut world, A, &old);
    let before = screen(&presenter, A);

    without_device(&mut world, |world| {
        let (outcomes, events) =
            capture(|| [0, 1].map(|_| try_set(&mut presenter, world, &new).is_err()));
        assert_eq!(outcomes, [true, true]);
        let levels: Vec<Level> = events.iter().map(|e| e.level).collect();
        assert_eq!(levels, [Level::ERROR, Level::DEBUG], "{events:?}");
        // 画面に出ている値へ戻すだけなら、装置は要らない。
        assert!(try_set(&mut presenter, world, &old).is_ok());
        assert!(try_set(&mut presenter, world, &new).is_err());
    });
    assert_eq!(screen(&presenter, A), before);

    set(&mut presenter, &mut world, A, &new);
    let after = screen(&presenter, A);
    assert_ne!(after.items, before.items);

    // 映せた後の失敗は、新しい続きとして `error!` から始まる。
    let (outcome, events) =
        capture(|| without_device(&mut world, |world| try_set(&mut presenter, world, &old)));
    assert!(outcome.is_err());
    assert_eq!(events[0].level, Level::ERROR, "{events:?}");
    assert_eq!(screen(&presenter, A), after);

    // 値を外すだけなら、控えてある葉で映せる。
    let outcome = without_device(&mut world, |world| try_set(&mut presenter, world, &[]));
    assert!(outcome.is_ok(), "{outcome:?}");
    assert_eq!(screen(&presenter, A).items, plain);
}

#[test]
fn a_leaf_that_cannot_be_recorded_keeps_the_screen_until_the_same_values_come_again() {
    let (mut world, mut presenter) = dressed();
    let before = screen(&presenter, A);
    let looks = [(part(), turned(30.0))];
    {
        let _armed = arm_display_fault(DisplayFault::CreateCommandList);
        let outcome = try_set(&mut presenter, &mut world, &looks);
        assert!(
            matches!(outcome, Err(PresentError::Device { .. })),
            "{outcome:?}"
        );
    }
    assert_eq!(screen(&presenter, A), before);
    set(&mut presenter, &mut world, A, &looks);
    assert_ne!(screen(&presenter, A).items, before.items);
}

/// 値を映せなかった表示の指令の後でも、同じ値で描き直す。
#[test]
fn values_refused_by_a_failed_show_are_drawn_by_the_same_values_later() {
    let (mut world, mut presenter) = dressed();
    let looks = [(part(), turned(30.0))];
    without_device(&mut world, |world| {
        assert!(try_set(&mut presenter, world, &looks).is_err());
    });
    assert!(show_without_device(&mut presenter, &mut world).is_err());
    let before = screen(&presenter, A).items;
    set(&mut presenter, &mut world, A, &looks);
    assert_ne!(screen(&presenter, A).items, before);
}

#[test]
fn an_unseen_target_only_keeps_the_values() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    presenter
        .set_visibility_ownership(A, VisibilityOwnership::External)
        .expect("装着済み");
    let keep = |presenter: &mut EmoPresenter, world: &mut World, opacity: f32| {
        // 描こうとすれば、装置が無いので `Err` になる。
        let looks = [(part(), faded(opacity))];
        let outcome = without_device(world, |world| try_set(presenter, world, &looks));
        assert!(outcome.is_ok(), "{outcome:?}");
        assert_ne!(presenter.target_visible(A), Some(true));
    };
    keep(&mut presenter, &mut world, 0.75);
    show_dressed(&mut presenter, &mut world, A);
    assert_eq!(opacities(&presenter, A), [1.0, 0.75]);

    // 確立したがまだ出していない。
    keep(&mut presenter, &mut world, 0.5);
    assert_eq!(opacities(&presenter, A), [1.0, 0.75]);
    presenter.show_target(&mut world, A).expect("確立済み");
    assert_eq!(opacities(&presenter, A), [1.0, 0.5]);

    hide_ok(&mut presenter, &mut world, A);
    keep(&mut presenter, &mut world, 0.25);
    assert_eq!(opacities(&presenter, A), [1.0, 0.5]);
    presenter.show_target(&mut world, A).expect("確立済み");
    assert_eq!(opacities(&presenter, A), [1.0, 0.25]);

    // 表示の道が映した値も「前と同じ」に数える。
    let shown = [(part(), faded(0.25))];
    let outcome = without_device(&mut world, |world| try_set(&mut presenter, world, &shown));
    assert!(outcome.is_ok(), "{outcome:?}");
}

#[test]
fn a_picture_without_values_costs_what_it_did_before() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A, B]);
    let cost = |presenter: &EmoPresenter, world: &World, target| {
        let nodes = screen(presenter, target).nodes;
        let layers = nodes.iter().filter(|&&e| {
            world.get::<VisualGroup>(e).is_some() || world.get::<VisualTransform>(e).is_some()
        });
        (nodes.len(), layers.count(), rebuilds(presenter, target))
    };
    let frame = |presenter: &mut EmoPresenter, world: &mut World| {
        set(presenter, world, A, &[]);
        assert_eq!(cost(presenter, world, A), cost(presenter, world, B));
    };
    for _ in 0..2 {
        for target in [A, B] {
            show_dressed(&mut presenter, &mut world, target);
        }
        frame(&mut presenter, &mut world);
        for target in [A, B] {
            show_ok(&mut presenter, &mut world, target, OTHER);
        }
        frame(&mut presenter, &mut world);
    }
    assert_eq!(cost(&presenter, &world, B).1, 0);

    // 値を外した後の節と層も、値の無い対象と同じ。
    set(
        &mut presenter,
        &mut world,
        A,
        &[(path(OTHER, &[ELEMENT]), turned(30.0))],
    );
    let (_, layers, _) = cost(&presenter, &world, A);
    assert!(layers > 0, "較正: 値は層を足す");
    set(&mut presenter, &mut world, A, &[]);
    let (a, b) = (cost(&presenter, &world, A), cost(&presenter, &world, B));
    assert_eq!((a.0, a.1), (b.0, b.1));
}

/// 部品が動いたら、面の絵のまとめが前と後に覆った範囲だけを描き直す。左と上の空いた所は触らない。
#[test]
fn a_picture_without_values_redraws_only_the_range_that_changed() {
    let mut world = make_world_with_gpu();
    let (emo_world, atlas) = bake_world(
        shell_of(vec![
            surface(FACE, vec![elem("corner.png", 28, 16)]),
            surface(PART, vec![elem("part.png", 0, 0)]),
        ]),
        vec![
            ("corner.png", 4, 4, solid(4, 4, [200, 0, 0])),
            ("part.png", 3, 2, solid(3, 2, [90, 90, 90])),
        ],
    );
    let window = spawn_window_with_dpi(&mut world, 96);
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(A, window, emo_world, atlas, 96);
    let mut frame = |x: i64, y: i64, looks: &[(PicturePath, Look)]| {
        set(&mut presenter, &mut world, A, looks);
        let binds = BindSet::default();
        let pattern = pattern_overlay_at(MOTION, PART, x, y);
        show_with_ok(&mut presenter, &mut world, A, FACE, binds, pattern);
        let ((), events) = capture(|| paint_screen(&mut world));
        let mut rows = events.iter().filter(|e| {
            e.message() == "[render_surface] damage" && e.field("entity") == Some("emo-surface")
        });
        let row = rows.next().expect("描画面の記録が出る");
        assert!(rows.next().is_none(), "{events:?}");
        ["area", "present_area", "items_redrawn"].map(|name| field(row, name))
    };
    let first = frame(20, 10, &[]);
    assert_eq!(first, ["640", "640", "2"], "初めは 32×20 の全面");
    // まとめは、隅の絵 (28, 16)〜(32, 20) と 3×2 の部品を囲む: 前は (20, 10) から、後は (23, 12) から。
    // 前後を囲む (20, 10)〜(32, 20) に補間のにじみの余白 2 を足し、面で切った (18, 8)〜(32, 20)。
    assert_eq!(frame(23, 12, &[]), ["168", "168", "2"]);

    // 対照: 値で回した部品は、同じ動きでも範囲が違う。
    let placed = PathStep::Surface { id: PART, nth: 0 };
    let moving = path(FACE, &[PathStep::Animation(MOTION), placed, ELEMENT]);
    let looks = [(moving, turned(30.0))];
    frame(20, 10, &looks);
    assert_ne!(frame(23, 12, &looks)[0], "168");
}
