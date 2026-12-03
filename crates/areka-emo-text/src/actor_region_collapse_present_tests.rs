//! # actor_region_collapse_present_tests — 潰れた場所は提示で描かず、描いた後に潰れたら前の字を片付ける（実 GPU）
//!
//! 提示（`present_frame`）は、描画範囲の潰れた場所を装着せず描かず（供給面を作らない）、記録も
//! 出さない。描画資源が残っていれば（描いた後の再追従で潰れた）その提示で `TextSurface::release` で
//! 外し、当たり行の写しを外す。潰れた場所は「提示した場所」に数えない（箱の写しに載らない）。
//! 戻れば次の提示で今までどおり装着し、装着の記録の文は変えない。
//!
//! 記録の件数は捕捉窓の中の対照の `error!` 1 件と同時に確かめる（0 件の主張を恒真にしない）。
//! 登録口の記録（潰れの警告・戻りの情報）は捕捉窓の外で済ませ、窓の中は提示のフレームだけにする。

use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::prelude::World;
use dola::time::testing::at_ms;
use dola::time::testing::ms;
use log_capture_kit::CapturedEvent;
use wintf::ecs::{Arrangement, OwnSurface};

use super::region_collapse_tests::{
    COLLAPSED_BALLOON, HEALTHY_BALLOON, IMAGE, SHELL_COLLAPSED, SHELL_HEALTHY, SHELL_IMAGE, model,
};
use super::test_support::{
    add_child_slot, box_layout, capture_checked, choice_cue, com_world, cue, emote, fake_resolver,
    first_box_key, geo_model, opaque_count, read_back, text, window_children,
};
use super::{TextLayerRuntime, TextSlotBinding, present_frame};
use crate::place::PlaceKey;
use crate::state::TextLayerConfig;

/// 装着の記録の文（1 文字も変えない）。
const ATTACHED: &str =
    "テキスト供給面を予約スロットへ装着した（ActorRender 不在時のみ・以降は Present のみ）";

/// 数十フレーム（100 ms 刻み）。
const FRAMES: usize = 40;

/// 捕捉窓の中で `f` を走らせ、全部の記録を返す。対照の `error!` 1 件だけが ERROR で、WARN が 0 件で
/// あることを確かめる。
fn quiet(f: impl FnOnce()) -> Vec<CapturedEvent> {
    let ((), events) = capture_checked(f);
    let warns = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .count();
    assert_eq!(warns, 0, "提示が WARN を出した: {events:?}");
    events
}

fn attach_messages(events: &[CapturedEvent]) -> usize {
    events.iter().filter(|e| e.message() == ATTACHED).count()
}

fn frames(rt: &mut TextLayerRuntime, world: &mut World) {
    for i in 0..FRAMES {
        present_frame(rt, world, at_ms(100 * (i as i64 + 1)))
            .expect("潰れた場所があっても提示は Ok");
    }
}

/// 潰れたスコープ 1 に文字があっても、数十フレームで ERROR・WARN 0 行・面は作られず差し込み口に
/// 文字の部品が付かない。隣のスコープ 0 は描かれる。
#[test]
fn a_collapsed_balloon_is_never_attached_and_the_neighbour_is_drawn() {
    let (mut world, window, slot0) = com_world();
    let slot1 = add_child_slot(&mut world, window, "emo-text-layer-slot-1");
    let (small, other) = (ActorKey::from("1"), ActorKey::from("0"));
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("1", ms(0), CueCommand::Text("あいう".into())));
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("えお".into())));
    rt.register_actor_binding(
        small.clone(),
        TextSlotBinding::new(slot1, window, 1.0, IMAGE, IMAGE),
        &model(COLLAPSED_BALLOON),
    );
    rt.register_actor_binding(
        other.clone(),
        TextSlotBinding::new(slot0, window, 1.0, (120, 60), (120, 60)),
        &geo_model(),
    );

    let events = quiet(|| frames(&mut rt, &mut world));

    assert!(
        !rt.is_attached(&small),
        "潰れた場所に面を作った（要件 2.1）"
    );
    assert!(world.get::<OwnSurface>(slot1).is_none());
    assert!(rt.choice_hit_rows(&small).is_empty());
    assert!(
        rt.is_attached(&other),
        "隣のスコープが装着されない（要件 2.6）"
    );
    let bytes = read_back(&rt, &mut world, &other);
    assert!(opaque_count(&bytes) > 0, "隣のスコープの字が描かれない");
    assert_eq!(attach_messages(&events), 1, "装着は隣のスコープの 1 回だけ");
}

