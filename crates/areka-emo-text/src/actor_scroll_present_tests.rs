//! 毎フレームの矢印の出し分けと当たりの写しの檻。
//!
//! 実 GPU で提示して wintf の段を回し、矢印が出ているかを公開の当たりの口（`marker_at_point`・
//! 入れ物の α）で読む: 押し出された行の有無が変わった次の提示（同じ回の合成）で矢印が合うこと、
//! モデルを替えると置き場が替わり古い印の面が窓の子から消えること、α < 0.5 の画素で当たらないこと。箱の足りない番号の埋め方は純粋な引き当てで見る。

use dola::TimePoint;
use dola::time::testing::ms;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_parsers::balloon::{ArrowKeys, BalloonModel, MarkerCoord, MarkerPoint};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use wintf::ecs::Visual;

use super::box_sync_tests::{layout, select};
use super::region_collapse_tests::model as parse_model;
use super::scroll::placed_markers;
use super::test_support::{
    com_world, cue, geo_model, opaque_count, physical, read_back, render_frame, window_children,
};
use super::test_support::{emote, text};
use super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, present_frame};
use crate::place::{PlaceKey, TextPlace};
use crate::scroll_marker::{
    MarkerKind, MarkerShown, ResolvedMarkerPlacement, ScrollDir, WheelLines,
};
use crate::state::TextLayerConfig;

/// 小さいバルーン（既定の 12px の字で 2〜3 行しか入らない）。
const IMAGE: (u32, u32) = (120, 40);
/// 全部の字が見えている時刻。
const DONE: TimePoint = TimePoint::MAX;

/// 塗りつぶしの絵（乗算済み BGRA）。
fn solid(w: u32, h: u32, alpha: u8) -> Arc<MarkerImage> {
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: w,
        height: h,
        bgra: [alpha; 4].repeat((w * h) as usize),
    })
}

/// 10×5 の矢印。左の 2 列だけ α 100（< 0.5）、残りは α 255。
fn arrow() -> Arc<MarkerImage> {
    let mut bgra = [255u8; 4].repeat(10 * 5);
    for y in 0..5 {
        bgra[y * 40..y * 40 + 8].copy_from_slice(&[100; 8]);
    }
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: 10,
        height: 5,
        bgra,
    })
}

fn pair() -> MarkerPair {
    MarkerPair {
        up: Some(arrow()),
        down: Some(arrow()),
    }
}

fn binding(slot: Entity, window: Entity) -> TextSlotBinding {
    TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE)
}

/// `lines` 行の台本（改行で区切る）を流した実行時。矢印の絵は提示の前に入れる。
fn runtime(slot: Entity, window: Entity, lines: usize) -> (TextLayerRuntime, ActorKey) {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let actor = ActorKey::from("0");
    rt.set_balloon_markers(actor.clone(), pair());
    rt.register_actor(
        actor.clone(),
        binding(slot, window),
        ResolvedBalloonText::resolve(&geo_model(), IMAGE),
    );
    for i in 0..lines {
        rt.apply_cue(&cue(
            "0",
            ms(1000 * i as u32),
            CueCommand::Text("あ".into()),
        ));
        if i + 1 < lines {
            rt.apply_cue(&cue(
                "0",
                ms(1000 * i as u32 + 500),
                CueCommand::NewLine { ratio: 1.0 },
            ));
        }
    }
    (rt, actor)
}

/// 既定の置き場（座標なし）: 上は (幅 − 20, 15)、下は (幅 − 20, 高さ − 15)。点は矢印の不透明な所。
const UP: (f32, f32) = (105.0, 17.0);
const DOWN: (f32, f32) = (105.0, 27.0);

/// wintf の段を回して（同じ回の合成）上と下の矢印が当たるかを読む。
fn shown(rt: &TextLayerRuntime, world: &mut World, place: &PlaceKey) -> (bool, bool) {
    render_frame(world);
    (
        rt.marker_at_point(world, place, UP) == Some(MarkerKind::Up),
        rt.marker_at_point(world, place, DOWN) == Some(MarkerKind::Down),
    )
}

