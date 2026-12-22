//! 後から当てる値が、表示の指令の道で、置いた対象の絵にだけ効くこと。

use super::super::test_support::{
    CapturedEvent, INFO_LINE_MESSAGE, Screen, bake_world, bind_overlay_surface, capture, elem,
    hide_ok, invalidate_ok, make_world_with_gpu, on_screen, pattern_overlay_at, shell_of, show_ok,
    show_with, show_with_armed_fault, show_with_ok, solid, spawn_window_with_dpi, surface,
};
use super::super::{BindSet, GraphicsCore, PatternState, PresentCommand};
use super::*;
use crate::display::{DisplayFault, arm_display_fault};

use areka_emo_compose::{EmoWorld, Look, PathStep, PlanItem};
use tracing::Level;

#[path = "looks_redraw_tests.rs"]
mod redraw;

#[path = "looks_snapshot_tests.rs"]
mod snapshot;

const A: TargetId = TargetId(0);
const B: TargetId = TargetId(1);
const FACE: u32 = 1000;
const OTHER: u32 = 3000;
const PART: u32 = 5000;
/// 面 1000 に部品（面 5000）を置く着せ替え。
const DRESS: u32 = 2000;
/// 部品を着せ替えの上に重ねるコマのアニメーション。
const MOTION: u32 = 7;

const ELEMENT: PathStep = PathStep::Element { number: 0, nth: 0 };

/// 面 1000: 8×6 の絵 ＋ 着せ替えの部品（3×2 を (2, 1)）。面 3000: 8×6 の絵の上に 4×4 の絵。
fn assets() -> (EmoWorld, AtlasTable) {
    let above = areka_parsers::shell::Element {
        layer: 1,
        ..elem("top.png", 1, 1)
    };
    bake_world(
        shell_of(vec![
            bind_overlay_surface(2, 1),
            surface(OTHER, vec![elem("q.png", 0, 0), above]),
            surface(PART, vec![elem("part.png", 0, 0)]),
        ]),
        vec![
            ("p.png", 8, 6, solid(8, 6, [200, 0, 0])),
            ("q.png", 8, 6, solid(8, 6, [0, 200, 0])),
            ("top.png", 4, 4, solid(4, 4, [0, 0, 200])),
            ("part.png", 3, 2, solid(3, 2, [90, 90, 90])),
        ],
    )
}

fn attached(world: &mut World, targets: &[TargetId]) -> EmoPresenter {
    let mut presenter = EmoPresenter::new();
    for &target in targets {
        let window = spawn_window_with_dpi(world, 96);
        let (emo_world, atlas) = assets();
        presenter.attach_target(target, window, emo_world, atlas, 96);
    }
    presenter
}

fn path(root: u32, steps: &[PathStep]) -> PicturePath {
    PicturePath {
        root,
        steps: steps.to_vec(),
    }
}

/// 着せ替えが面 1000 に置いた部品の絵。
fn part() -> PicturePath {
    let placed = PathStep::Surface { id: PART, nth: 0 };
    path(FACE, &[PathStep::Animation(DRESS), placed, ELEMENT])
}

fn faded(opacity: f32) -> Look {
    Look {
        opacity,
        ..Look::default()
    }
}

fn set(
    presenter: &mut EmoPresenter,
    world: &mut World,
    target: TargetId,
    looks: &[(PicturePath, Look)],
) {
    let looks = looks.iter().cloned().collect();
    presenter
        .set_target_looks(world, target, &looks)
        .expect("装着済み");
}

/// 面 1000 を、着せ替えの部品つきで表示する。
fn show_dressed(presenter: &mut EmoPresenter, world: &mut World, target: TargetId) {
    let binds = BindSet::from_ids([DRESS]);
    show_with_ok(
        presenter,
        world,
        target,
        FACE,
        binds,
        PatternState::default(),
    );
}

fn screen(presenter: &EmoPresenter, target: TargetId) -> Screen {
    on_screen(presenter, target).expect("表示が成立している")
}

/// 画面の絵の不透明度（下から）。値が項に載ったかを、ほかの値を足さずに読む。
fn opacities(presenter: &EmoPresenter, target: TargetId) -> Vec<f32> {
    let items = screen(presenter, target).items;
    items
        .iter()
        .map(|item| match item {
            PlanItem::Image { opacity, .. } => *opacity,
            other => panic!("絵でない項: {other:?}"),
        })
        .collect()
}