/// 描いた後に潰れると、次の提示で差し込み口から文字の部品が外れ当たり行が空になる。
/// 戻すと次のフレームで装着し、記録の文は同じで、差し込み口は枠の面より手前に居る。
#[test]
fn collapsing_after_drawing_releases_the_surface_and_recovery_reattaches() {
    let (mut world, window, slot) = com_world();
    let frame = add_child_slot(&mut world, window, "emo-surface");
    let actor = ActorKey::from("1");
    let binding = TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&choice_cue("1", ms(0), "OnYes", "はい", &["r0"]));
    rt.register_actor_binding(actor.clone(), binding, &model(HEALTHY_BALLOON));
    present_frame(&mut rt, &mut world, at_ms(1000)).expect("描く");
    assert!(world.get::<OwnSurface>(slot).is_some(), "描いた前提");
    assert!(!rt.choice_hit_rows(&actor).is_empty(), "当たり行がある前提");

    assert!(rt.refresh_actor_binding(&actor, binding, &model(COLLAPSED_BALLOON)));
    quiet(|| frames(&mut rt, &mut world));
    assert!(!rt.is_attached(&actor));
    assert!(
        world.get::<OwnSurface>(slot).is_none() && window_children(&world, slot).is_empty(),
        "前の字の部品が差し込み口に残っている（要件 2.9）"
    );
    assert!(
        rt.choice_hit_rows(&actor).is_empty(),
        "当たり行が残っている"
    );
    assert_eq!(window_children(&world, window), vec![slot, frame]);

    assert!(rt.refresh_actor_binding(&actor, binding, &model(HEALTHY_BALLOON)));
    let events = quiet(|| {
        present_frame(&mut rt, &mut world, at_ms(5000)).expect("戻った次のフレーム");
    });
    assert_eq!(
        attach_messages(&events),
        1,
        "戻った次のフレームで装着（要件 2.4・2.8）"
    );
    assert!(rt.is_attached(&actor));
    assert!(!rt.choice_hit_rows(&actor).is_empty(), "当たり行が戻る");
    assert!(world.get::<OwnSurface>(slot).is_some(), "付け直しの区画");
    assert_eq!(
        window_children(&world, slot).len(),
        1,
        "付け直した区画の子は送りの節 1 つ"
    );
    assert_eq!(
        window_children(&world, window),
        vec![slot, frame],
        "差し込み口は枠より手前"
    );
}

/// 箱でも同じ: 描いた箱の束を潰れた定義へ差し替えると面が外れ、数十フレームで ERROR・
/// WARN 0 行・面は作られず写しに載らない。隣のスコープは描かれる。戻すと次のフレームで装着する。
#[test]
fn a_collapsed_box_is_not_drawn_nor_shown_and_recovery_reattaches() {
    let (mut world, window, slot) = com_world();
    let slot1 = add_child_slot(&mut world, window, "emo-text-layer-slot-1");
    let (scope0, scope1) = (ActorKey::from("0"), ActorKey::from("1"));
    let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let speak = |rt: &mut TextLayerRuntime, world: &mut World, source: &str| {
        rt.set_box_layout(world, box_layout(source), fake_resolver(), vec![]);
        rt.apply_cue(&emote("0", "0"));
        rt.apply_cue(&text("0", "あ"));
        rt.sync_box_bindings(world, &[(ActorKey::from("0"), Some((shell, 0)))]);
    };
    rt.apply_cue(&cue("1", ms(0), CueCommand::Text("えお".into())));
    rt.register_actor_binding(
        scope1.clone(),
        TextSlotBinding::new(slot1, window, 1.0, (120, 60), (120, 60)),
        &geo_model(),
    );

    speak(&mut rt, &mut world, SHELL_HEALTHY);
    present_frame(&mut rt, &mut world, at_ms(1000)).expect("描く");
    let drawn = first_box_key(&rt);
    let child = rt
        .surface_at(&drawn)
        .and_then(|s| s.window_child())
        .expect("箱の面を描いた前提");
    assert_eq!(rt.shown_boxes(&scope0).len(), 1, "写しに載る前提");

    speak(&mut rt, &mut world, SHELL_COLLAPSED);
    quiet(|| frames(&mut rt, &mut world));
    let collapsed = first_box_key(&rt);
    assert!(rt.surface_at(&collapsed).is_none(), "潰れた箱に面を作った");
    assert!(
        world.get_entity(child).is_err(),
        "前の字の面が残っている（要件 2.9）"
    );
    assert!(rt.choice_hit_rows_at(&collapsed).is_empty());
    assert!(rt.shown_boxes(&scope0).is_empty(), "潰れた箱を写しに載せた");
    assert_eq!(window_children(&world, window), vec![slot, slot1]);
    assert!(
        rt.is_attached(&scope1),
        "隣のスコープが描かれない（要件 2.6）"
    );

    speak(&mut rt, &mut world, SHELL_HEALTHY);
    let events = quiet(|| {
        present_frame(&mut rt, &mut world, at_ms(5000)).expect("戻った次のフレーム");
    });
    assert_eq!(
        attach_messages(&events),
        1,
        "戻った次のフレームで装着（要件 2.8）"
    );
    assert!(rt.surface_at(&first_box_key(&rt)).is_some());
    assert_eq!(rt.shown_boxes(&scope0).len(), 1);
}