/// 押し出された行が無いうちは印の面を作らず、あふれた次の提示で上の矢印が出る。手動で戻すと
/// 次の提示で下の矢印も出て、自動へ帰ると下の矢印が消える。
#[test]
fn arrows_follow_the_pushed_out_lines_on_the_next_present() {
    let (mut world, window, slot) = com_world();
    let (mut rt, actor) = runtime(slot, window, 1);
    let place = PlaceKey::balloon(&actor);
    present_frame(&mut rt, &mut world, DONE).expect("提示");
    assert_eq!(shown(&rt, &mut world, &place), (false, false));
    assert!(
        rt.marker_surface(&actor).is_none(),
        "矢印が無いうちは面を作らない"
    );

    for i in 1..8 {
        let at = ms(1000 * i as u32);
        rt.apply_cue(&cue("0", at, CueCommand::NewLine { ratio: 1.0 }));
        rt.apply_cue(&cue("0", at + ms(500), CueCommand::Text("い".into())));
    }
    present_frame(&mut rt, &mut world, DONE).expect("あふれの提示");
    assert_eq!(
        shown(&rt, &mut world, &place),
        (true, false),
        "古い側に隠れた行"
    );
    let surface = rt.marker_surface(&actor).expect("印の面");
    assert_eq!(
        window_children(&world, window)[..2],
        [surface.owner(), slot],
        "文字の面の直前"
    );
    let nodes = surface.nodes().to_vec();
    assert_eq!(nodes.len(), 1, "出ている矢印 1 つにつき 1 つの節");
    present_frame(&mut rt, &mut world, DONE).expect("同じ矢印の提示");
    assert_eq!(
        rt.marker_surface(&actor).expect("印の面").nodes(),
        nodes.as_slice(),
        "出ている矢印と拡大率が同じなら書かない"
    );

    rt.scroll_manual_at(&place, ScrollDir::Older, 2);
    assert_eq!(
        shown(&rt, &mut world, &place),
        (true, false),
        "送りだけでは描き直さない"
    );
    present_frame(&mut rt, &mut world, DONE).expect("手動の提示");
    assert_eq!(shown(&rt, &mut world, &place), (true, true));

    rt.scroll_manual_at(&place, ScrollDir::Newer, 2);
    present_frame(&mut rt, &mut world, DONE).expect("自動へ帰る提示");
    assert_eq!(shown(&rt, &mut world, &place), (true, false));
}

/// 差し込み口が見えない（バルーンを隠した）間は矢印も出さず当たらない。見えるようにすると次の提示で戻る。
#[test]
fn arrows_hide_with_the_text_slot_and_return_when_it_is_shown() {
    let (mut world, window, slot) = com_world();
    let (mut rt, actor) = runtime(slot, window, 8);
    let place = PlaceKey::balloon(&actor);
    present_frame(&mut rt, &mut world, DONE).expect("あふれの提示");
    assert_eq!(shown(&rt, &mut world, &place), (true, false));

    world
        .get_mut::<Visual>(slot)
        .expect("差し込み口")
        .is_visible = false;
    present_frame(&mut rt, &mut world, DONE).expect("隠した後の提示");
    assert_eq!(shown(&rt, &mut world, &place), (false, false));
    assert!(
        rt.marker_surface(&actor)
            .expect("印の面")
            .nodes()
            .is_empty(),
        "隠した間は矢印の節を持たない"
    );

    world
        .get_mut::<Visual>(slot)
        .expect("差し込み口")
        .is_visible = true;
    present_frame(&mut rt, &mut world, DONE).expect("出し直した後の提示");
    assert_eq!(shown(&rt, &mut world, &place), (true, false));
}

/// 当たりは矢印の絵の α ≥ 0.5 の画素だけ。矢印の外も当たらない。
#[test]
fn transparent_arrow_pixels_and_outside_do_not_hit() {
    let (mut world, window, slot) = com_world();
    let (mut rt, actor) = runtime(slot, window, 8);
    let place = PlaceKey::balloon(&actor);
    present_frame(&mut rt, &mut world, DONE).expect("提示");
    render_frame(&mut world);
    assert_eq!(
        rt.marker_at_point(&world, &place, (103.0, 17.0)),
        Some(MarkerKind::Up)
    );
    assert_eq!(
        rt.marker_at_point(&world, &place, (101.0, 17.0)),
        None,
        "α 100 の列"
    );
    assert_eq!(
        rt.marker_at_point(&world, &place, (111.0, 17.0)),
        None,
        "矢印の右の外"
    );
    assert_eq!(
        rt.marker_at_point(&world, &place, (105.0, 21.0)),
        None,
        "矢印の下の外"
    );
    assert_eq!(rt.marker_at_point(&world, &place, (-1.0, -1.0)), None);
}

