//! 貸した姿が今の表示と同じで、番号が表示の替わりでだけ進むこと。

use super::super::test_support::{
    bake_world, bind_overlay_surface, elem, hide_ok, invalidate_ok, make_world_with_gpu,
    pattern_overlay_at, shell_of, show_ok, show_with, show_with_armed_fault, show_with_ok, solid,
    spawn_window_with_dpi, surface,
};
use super::super::{BindSet, PatternState, PresentCommand, VisibilityOwnership, World};
use super::*;
use crate::display::DisplayFault;

const A: TargetId = TargetId(0);
const FACE: u32 = 1000;
const OTHER: u32 = 3000;
const PART: u32 = 5000;
/// 描く物の無い面。
const EMPTY: u32 = 7000;
/// 載っていない面。
const MISSING: u32 = 9999;
/// 面 1000 に部品（面 5000）を置く着せ替え。
const DRESS: u32 = 2000;

fn assets() -> (EmoWorld, AtlasTable) {
    bake_world(
        shell_of(vec![
            bind_overlay_surface(2, 1),
            surface(OTHER, vec![elem("q.png", 0, 0)]),
            surface(PART, vec![elem("part.png", 0, 0)]),
            surface(EMPTY, Vec::new()),
        ]),
        vec![
            ("p.png", 8, 6, solid(8, 6, [200, 0, 0])),
            ("q.png", 8, 6, solid(8, 6, [0, 200, 0])),
            ("part.png", 3, 2, solid(3, 2, [90, 90, 90])),
        ],
    )
}

fn attached(author_dpi: u16) -> (World, EmoPresenter, Entity) {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (emo_world, atlas) = assets();
    presenter.attach_target(A, window, emo_world, atlas, author_dpi);
    (world, presenter, window)
}

fn subject(presenter: &EmoPresenter) -> MotionSubject<'_> {
    presenter.motion_subject(A).expect("装着済み")
}

fn serial(presenter: &EmoPresenter) -> u64 {
    subject(presenter).shown_serial
}

fn replace(
    presenter: &mut EmoPresenter,
    world: &mut World,
    author_dpi: u16,
    show: Option<(u32, BindSet)>,
) {
    let (emo_world, atlas) = assets();
    let command = PresentCommand::ReplaceTarget {
        target: A,
        emo_world: Box::new(emo_world),
        atlas,
        author_dpi,
        show,
        reply: None,
    };
    presenter.apply(world, command);
}

#[test]
fn the_subject_is_what_the_target_shows_now() {
    let (mut world, mut presenter, window) = attached(192);
    assert!(presenter.motion_subject(TargetId(9)).is_none());

    let before = subject(&presenter);
    assert!(!before.shown && before.plan.is_none());
    assert_eq!((before.surface, before.shown_serial), (None, 0));
    assert_eq!((before.window, before.author_dpi), (window, 192));

    show_ok(&mut presenter, &mut world, A, FACE);
    let t = &presenter.targets[&A];
    let now = subject(&presenter);
    assert!(std::ptr::eq(now.world, &t.emo_world) && std::ptr::eq(now.atlas, &t.atlas));
    assert!(now.shown && now.plan.is_some());
    assert_eq!(now.plan, presenter.shown_plan(A));
    assert_eq!(now.surface, Some(FACE));

    // 合成メモを捨てると計画は無いが、面は出たまま。
    invalidate_ok(&mut presenter, &mut world, A);
    let kept = subject(&presenter);
    assert!(kept.shown && kept.plan.is_none());
    assert_eq!(kept.surface, Some(FACE));
}

#[test]
fn a_hidden_surface_is_not_shown() {
    for empty in [false, true] {
        let (mut world, mut presenter, _) = attached(96);
        show_ok(&mut presenter, &mut world, A, FACE);
        if empty {
            show_ok(&mut presenter, &mut world, A, EMPTY);
        } else {
            hide_ok(&mut presenter, &mut world, A);
        }
        let gone = subject(&presenter);
        assert!(!gone.shown && gone.plan.is_none(), "empty={empty}");
        assert_eq!(gone.surface, None, "empty={empty}");
    }
}

