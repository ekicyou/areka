//! 実 GPU で提示した当たりの行へ、本番の移動と押下のハンドラを通す。

use areka_placement::seat::SeatMapForTest as _;
use std::cell::RefCell;
use std::rc::Rc;

use areka_emo_text::actor::{
    ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, present_frame,
};
use areka_emo_text::state::SpanKind;
use areka_runtime::frame::balloon_runtime_test_support::compose_surfaces;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::world::World;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::{at_ms, ms};
use wintf::ecs::pointer::{Phase, PointerState};
use wintf::ecs::{Point, Visual, Window};

use super::test_support::{
    bubble_move, capture_logs, empty_runtime, gpu_balloon_world, headless_runtime_wiring,
    insert_wiring, left_press, row_center,
};
use super::{BalloonWiring, hit_choice_row, on_balloon_pointer_moved, on_balloon_pointer_pressed};

/// 普通のバルーン（scope 0）に選択肢を順に載せた文字の層。
fn runtime_with_choices(choices: &[(&str, &str)]) -> Rc<RefCell<TextLayerRuntime>> {
    let rt = empty_runtime();
    for (id, text) in choices {
        rt.borrow_mut().apply_cue(&TalkCue::scheduled(
            TimePoint::ZERO,
            ms(0),
            ActorKey::from("0"),
            CueCommand::Choice {
                id: (*id).into(),
                text: (*text).into(),
                references: Vec::new(),
            },
            ms(0),
        ));
    }
    rt
}

/// 拡大率 2.0 の行の中心で、移動は強調をその行の ordinal に当て、押下は選択を送って INFO を 1 行残す。
#[test]
fn handlers_hit_rows_presented_at_scale_two_without_dividing_the_point() {
    let rt = runtime_with_choices(&[("OnYes", "はい")]);
    let (_gpu, mut world, window) = gpu_balloon_world(&rt, 2.0, (120, 60), (20, 20));

    let rows = rt.borrow().choice_hit_rows(&ActorKey::from("0")).to_vec();
    let row = rows
        .iter()
        .find(|r| r.kind == SpanKind::Choice)
        .cloned()
        .expect("前提: 選択肢の当たり行がある");
    let (x, y) = row_center(&row);
    assert!(
        hit_choice_row(&rows, x as f32, y as f32).is_some(),
        "前提: 行の中心は行の中: {row:?}"
    );
    assert_eq!(
        hit_choice_row(&rows, x as f32 / 2.0, y as f32 / 2.0),
        None,
        "前提: 行の中心を 2 で割った点はどの行にも当たらない: {rows:?}"
    );

    world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&rt)));
    let rx = insert_wiring(&mut world);

    assert!(!on_balloon_pointer_moved(
        &mut world,
        window,
        window,
        &bubble_move(x, y)
    ));
    assert_eq!(
        world
            .first_seat_map::<BalloonWiring>()
            .expect("最初の席の結線")
            .hover(0),
        Some(row.ordinal),
        "移動は行の ordinal を強調する"
    );

    let logs = capture_logs(|| {
        assert!(on_balloon_pointer_pressed(
            &mut world,
            window,
            window,
            &left_press(x, y)
        ));
    });
    let sent = rx.try_recv().expect("押下は選択を送る");
    assert_eq!((sent.kind, sent.id.as_str()), (SpanKind::Choice, "OnYes"));
    let selected: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("level=INFO") && l.contains("choice_selected"))
        .collect();
    assert_eq!(selected.len(), 1, "INFO choice_selected が 1 行: {logs:?}");
}

/// 折り返した選択肢の後の行では index と ordinal が食い違い、移動は ordinal を強調する。
#[test]
fn hover_on_a_row_after_a_wrapped_choice_highlights_its_ordinal() {
    let rt = runtime_with_choices(&[
        ("OnLong", "あいうえおかきくけこさしすせそたちつてと"),
        ("OnShort", "な"),
    ]);
    let (_gpu, mut world, window) = gpu_balloon_world(&rt, 1.0, (60, 200), (0, 0));

    let rows = rt.borrow().choice_hit_rows(&ActorKey::from("0")).to_vec();
    let (index, row) = rows
        .iter()
        .enumerate()
        .find(|(i, r)| *i != r.ordinal)
        .map(|(i, r)| (i, r.clone()))
        .unwrap_or_else(|| panic!("前提: index と ordinal が食い違う行がある: {rows:?}"));
    let (x, y) = row_center(&row);
    assert_eq!(
        hit_choice_row(&rows, x as f32, y as f32),
        Some(index),
        "前提: 行の中心はその行に当たる"
    );

    world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&rt)));
    let _rx = insert_wiring(&mut world);

    on_balloon_pointer_moved(&mut world, window, window, &bubble_move(x, y));
    assert_eq!(
        world
            .first_seat_map::<BalloonWiring>()
            .expect("最初の席の結線")
            .hover(0),
        Some(row.ordinal),
        "強調は行の index（{index}）でなく ordinal"
    );
}

