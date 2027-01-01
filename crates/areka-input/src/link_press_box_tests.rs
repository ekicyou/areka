//! 箱のリンクの右の押下と離しのテスト。

use std::rc::Rc;
use std::sync::Arc;

use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_emo_text::scroll_marker::{ScrollChange, ScrollDir};
use areka_kanade::{ClickButton, KanadeMsg, MouseEventKind};
use areka_runtime::hold;
use areka_runtime::user_break_cue::NoUserBreakSignal;
use bevy_ecs::schedule::Schedules;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand};
use wintf::ecs::pointer::{ButtonReleased, DoubleClick, Phase};
use wintf::ecs::world::{
    EcsWorld, FrameCount, PostLayout, PreRenderSurface, RenderSurface, tick_waker,
};
use wintf::ecs::{FrameTime, Point, SurfaceCreationStats};

use super::*;
use crate::balloon::test_support::capture_logs;
use crate::click::on_char_pointer_released;
use crate::on_char_pointer_pressed;
use crate::pointer_test_support::take_pending;
use crate::shell_box::box_under_point;
use crate::shell_box_handler::box_place;
use crate::shell_box_handler::margin_tests::{Stage, cue, stage};
use crate::user_break::drain_no_user_break_signals;

/// 箱 r の中の、字の無い所。
const NO_LINK: (i32, i32) = (190, 90);
const OUTSIDE_THE_BOXES: (i32, i32) = (100, 30);

/// 箱 r に、アンカー・題が空白だけの選択肢・選択肢を 1 字ずつ並べて出している、シェルの窓。
fn rig() -> Stage {
    let mut s = stage(None);
    apply(
        &s,
        [
            CueCommand::BalloonSurface { key: "r".into() },
            CueCommand::Clear,
            anchor_begin(),
            CueCommand::Text("あ".into()),
            CueCommand::AnchorEnd,
            choice("OnBlank", "\u{3000}"),
            choice("OnYes", "い"),
        ],
    );
    s.frame(20_000);
    s
}

fn apply(s: &Stage, commands: impl IntoIterator<Item = CueCommand>) {
    let mut rt = s.f.runtime.borrow_mut();
    for command in commands {
        rt.apply_cue(&cue(command));
    }
}

fn anchor_begin() -> CueCommand {
    CueCommand::AnchorBegin {
        id: "x".into(),
        references: Vec::new(),
    }
}

fn choice(id: &str, text: &str) -> CueCommand {
    CueCommand::Choice {
        id: id.into(),
        text: text.into(),
        references: Vec::new(),
    }
}

fn point_of(s: &Stage, id: &str) -> (i32, i32) {
    let rows = s.rows(&s.r);
    let row = rows.iter().find(|r| r.id == id).expect("当たりの行が在る");
    crate::balloon::test_support::row_center(row)
}

fn press(s: &mut Stage, state: PointerState) -> bool {
    let (world, window) = (&mut s.f.world, s.f.entity);
    on_char_pointer_pressed(world, window, window, &Phase::Bubble(state))
}

fn right((x, y): (i32, i32), double_click: DoubleClick) -> PointerState {
    PointerState {
        client_point: Point { x, y },
        right_down: true,
        double_click,
        ..Default::default()
    }
}