#[test]
fn an_externally_owned_target_is_shown_only_after_it_is_revealed() {
    let (mut world, mut presenter, _) = attached(96);
    presenter
        .set_visibility_ownership(A, VisibilityOwnership::External)
        .expect("装着済み");
    show_ok(&mut presenter, &mut world, A, FACE);
    assert!(!subject(&presenter).shown);
    let before = serial(&presenter);
    presenter.show_target(&mut world, A).expect("確立済み");
    assert!(subject(&presenter).shown);
    assert_eq!(serial(&presenter), before);
}

#[test]
fn the_number_advances_only_when_the_surface_dressing_or_frame_differs() {
    let (mut world, mut presenter, _) = attached(96);
    let bare = BindSet::default;
    let dressed = || BindSet::from_ids([DRESS]);
    let still = PatternState::default;
    let frame = || pattern_overlay_at(7, PART, 1, 1);
    let shows = [
        ("初めの表示", FACE, bare(), still(), 1),
        ("同じ表示", FACE, bare(), still(), 1),
        ("着せ替え", FACE, dressed(), still(), 2),
        ("コマ", FACE, dressed(), frame(), 3),
        ("同じコマ", FACE, dressed(), frame(), 3),
        ("面", OTHER, dressed(), frame(), 4),
        ("前に見せた表示へ戻る", FACE, bare(), still(), 5),
    ];
    for (what, id, binds, pattern, expected) in shows {
        show_with_ok(&mut presenter, &mut world, A, id, binds, pattern);
        assert_eq!(serial(&presenter), expected, "{what}");
    }

    invalidate_ok(&mut presenter, &mut world, A);
    show_ok(&mut presenter, &mut world, A, FACE);
    assert_eq!(serial(&presenter), 5, "合成メモを捨てた後の同じ表示");
    hide_ok(&mut presenter, &mut world, A);
    show_ok(&mut presenter, &mut world, A, FACE);
    assert_eq!(serial(&presenter), 5, "消した後の同じ表示");
}

#[test]
fn a_failed_show_does_not_advance_the_number() {
    let (mut world, mut presenter, _) = attached(96);
    show_ok(&mut presenter, &mut world, A, FACE);
    let (bare, still) = (BindSet::default, PatternState::default);
    let outcome = show_with(&mut presenter, &mut world, A, MISSING, bare(), still());
    assert!(outcome.is_err(), "較正: 合成の失敗");
    assert_eq!(serial(&presenter), 1);

    let fault = DisplayFault::CreateCommandList;
    let outcome =
        show_with_armed_fault(&mut presenter, &mut world, A, OTHER, bare(), still(), fault);
    assert!(outcome.is_err(), "較正: 装置の失敗");
    let kept = subject(&presenter);
    assert_eq!((kept.surface, kept.shown_serial), (Some(FACE), 1));

    show_ok(&mut presenter, &mut world, A, OTHER);
    assert_eq!(serial(&presenter), 2, "同じ指令が成り立てば進む");
}

#[test]
fn a_replaced_target_never_returns_to_a_number_seen_before() {
    let same = || Some((FACE, BindSet::default()));
    let missing = || Some((MISSING, BindSet::default()));
    let (mut world, mut presenter, window) = attached(96);
    show_ok(&mut presenter, &mut world, A, FACE);
    show_ok(&mut presenter, &mut world, A, OTHER);
    show_ok(&mut presenter, &mut world, A, FACE);

    let shows = [
        ("同じ面", same(), true),
        ("面なし", None, false),
        ("無い面", missing(), false),
    ];
    for (what, show, shown) in shows {
        let before = serial(&presenter);
        replace(&mut presenter, &mut world, 192, show);
        let after = subject(&presenter);
        assert!(after.shown_serial > before, "{what}");
        assert_eq!(
            (after.shown, after.plan.is_some()),
            (shown, shown),
            "{what}"
        );
        assert_eq!((after.window, after.author_dpi), (window, 192), "{what}");
    }

    let before = serial(&presenter);
    show_ok(&mut presenter, &mut world, A, FACE);
    assert!(serial(&presenter) > before, "差し替えの後の初めの表示");
}