/// 再追従でモデルの矢印の鍵が替わると、置き場が替わり、前の印の面は
/// 次の提示で窓の子から消えて新しい面に替わる（窓の子を残さない）。
#[test]
fn model_change_moves_the_arrow_and_drops_the_old_marker_surface() {
    let (mut world, window, slot) = com_world();
    let (mut rt, actor) = runtime(slot, window, 8);
    let place = PlaceKey::balloon(&actor);
    present_frame(&mut rt, &mut world, DONE).expect("提示");
    assert!(shown(&rt, &mut world, &place).0);
    let old = rt
        .marker_surface(&actor)
        .map(|s| s.owner())
        .expect("古い印の面");

    let at = |x, y| MarkerPoint {
        x: Some(MarkerCoord::FromStart(x)),
        y: Some(MarkerCoord::FromStart(y)),
    };
    let model = geo_model().with_arrow_keys(ArrowKeys {
        arrow0: at(4, 2),
        arrow1: at(4, 30),
        ..ArrowKeys::default()
    });
    assert!(rt.refresh_actor_binding(&actor, binding(slot, window), &model));
    assert_eq!(rt.layout_input[&place].markers.up, (4, 2));
    present_frame(&mut rt, &mut world, DONE).expect("作り直しの提示");
    render_frame(&mut world);

    assert!(world.get_entity(old).is_err(), "古い印の面は消える");
    let new = rt
        .marker_surface(&actor)
        .map(|s| s.owner())
        .expect("新しい印の面");
    let children = window_children(&world, window);
    assert_eq!(children.iter().filter(|c| **c == new).count(), 1);
    assert!(!children.contains(&old));
    assert_eq!(
        rt.marker_at_point(&world, &place, UP),
        None,
        "前の置き場では当たらない"
    );
    assert_eq!(
        rt.marker_at_point(&world, &place, (9.0, 4.0)),
        Some(MarkerKind::Up)
    );
}

/// 箱の矢印の足りない番号は、そのスコープの普通のバルーンの絵で埋める。出していない
/// 矢印と、どこにも絵の無い矢印は並べない。
#[test]
fn box_missing_arrow_is_filled_from_the_scope_balloon() {
    let (scope_up, scope_down, box_up) = (solid(1, 1, 255), solid(2, 2, 255), solid(3, 3, 255));
    let actor = ActorKey::from("0");
    let balloon = HashMap::from([(
        actor.clone(),
        MarkerPair {
            up: Some(Arc::clone(&scope_up)),
            down: Some(Arc::clone(&scope_down)),
        },
    )]);
    let name = layout().placements(0)[0].name.clone();
    let boxes = BTreeMap::from([(
        actor.clone(),
        BTreeMap::from([(
            name.clone(),
            MarkerPair {
                up: Some(Arc::clone(&box_up)),
                down: None,
            },
        )]),
    )]);
    let at = ResolvedMarkerPlacement {
        up: (1, 2),
        down: (3, 4),
    };
    let both = MarkerShown {
        up: true,
        down: true,
    };
    let box_place = PlaceKey {
        actor: actor.clone(),
        place: TextPlace::Box(name.clone()),
    };
    let got = placed_markers(&balloon, &boxes, &box_place, both, at);
    assert_eq!(got.len(), 2);
    assert!(Arc::ptr_eq(&got[0].image, &box_up), "箱の絵が先");
    assert_eq!((got[0].kind, got[0].at), (MarkerKind::Up, (1, 2)));
    assert!(
        Arc::ptr_eq(&got[1].image, &scope_down),
        "足りない番号はスコープの絵"
    );
    assert_eq!((got[1].kind, got[1].at), (MarkerKind::Down, (3, 4)));

    let balloon_place = PlaceKey::balloon(&actor);
    let got = placed_markers(&balloon, &boxes, &balloon_place, both, at);
    assert!(
        Arc::ptr_eq(&got[0].image, &scope_up),
        "普通のバルーンは箱の絵を見ない"
    );

    let up_only = MarkerShown {
        up: true,
        down: false,
    };
    assert_eq!(
        placed_markers(&balloon, &boxes, &box_place, up_only, at).len(),
        1
    );
    let other = PlaceKey::balloon(&ActorKey::from("1"));
    assert!(
        placed_markers(&balloon, &boxes, &other, both, at).is_empty(),
        "絵が無い"
    );
    let other_box = PlaceKey {
        actor: ActorKey::from("1"),
        place: TextPlace::Box(name),
    };
    assert!(
        placed_markers(&balloon, &boxes, &other_box, both, at).is_empty(),
        "箱の絵はスコープごと（別のスコープの同じ名前の箱の絵は使わない）"
    );
}