#[test]
fn values_put_before_the_first_show_are_on_the_first_picture_of_their_own_target() {
    let mut world = make_world_with_gpu();
    let plain = TargetId(2);
    let mut presenter = attached(&mut world, &[A, B, plain]);
    let body = path(FACE, &[ELEMENT]);
    set(&mut presenter, &mut world, A, &[(body.clone(), faded(0.5))]);
    set(
        &mut presenter,
        &mut world,
        B,
        &[(body, faded(0.25)), (part(), faded(0.75))],
    );

    for target in [A, B, plain] {
        show_dressed(&mut presenter, &mut world, target);
    }

    assert_eq!(opacities(&presenter, A), [0.5, 1.0]);
    assert_eq!(opacities(&presenter, B), [0.25, 0.75]);
    assert_eq!(opacities(&presenter, plain), [1.0, 1.0]);
}

#[test]
fn a_value_stays_with_its_picture_across_surfaces_dress_and_frames() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    let looks = [(part(), faded(0.5)), (path(OTHER, &[ELEMENT]), faded(0.25))];
    set(&mut presenter, &mut world, A, &looks);
    show_dressed(&mut presenter, &mut world, A);
    assert_eq!(opacities(&presenter, A), [1.0, 0.5]);

    // 2 つ目の絵は部品と同じ並びの位置に来るが、別の絵。
    show_ok(&mut presenter, &mut world, A, OTHER);
    assert_eq!(opacities(&presenter, A), [0.25, 1.0]);

    // 部品を着せない面 1000 で、コマが同じ部品の面を同じ位置へ描く。
    let frame = pattern_overlay_at(MOTION, PART, 2, 1);
    show_with_ok(
        &mut presenter,
        &mut world,
        A,
        FACE,
        BindSet::default(),
        frame.clone(),
    );
    assert_eq!(opacities(&presenter, A), [1.0, 1.0]);

    show_with_ok(
        &mut presenter,
        &mut world,
        A,
        FACE,
        BindSet::from_ids([DRESS]),
        frame,
    );
    assert_eq!(
        opacities(&presenter, A),
        [1.0, 1.0, 0.5],
        "コマの絵は部品の下"
    );

    // 合成メモに当たる再表示でも、戻った初めの写しから効く。
    show_dressed(&mut presenter, &mut world, A);
    assert_eq!(opacities(&presenter, A), [1.0, 0.5]);
}

#[test]
fn hiding_keeps_the_values() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    set(&mut presenter, &mut world, A, &[(part(), faded(0.5))]);
    show_dressed(&mut presenter, &mut world, A);
    hide_ok(&mut presenter, &mut world, A);
    show_ok(&mut presenter, &mut world, A, OTHER);
    show_dressed(&mut presenter, &mut world, A);
    assert_eq!(opacities(&presenter, A), [1.0, 0.5]);
}

#[test]
fn a_removed_value_leaves_the_items_of_a_picture_never_given_one() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    show_dressed(&mut presenter, &mut world, A);
    let plain = screen(&presenter, A).items;

    let moved = Look {
        translate: (3.0, 0.0),
        rotate: 30.0,
        ..faded(0.5)
    };
    let body = path(FACE, &[ELEMENT]);
    let both = [(body.clone(), moved), (part(), moved)];
    set(&mut presenter, &mut world, A, &both);
    show_dressed(&mut presenter, &mut world, A);
    let valued = screen(&presenter, A).items;
    assert!(valued[0] != plain[0] && valued[1] != plain[1], "{valued:?}");

    set(&mut presenter, &mut world, A, &both[..1]);
    show_dressed(&mut presenter, &mut world, A);
    let one = screen(&presenter, A).items;
    assert_eq!((&one[0], &one[1]), (&valued[0], &plain[1]));

    set(&mut presenter, &mut world, A, &[]);
    show_dressed(&mut presenter, &mut world, A);
    assert_eq!(screen(&presenter, A).items, plain);
}

fn replace(presenter: &mut EmoPresenter, world: &mut World, target: TargetId) {
    let (emo_world, atlas) = assets();
    presenter.apply(
        world,
        PresentCommand::ReplaceTarget {
            target,
            emo_world: Box::new(emo_world),
            atlas,
            author_dpi: 96,
            show: Some((FACE, BindSet::from_ids([DRESS]))),
            reply: None,
        },
    );
}