/// 本番と同じく、クリックの受け手の後に控えを取り出す。
fn release_right(s: &mut Stage, (x, y): (i32, i32)) -> LinkRelease {
    let state = PointerState {
        client_point: Point { x, y },
        released: ButtonReleased {
            right: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let (world, window) = (&mut s.f.world, s.f.entity);
    on_char_pointer_released(world, window, window, &Phase::Bubble(state.clone()));
    take_link_release(world, window, &state)
}

fn same(candidate: &str) -> LinkRelease {
    LinkRelease::Same {
        seat: GhostSeatId::FIRST,
        scope: 0,
        candidates: vec![candidate.to_owned()],
    }
}

fn pressed_link(s: &Stage) -> Option<(SpanKind, &str)> {
    s.f.world.get_resource::<PressedLink>().map(|p| {
        assert_eq!(
            (p.seat, &p.place),
            (GhostSeatId::FIRST, &box_place(0, &s.r))
        );
        (p.kind, p.id.as_str())
    })
}

fn signal(s: &mut Stage, signal: NoUserBreakSignal) {
    s.f.flag_tx.send(signal).unwrap();
    drain_no_user_break_signals(&mut s.f.world);
    s.f.break_rx.try_iter().for_each(drop);
}

fn assert_no_selection_nor_break(s: &Stage, what: &str) {
    assert!(s.f.selections().is_empty(), "{what}: 選択");
    assert!(s.f.break_rx.try_iter().next().is_none(), "{what}: 中断");
    assert!(s.f.lifecycle_rx.try_iter().next().is_none(), "{what}: 隠す");
    assert!(
        s.f.runtime.borrow().choice_active(&ActorKey::from("0")),
        "{what}: 選択肢を済みにしない"
    );
}

#[test]
fn a_right_click_on_a_box_link_is_recorded_and_kept_from_the_ghost() {
    let mut s = rig();
    for talking in [NoUserBreakSignal::TalkStarted, NoUserBreakSignal::TalkEnded] {
        let what = format!("{talking:?}");
        signal(&mut s, talking);
        for (kind, id, label) in [
            (SpanKind::Choice, "OnYes", "い"),
            (SpanKind::Anchor, "x", "あ"),
        ] {
            let at = point_of(&s, id);
            for double_click in [DoubleClick::None, DoubleClick::Right] {
                s.f.world.remove_resource::<PressedLink>();
                assert!(press(&mut s, right(at, double_click)), "{what} {id}");
                assert_eq!(pressed_link(&s), Some((kind, id)), "{what}");
                assert!(take_pending(&mut s.f.world).is_none(), "{what} {id}");
                assert_eq!(release_right(&mut s, at), same(label), "{what} {id}");
                assert_eq!(pressed_link(&s), None, "{what} {id}");
                assert!(s.f.shell().is_empty(), "{what} {id}");
                assert_no_selection_nor_break(&s, &what);
            }
        }
    }
}

#[test]
fn a_right_click_off_a_box_link_reaches_the_ghost_as_before() {
    let mut s = rig();
    let blank = point_of(&s, "OnBlank");
    let link = point_of(&s, "OnYes");
    let in_a_box = |(x, y): (i32, i32)| box_under_point(&s.shown(), x as f32, y as f32).is_some();
    assert!(in_a_box(NO_LINK) && in_a_box(blank) && !in_a_box(OUTSIDE_THE_BOXES));
    for at in [NO_LINK, OUTSIDE_THE_BOXES, blank] {
        assert!(press(&mut s, right(link, DoubleClick::None)));
        assert_eq!(release_right(&mut s, at), LinkRelease::Left, "{at:?}");
        for (double_click, double) in [(DoubleClick::None, false), (DoubleClick::Right, true)] {
            assert_eq!(press(&mut s, right(at, double_click)), double, "{at:?}");
            assert_eq!(pressed_link(&s), None, "{at:?}: リンクを控えない");
            let surface = (at.0 as i64, at.1 as i64);
            assert_eq!(
                take_pending(&mut s.f.world).map(|p| (p.scope, p.surface_pos, p.region)),
                double.then(|| (0, surface, Some("Head".to_owned()))),
                "{at:?}"
            );
            assert_eq!(release_right(&mut s, at), LinkRelease::NoLink, "{at:?}");
            let sent = s.f.shell();
            let [KanadeMsg::Mouse(up)] = &sent[..] else {
                panic!("{at:?}: 離しの知らせが 1 件");
            };
            assert_eq!(
                (up.kind, (up.x, up.y)),
                (
                    MouseEventKind::ButtonUp {
                        button: ClickButton::Right,
                        second_of_double: double,
                    },
                    surface
                )
            );
            assert_no_selection_nor_break(&s, &format!("{at:?}"));
        }
    }
}

#[test]
fn a_left_click_on_a_box_link_selects_and_records_nothing() {
    let mut s = rig();
    for id in ["x", "OnYes"] {
        let (x, y) = point_of(&s, id);
        let left = PointerState {
            client_point: Point { x, y },
            left_down: true,
            ..Default::default()
        };
        assert!(press(&mut s, left));
        assert_eq!(pressed_link(&s), None);
        let selected: Vec<_> = s.f.selections().into_iter().map(|s| s.id).collect();
        assert_eq!(selected, [id]);
    }
}

#[test]
fn a_right_press_while_a_menu_is_open_only_forgets_the_link() {
    let _lock = tick_waker::testing::lock();
    let mut s = rig();
    let link = point_of(&s, "OnYes");
    press(&mut s, right(link, DoubleClick::None));
    assert!(pressed_link(&s).is_some());
    let guard = hold::engage();
    assert!(press(&mut s, right(link, DoubleClick::None)));
    drop(guard);
    assert_eq!(pressed_link(&s), None);
}

/// 10×5 の矢印。左の 2 列だけ透けている。
fn arrow() -> Arc<MarkerImage> {
    let mut bgra = [255u8; 4].repeat(10 * 5);
    for y in 0..5 {
        bgra[y * 40..y * 40 + 8].fill(0);
    }
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: 10,
        height: 5,
        bgra,
    })
}