/// 描画範囲が潰れた再追従の次の提示で、印の面も窓の子ごと外れる（文字の面と一緒に片付ける）。
#[test]
fn collapse_drops_the_marker_surface_with_the_text_surface() {
    let (mut world, window, slot) = com_world();
    let (mut rt, actor) = runtime(slot, window, 8);
    let place = PlaceKey::balloon(&actor);
    present_frame(&mut rt, &mut world, DONE).expect("提示");
    let marker = rt
        .marker_surface(&actor)
        .map(|s| s.owner())
        .expect("印の面");

    // 左 80・右 120 − 60＝60 で幅が負に潰れる。
    let collapsed = parse_model(concat!("validrect.left,80\n", "validrect.right,-60\n"));
    assert!(rt.refresh_actor_binding(&actor, binding(slot, window), &collapsed));
    assert!(rt.layout_input[&place].region.is_collapsed());
    present_frame(&mut rt, &mut world, DONE).expect("潰れた提示");

    assert!(
        world.get_entity(marker).is_err(),
        "印の面の entity が残っている"
    );
    assert!(!window_children(&world, window).contains(&marker));
    assert!(rt.marker_surface(&actor).is_none());
    assert_eq!(rt.marker_at_point(&world, &place, UP), None);
}

/// 印の面だけが失敗しても（矢印の絵の寸とバイト列が合わず記録できない）、箱は提示した場所に数えられ、
/// 文字の出ている箱の写しに残る（その場所の矢印だけが出ない）。失敗は `present_frame` の `Err` で返る。
#[test]
fn marker_failure_keeps_the_box_in_the_shown_copy() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let actor = ActorKey::from("0");
    rt.set_box_layout(
        &mut world,
        layout(),
        super::test_support::fake_resolver(),
        vec![],
    );
    let broken = Arc::new(MarkerImage {
        asset: Default::default(),
        width: 4,
        height: 4,
        bgra: vec![255; 4],
    });
    rt.set_balloon_markers(
        actor.clone(),
        MarkerPair {
            up: Some(Arc::clone(&broken)),
            down: Some(broken),
        },
    );
    rt.apply_cue(&emote("0", "0"));
    rt.apply_cue(&select("0", "a"));
    rt.apply_cue(&text("0", "あ"));
    let shell = TextSlotBinding::new(slot, window, 1.0, (200, 300), (200, 300));
    rt.sync_box_bindings(&mut world, &[(actor.clone(), Some((shell, 0)))]);
    present_frame(&mut rt, &mut world, DONE).expect("あふれる前の提示");
    assert_eq!(rt.shown_boxes(&actor).len(), 1, "箱の文字が出ている前提");

    for i in 0..8 {
        rt.apply_cue(&cue(
            "0",
            ms(1000 * (1 + i as u32)),
            CueCommand::NewLine { ratio: 1.0 },
        ));
        rt.apply_cue(&text("0", "い"));
    }
    assert!(
        present_frame(&mut rt, &mut world, DONE).is_err(),
        "印の面の失敗は返る"
    );
    let shown = rt.shown_boxes(&actor);
    assert_eq!(shown.len(), 1, "印の面の失敗で箱が写しから落ちた");
    let place = PlaceKey {
        actor: actor.clone(),
        place: TextPlace::Box(layout().placements(0)[0].name.clone()),
    };
    assert!(rt.has_hidden_lines_at(&place), "あふれている前提");
    assert!(
        rt.surfaces[&place]
            .markers
            .as_ref()
            .is_some_and(|m| m.nodes().is_empty()),
        "矢印の節は書けていない"
    );
}