/// 描いた actor を登録の口で別の差し込み口へ付け替えて提示すると、古い差し込み口に文字の部品が残らず
/// 新しい差し込み口に描かれ、作り直しの `warn!` が 1 件だけ出る。次の提示では繰り返さない。
#[test]
fn rebinding_a_drawn_actor_to_another_slot_moves_the_text() {
    let (mut world, window, old) = com_world();
    let new = add_child_slot(&mut world, window, "emo-text-layer-slot-1");
    let actor = ActorKey::from("1");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("1", ms(0), CueCommand::Text("あいう".into())));
    rt.register_actor_binding(
        actor.clone(),
        TextSlotBinding::new(old, window, 1.0, IMAGE, IMAGE),
        &model(HEALTHY_BALLOON),
    );
    present_frame(&mut rt, &mut world, at_ms(1000)).expect("描く");
    assert!(world.get::<OwnSurface>(old).is_some(), "描いた前提");

    let resolved = rt.layout_input[&PlaceKey::balloon(&actor)].clone();
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(new, window, 1.0, IMAGE, IMAGE),
        resolved,
    );
    let (_, events) = capture_checked(|| {
        present_frame(&mut rt, &mut world, at_ms(2000)).expect("付け替えた次の提示");
    });
    let warns: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .collect();
    assert_eq!(warns.len(), 1, "作り直しの警告は 1 件: {events:?}");
    assert_eq!(
        warns[0].field("old_slot"),
        Some(format!("{old:?}").as_str())
    );
    assert_eq!(
        warns[0].field("new_slot"),
        Some(format!("{new:?}").as_str())
    );
    assert!(
        world.get::<OwnSurface>(old).is_none() && window_children(&world, old).is_empty(),
        "古い差し込み口に前の字の部品が残っている"
    );
    assert!(
        world.get::<OwnSurface>(new).is_some(),
        "新しい差し込み口に付かない"
    );
    let bytes = read_back(&rt, &mut world, &actor);
    assert!(opaque_count(&bytes) > 0, "新しい差し込み口に字が描かれない");

    quiet(|| {
        present_frame(&mut rt, &mut world, at_ms(3000)).expect("次の提示");
    });
}

/// 近い辺（左・上）が画像の外へ解けるバルーンは、文字の面の位置と面の中の選択肢の当たり行の矩形が、
/// 切った値（0）から作られて互いに一致する。同じ領域を 0 で書いたバルーンと位置も矩形も同じ。
#[test]
fn near_edges_outside_the_image_place_the_surface_and_hit_rows_from_the_clipped_zero() {
    const OUTSIDE: &str =
        "validrect.left,-130\nvalidrect.top,-100\nvalidrect.right,-10\nvalidrect.bottom,-10\n";
    const AT_ZERO: &str =
        "validrect.left,0\nvalidrect.top,0\nvalidrect.right,-10\nvalidrect.bottom,-10\n";
    let draw = |source: &str| {
        let (mut world, window, slot) = com_world();
        let actor = ActorKey::from("1");
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.apply_cue(&choice_cue("1", ms(0), "OnYes", "はい", &["r0"]));
        rt.register_actor_binding(
            actor.clone(),
            TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
            &model(source),
        );
        present_frame(&mut rt, &mut world, at_ms(5000)).expect("描く");
        let arrangement = world.get::<Arrangement>(slot).expect("配置");
        let placed = (
            (arrangement.offset.x, arrangement.offset.y),
            (arrangement.size.width, arrangement.size.height),
        );
        (placed, rt.choice_hit_rows(&actor).to_vec())
    };

    let (placed, rows) = draw(OUTSIDE);

    assert_eq!(
        placed,
        ((0.0, 0.0), (90.0, 70.0)),
        "面の位置と寸が切った値でない"
    );
    assert!(!rows.is_empty(), "当たり行がある前提");
    assert!(
        rows.iter().all(|r| r.rect.left >= 0.0 && r.rect.top >= 0.0),
        "当たり行が面の外（画像の外）へ出ている: {rows:?}"
    );
    assert_eq!(
        (placed, rows),
        draw(AT_ZERO),
        "0 で書いた領域と面も当たりも違う"
    );
}