/// 飛び先を覚えるのは、送れた左ボタンの押下だけ（ゴーストが選択を受け取る前に覚える）。
#[test]
fn only_a_sent_left_press_on_an_anchor_remembers_it() {
    let rt = empty_runtime();
    let references = vec!["a".to_owned(), "b".to_owned()];
    for command in [
        CueCommand::AnchorBegin {
            id: "x".into(),
            references: references.clone(),
        },
        CueCommand::Text("あい".into()),
        CueCommand::AnchorEnd,
    ] {
        rt.borrow_mut().apply_cue(&TalkCue::scheduled(
            TimePoint::ZERO,
            ms(0),
            ActorKey::from("0"),
            command,
            ms(0),
        ));
    }
    let (_gpu, mut world, window) = gpu_balloon_world(&rt, 1.0, (120, 60), (0, 0));
    let row = rt.borrow().choice_hit_rows(&ActorKey::from("0"))[0].clone();
    assert_eq!(row.kind, SpanKind::Anchor, "前提: アンカーの当たり行");
    let (x, y) = row_center(&row);
    world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&rt)));
    let rx = insert_wiring(&mut world);

    for (right_down, middle_down) in [(true, false), (false, true)] {
        let ev = Phase::Bubble(PointerState {
            client_point: Point { x, y },
            right_down,
            middle_down,
            ..Default::default()
        });
        // 右の押下はコピーのためにリンクを控えるので、受け取ったと答える。
        assert_eq!(
            on_balloon_pointer_pressed(&mut world, window, window, &ev),
            right_down
        );
    }
    assert!(rx.try_recv().is_err(), "右と中は選択を送らない");
    assert!(!rt.borrow().anchor_visited("x", &references), "右と中");

    drop(rx);
    on_balloon_pointer_pressed(&mut world, window, window, &left_press(x, y));
    assert!(
        !rt.borrow().anchor_visited("x", &references),
        "送れなかった押下"
    );

    let rx = insert_wiring(&mut world);
    assert!(on_balloon_pointer_pressed(
        &mut world,
        window,
        window,
        &left_press(x, y)
    ));
    assert!(rt.borrow().anchor_visited("x", &references));
    assert_eq!(rx.try_iter().count(), 1, "選択はまだ受け取られていなかった");
}

/// 1 か所でアンカーを左ボタンで押すと、次の提示で、同じ飛び先のアンカーがどのスコープでも訪問済みの塗りになる。
/// 違う飛び先のアンカーは変わらない。
#[test]
fn a_left_press_repaints_the_same_destination_in_every_scope_on_the_next_present() {
    const FILL_BGRA: [u8; 4] = [32, 31, 30, 255];
    let model = areka_parsers::balloon::parse_str(
        "anchor.visited.style,square
anchor.visited.brush.color.r,30\nanchor.visited.brush.color.g,31\nanchor.visited.brush.color.b,32
",
        None,
    );
    let image = (120, 60);
    let rt = empty_runtime();
    let (_gpu, mut world, window) = gpu_balloon_world(&rt, 1.0, image, (0, 0));
    world.entity_mut(window).insert(Window::default());
    let scopes = ["0", "1"].map(ActorKey::from);
    for actor in &scopes {
        let slot = world.spawn((Visual::default(), ChildOf(window))).id();
        rt.borrow_mut().register_actor(
            actor.clone(),
            TextSlotBinding::new(slot, window, 1.0, image, image),
            ResolvedBalloonText::resolve(&model, image),
        );
        for id in ["x", "y"] {
            for command in [
                CueCommand::AnchorBegin {
                    id: id.into(),
                    references: vec!["1".into()],
                },
                CueCommand::Text("あい".into()),
                CueCommand::AnchorEnd,
            ] {
                rt.borrow_mut().apply_cue(&TalkCue::scheduled(
                    TimePoint::ZERO,
                    ms(0),
                    actor.clone(),
                    command,
                    ms(0),
                ));
            }
        }
    }
    // スコープごとの、アンカー x と y の当たりの行の中の、訪問済みの塗りの画素の有無。
    let filled = |world: &mut World| {
        let mut rt = rt.borrow_mut();
        present_frame(&mut rt, world, at_ms(10_000)).expect("提示");
        compose_surfaces(world);
        scopes.each_ref().map(|actor| {
            let pixels = rt
                .surface(actor)
                .expect("供給面")
                .read_back(world)
                .expect("読み戻し");
            let rows = rt.choice_hit_rows(actor);
            assert_eq!(rows.len(), 2, "前提: アンカーが 1 行ずつ: {rows:?}");
            [&rows[0], &rows[1]].map(|row| {
                let r = row.rect;
                pixels.as_chunks::<4>().0.iter().enumerate().any(|(i, px)| {
                    let (x, y) = ((i as u32 % image.0) as f32, (i as u32 / image.0) as f32);
                    *px == FILL_BGRA && r.left <= x && x < r.right && r.top <= y && y < r.bottom
                })
            })
        })
    };
    assert_eq!(filled(&mut world), [[false; 2]; 2], "押す前");

    world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&rt)));
    let _rx = insert_wiring(&mut world);
    let (x, y) = row_center(&rt.borrow().choice_hit_rows(&scopes[0])[0]);
    assert!(on_balloon_pointer_pressed(
        &mut world,
        window,
        window,
        &left_press(x, y)
    ));
    assert_eq!(filled(&mut world), [[true, false]; 2], "押した後");
}