/// 矢印の当たりは合成した印の面から読むので、wintf の段を回す。
fn compose(world: &mut World) {
    let mut ecs = EcsWorld::new();
    let schedules = ecs.world_mut().remove_resource::<Schedules>();
    world.insert_resource(schedules.expect("wintf の段"));
    world.insert_resource(SurfaceCreationStats::default());
    world.init_resource::<FrameCount>();
    world.insert_resource(FrameTime(TimePoint::ZERO));
    world.run_schedule(PostLayout);
    world.run_schedule(PreRenderSurface);
    world.run_schedule(RenderSurface);
}

#[test]
fn a_box_arrow_is_a_link_for_the_right_button_only_while_talking() {
    let mut s = stage(None);
    s.f.runtime.borrow_mut().set_balloon_markers(
        ActorKey::from("0"),
        MarkerPair {
            up: Some(arrow()),
            down: Some(arrow()),
        },
    );
    apply(
        &s,
        [
            CueCommand::BalloonSurface { key: "l".into() },
            CueCommand::Clear,
            anchor_begin(),
            CueCommand::Text("あ".repeat(60)),
            CueCommand::AnchorEnd,
        ],
    );
    s.frame(20_000);
    let place = box_place(0, &s.l);
    let scrolled =
        s.f.runtime
            .borrow_mut()
            .scroll_manual_at(&place, ScrollDir::Older, 1);
    assert_eq!(
        scrolled,
        ScrollChange::Started,
        "前提: 上下に隠れた行が在る"
    );
    s.frame(20_100);
    compose(&mut s.f.world);

    let marker_at = |s: &Stage, (x, y): (i32, i32)| {
        let rt = s.f.runtime.borrow();
        rt.marker_at_point(&s.f.world, &place, (x as f32, y as f32))
    };
    let arrow_px = (0..30)
        .flat_map(|y| (0..40).map(move |x| (x, y)))
        .find(|&at| marker_at(&s, at).is_some())
        .expect("箱に矢印が出ている");
    let beside = (arrow_px.0 - 1, arrow_px.1);
    let rows = s.rows(&s.l);
    for (x, y) in [arrow_px, beside] {
        assert!(
            hit_choice_row(&rows, x as f32, y as f32).is_some(),
            "前提: 矢印の下にリンクが在る: ({x}, {y}) {rows:?}"
        );
    }

    let recorded = |s: &mut Stage, at| {
        let taken = press(s, right(at, DoubleClick::None));
        assert_eq!(taken, s.f.world.contains_resource::<PressedLink>());
        taken
    };
    assert!(recorded(&mut s, beside), "矢印の透けた画素");
    assert!(!recorded(&mut s, arrow_px), "話し終えた後の矢印の画素");
    assert!(recorded(&mut s, beside));
    assert_eq!(release_right(&mut s, arrow_px), LinkRelease::Left);
    signal(&mut s, NoUserBreakSignal::TalkStarted);
    assert!(recorded(&mut s, arrow_px), "話している最中");
    assert!(matches!(
        release_right(&mut s, arrow_px),
        LinkRelease::Same { .. }
    ));
}

#[test]
fn releasing_on_another_box_link_is_left() {
    let mut s = rig();
    let (choice, anchor) = (point_of(&s, "OnYes"), point_of(&s, "x"));
    assert!(press(&mut s, right(choice, DoubleClick::None)));
    assert_eq!(release_right(&mut s, anchor), LinkRelease::Left);
}

#[test]
fn a_link_that_grew_while_pressed_answers_the_label_at_release() {
    let mut s = rig();
    apply(
        &s,
        [
            CueCommand::Clear,
            anchor_begin(),
            CueCommand::Text("あ".into()),
        ],
    );
    s.frame(30_000);
    let link = point_of(&s, "x");
    assert!(press(&mut s, right(link, DoubleClick::None)));
    apply(&s, [CueCommand::Text("い".into())]);
    s.frame(40_000);
    assert_eq!(release_right(&mut s, link), same("あい"));
}

#[test]
fn a_box_release_without_the_text_layer_is_left_and_logs_an_error() {
    let mut s = rig();
    let link = point_of(&s, "OnYes");
    assert!(press(&mut s, right(link, DoubleClick::None)));
    let runtime = Rc::clone(&s.f.runtime);
    let held = runtime.borrow_mut();
    let mut answer = LinkRelease::NoLink;
    let logs = capture_logs(|| answer = release_right(&mut s, link));
    drop(held);
    assert_eq!(answer, LinkRelease::Left);
    let errors: Vec<_> = logs.iter().filter(|l| l.contains("level=ERROR")).collect();
    assert_eq!(errors.len(), 1, "{logs:?}");
    assert!(
        errors[0].contains("balloon_runtime_borrow_failed") && errors[0].contains("scope=0"),
        "{logs:?}"
    );
}