#[test]
fn replacing_the_shell_drops_the_values_of_that_target_only() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A, B]);
    for target in [A, B] {
        set(&mut presenter, &mut world, target, &[(part(), faded(0.5))]);
        show_dressed(&mut presenter, &mut world, target);
    }
    replace(&mut presenter, &mut world, A);
    show_dressed(&mut presenter, &mut world, B);
    assert_eq!(opacities(&presenter, A), [1.0, 1.0]);
    assert_eq!(opacities(&presenter, B), [1.0, 0.5]);
}

#[test]
fn an_unattached_target_is_an_error_with_a_record() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    let (outcome, events) =
        capture(|| presenter.set_target_looks(&mut world, B, &Looks::default()));
    assert!(matches!(outcome, Err(PresentError::TargetNotAttached(t)) if t == B));
    let errors = events.iter().filter(|e| e.level == Level::ERROR);
    assert_eq!(errors.count(), 1, "{events:?}");
}

/// 本クレートの `warn!` の、対象・値の名前（無ければ空）と文言。
fn warnings(events: &[CapturedEvent]) -> Vec<(String, String, String)> {
    let text = |e: &CapturedEvent, name: &str| e.field(name).unwrap_or_default().to_string();
    events
        .iter()
        .filter(|e| e.level == Level::WARN && e.target.starts_with("areka_emo_present"))
        .map(|e| {
            let picture = format!("{} {}", text(e, "target_id"), text(e, "path"));
            (picture, text(e, "field"), e.message().to_string())
        })
        .collect()
}

#[test]
fn a_value_that_cannot_be_used_is_recorded_once_per_picture_and_name() {
    let broken = Look {
        rotate: f32::NAN,
        opacity: f32::INFINITY,
        translate: (3.0, 0.0),
        ..Look::default()
    };
    let flat = Look {
        skew: (90.0, 0.0),
        ..Look::default()
    };
    let body = path(FACE, &[ELEMENT]);
    let looks = [(body.clone(), broken), (part(), flat)];
    let name = |target: TargetId, path: &PicturePath| format!("{target:?} {path:?}");
    let expected = |target| {
        let not_finite = "後から当てる値に有限でない数が在る（その値だけ当てない）";
        let collapsed = "後から当てる値で絵が線につぶれた（透明な絵として扱う）";
        vec![
            (name(target, &body), "Rotate".into(), not_finite.into()),
            (name(target, &body), "Opacity".into(), not_finite.into()),
            (name(target, &part()), String::new(), collapsed.into()),
        ]
    };

    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A, B]);
    set(&mut presenter, &mut world, A, &looks);
    let ((), first) = capture(|| show_dressed(&mut presenter, &mut world, A));
    assert_eq!(warnings(&first), expected(A));
    // 有限な値は当たり、つぶれた絵は透明な絵として残る。
    let items = screen(&presenter, A).items;
    assert!(
        matches!(&items[0], PlanItem::Image { transform, opacity: 1.0, .. } if transform.turn.is_some()),
        "{items:?}"
    );
    assert_eq!(opacities(&presenter, A), [1.0, 0.0]);

    // 再表示・面の行き来・隠す・外して当て直す、のどれでももう出ない。
    let ((), again) = capture(|| {
        show_dressed(&mut presenter, &mut world, A);
        show_ok(&mut presenter, &mut world, A, OTHER);
        hide_ok(&mut presenter, &mut world, A);
        show_dressed(&mut presenter, &mut world, A);
        set(&mut presenter, &mut world, A, &[]);
        show_dressed(&mut presenter, &mut world, A);
        set(&mut presenter, &mut world, A, &looks);
        show_dressed(&mut presenter, &mut world, A);
    });
    let shows = again.iter().filter(|e| e.message() == INFO_LINE_MESSAGE);
    assert_eq!(shows.count(), 5, "対照: 表示の行は出ている");
    assert_eq!(warnings(&again), []);

    // 別の対象と、差し替えて作り直した対象は、初めから数える。
    set(&mut presenter, &mut world, B, &looks);
    let ((), other) = capture(|| show_dressed(&mut presenter, &mut world, B));
    assert_eq!(warnings(&other), expected(B));
    replace(&mut presenter, &mut world, A);
    let ((), renewed) = capture(|| {
        set(&mut presenter, &mut world, A, &looks);
        show_dressed(&mut presenter, &mut world, A);
    });
    assert_eq!(warnings(&renewed), expected(A));
}