/// 既定のバルーン（`areka-balloon` の `descript.txt`）: 面 326×169・描画範囲の上端 0・文字の原点 y 11。
/// 描画範囲の上端と文字の原点の間に 11 の余白があり、先頭の行より前の行はそこへ描かない。
fn default_balloon_model() -> BalloonModel {
    parse_model(concat!(
        "origin.x,14\n",
        "origin.y,11\n",
        "validrect.left,0\n",
        "validrect.top,0\n",
        "validrect.right,326\n",
        "validrect.bottom,-20\n",
        "font.name,ＭＳ ゴシック\n",
        "font.height,12\n",
    ))
}

/// 今の提示の面が、同じ見える範囲を全域で描き直した面と行ごとに同じこと。描き直しは再追従と同じく
/// 描き手を捨て（差し込み口と印の面の窓の子は次の提示の頭で外す）、次の提示で作り直す（手動の位置は
/// 場所の状態なので残る）。
fn assert_matches_full_redraw(
    rt: &mut TextLayerRuntime,
    world: &mut World,
    place: &PlaceKey,
    label: &str,
) {
    present_frame(rt, world, DONE).expect(label);
    let live = read_back(rt, world, &place.actor);
    let render = rt.surfaces.remove(place).expect("描き手");
    rt.retired_renders.push(render);
    present_frame(rt, world, DONE).expect("描き直しの提示");
    let full = read_back(rt, world, &place.actor);
    assert!(opaque_count(&full) > 0, "{label}: 描き直しの面に字が在る");
    assert_eq!(live.len(), full.len());
    // 面の幅は描画範囲 326 × 2 倍。違う行（物理 px）を挙げる。
    let row = 326 * 2 * 4;
    let differing: Vec<usize> = (0..full.len() / row)
        .filter(|y| live[y * row..(y + 1) * row] != full[y * row..(y + 1) * row])
        .collect();
    assert!(
        differing.is_empty(),
        "{label}: 差分の描き直しの面が全域の描き直しと {} 行違う（物理 px の行 {:?}..={:?}）\
         ——行の上の一部しか描かれていない（実機 8.2 の段 3・段 6）",
        differing.len(),
        differing.first(),
        differing.last()
    );
}

/// 手動で古い側へ戻した提示は、同じ見える範囲を全域で描き直した面と同じ（既定のバルーン・
/// 2 倍・15 行で、戻した後に 1 行が上の一部しか描かれなかった）。自動の位置（6 行目が先頭）から
/// arrow0 で 2 行、ホイール 1 目盛り（3 行）で一番上へ戻す。
#[test]
fn scrolling_back_matches_a_full_redraw_of_the_same_window() {
    const K: f32 = 2.0;
    const BALLOON: (u32, u32) = (326, 169);
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let actor = ActorKey::from("0");
    let place = PlaceKey::balloon(&actor);
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, K, physical(BALLOON, K), BALLOON),
        ResolvedBalloonText::resolve(&default_balloon_model(), BALLOON),
    );
    for i in 0..15 {
        let at = ms(1000 * i as u32);
        rt.apply_cue(&cue("0", at, CueCommand::Text(format!("{}行目", i + 1))));
        if i + 1 < 15 {
            rt.apply_cue(&cue("0", at + ms(500), CueCommand::NewLine { ratio: 1.0 }));
        }
    }
    present_frame(&mut rt, &mut world, DONE).expect("自動の位置の提示");
    assert!(rt.has_hidden_lines_at(&place), "15 行はあふれる前提");

    rt.scroll_manual_at(&place, ScrollDir::Older, 2);
    assert_matches_full_redraw(&mut rt, &mut world, &place, "arrow0 で 2 行戻した");
    rt.wheel_at(&place, 120, WheelLines::Lines(3));
    assert_matches_full_redraw(&mut rt, &mut world, &place, "ホイールで一番上まで戻した");
}