/// `GraphicsCore` を外している間だけ、面 1000 を表示する。
fn show_without_device(presenter: &mut EmoPresenter, world: &mut World) -> PresentOutcome {
    let gfx = world.remove_resource::<GraphicsCore>().expect("実の装置");
    let binds = BindSet::from_ids([DRESS]);
    let outcome = show_with(presenter, world, A, FACE, binds, PatternState::default());
    world.insert_resource(gfx);
    outcome
}

#[test]
fn without_a_device_only_a_picture_without_values_is_shown_again() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    show_dressed(&mut presenter, &mut world, A);
    let before = screen(&presenter, A);
    assert!(show_without_device(&mut presenter, &mut world).is_ok());

    let turned = Look {
        rotate: 30.0,
        ..Look::default()
    };
    set(&mut presenter, &mut world, A, &[(part(), turned)]);
    let valued = screen(&presenter, A);
    assert_ne!(valued.items, before.items);
    let outcome = show_without_device(&mut presenter, &mut world);
    assert!(
        matches!(outcome, Err(PresentError::Device { .. })),
        "{outcome:?}"
    );
    assert_eq!(screen(&presenter, A), valued);
}

/// 値つきで組んだ計画は、値の無い葉をまだ記録していないことがある。
#[test]
fn a_leaf_that_fails_after_the_values_are_removed_leaves_the_screen_as_it_was() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    let turned = Look {
        rotate: 30.0,
        ..Look::default()
    };
    set(&mut presenter, &mut world, A, &[(part(), turned)]);
    show_dressed(&mut presenter, &mut world, A);
    let before = screen(&presenter, A);

    let gfx = world.remove_resource::<GraphicsCore>().expect("実の装置");
    let removed = {
        let _armed = arm_display_fault(DisplayFault::CreateCommandList);
        presenter.set_target_looks(&mut world, A, &Looks::new())
    };
    let shown = show_with_armed_fault(
        &mut presenter,
        &mut world,
        A,
        FACE,
        BindSet::from_ids([DRESS]),
        PatternState::default(),
        DisplayFault::CreateCommandList,
    );
    world.insert_resource(gfx);
    for outcome in [removed, shown] {
        assert!(
            matches!(outcome, Err(PresentError::Device { .. })),
            "{outcome:?}"
        );
    }
    assert_eq!(screen(&presenter, A), before);

    show_dressed(&mut presenter, &mut world, A);
    assert_eq!(opacities(&presenter, A), [1.0, 1.0]);
}

#[test]
fn the_shown_plan_and_the_sizes_are_those_before_the_values() {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    let whole = path(FACE, &[]);
    assert!(presenter.shown_plan(B).is_none());
    assert_eq!(presenter.picture_size(B, &whole), None);
    assert!(presenter.shown_plan(A).is_none(), "まだ表示していない");

    show_dressed(&mut presenter, &mut world, A);
    let plain = presenter.shown_plan(A).expect("表示中").clone();
    let grown = Look {
        scale: (2.0, 2.0),
        ..Look::default()
    };
    set(&mut presenter, &mut world, A, &[(part(), grown)]);
    show_dressed(&mut presenter, &mut world, A);
    assert_ne!(
        screen(&presenter, A).items,
        plain.items,
        "較正: 値は効いている"
    );
    assert_eq!(presenter.shown_plan(A), Some(&plain));
    assert_eq!(presenter.picture_size(A, &part()), Some((3, 2)));
    assert_eq!(presenter.picture_size(A, &whole), Some((8, 6)));

    show_ok(&mut presenter, &mut world, A, OTHER);
    assert_eq!(presenter.picture_size(A, &part()), None);
    let above = path(OTHER, &[PathStep::Element { number: 1, nth: 0 }]);
    assert_eq!(presenter.picture_size(A, &above), Some((4, 4)));

    invalidate_ok(&mut presenter, &mut world, A);
    assert!(presenter.shown_plan(A).is_none());
    show_ok(&mut presenter, &mut world, A, OTHER);
    assert!(presenter.shown_plan(A).is_some());
    hide_ok(&mut presenter, &mut world, A);
    assert!(presenter.shown_plan(A).is_none(), "隠した絵は描いていない");
}
