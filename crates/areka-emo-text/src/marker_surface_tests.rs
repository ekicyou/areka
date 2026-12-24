//! 印の面（スクロールの矢印）の檻。
//!
//! 実 GPU（`com_world` の `GraphicsCore`）で印の持ち主を挿し、wintf の段を回して入れ物から読む: 窓の
//! `Children` の並び・矢印の節の数・描いた画素・拡大率 1.5 の位置と大きさ・入れ物の α の当たり・
//! 押下の届き方を見る。

use dola::TimePoint;
use std::sync::Arc;

use crate::bindings::{D2D1_DEVICE_CONTEXT_OPTIONS_NONE, ID2D1DeviceContext};
use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use wintf::ecs::pointer::build_bubble_path;
use wintf::ecs::{GraphicsCore, HitTest, OwnSurface, PointF, SurfaceGraphics, hit_test_in_window};

use super::super::box_sync_tests::{layout, select};
use super::super::test_support::{
    arranged, balloon, com_world, emote, fake_resolver, first_box_key, geo_model, insert_gpu,
    instant, physical, read_container, render_frame, spawn_picture, text, window_children,
};
use super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, present_frame};
use super::*;
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::place::{PlaceKey, TextPlace};
use crate::state::TextLayerConfig;

/// 全部の文字が見えている時刻。
const LATE: TimePoint = TimePoint::MAX;

/// 塗りつぶしの絵（乗算済み BGRA・α は `alpha`・色は白）。
fn solid(w: u32, h: u32, alpha: u8) -> Arc<MarkerImage> {
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: w,
        height: h,
        bgra: [alpha, alpha, alpha, alpha].repeat((w * h) as usize),
    })
}

fn placed(kind: MarkerKind, at: (i64, i64), image: &Arc<MarkerImage>) -> PlacedMarker {
    PlacedMarker {
        kind,
        at,
        image: Arc::clone(image),
    }
}

/// 世界の装置で矢印を記録する DC（本番の実行部の DC の代わり）。
fn record_dc(world: &World) -> ID2D1DeviceContext {
    world
        .resource::<GraphicsCore>()
        .d2d_device()
        .expect("d2d_device")
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("CreateDeviceContext")
        .as_interface::<ID2D1DeviceContext>()
        .clone()
}

fn attach(
    world: &mut World,
    window: Entity,
    index: usize,
    size: (u32, u32),
    offset: (f32, f32),
) -> MarkerSurface {
    MarkerSurface::attach(world, window, ComposeMode::U8, index, size, offset)
        .expect("MarkerSurface::attach")
}

/// wintf の段を回して印の持ち主の入れ物を読む。
fn container(world: &mut World, markers: &MarkerSurface) -> Vec<u8> {
    render_frame(world);
    read_container(world, markers.owner())
}

fn alpha_at(bytes: &[u8], width: u32, x: u32, y: u32) -> u8 {
    bytes[((y * width + x) * 4 + 3) as usize]
}

/// 普通のバルーン: 印の持ち主は差し込み口（文字の面）の直前に挿さる窓の直接の子で、描画面を持ち、
/// 矢印が無いうちは何にも当たらない。片付けると窓の子の並びから外れる。
#[test]
fn balloon_marker_is_inserted_right_before_the_slot_and_hits_nothing() {
    let (mut world, window, slot) = com_world();
    let picture = world.spawn(ChildOf(window)).id();
    world.flush();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let actor = ActorKey::from("0");
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, (200, 100), (200, 100)),
        ResolvedBalloonText::resolve_with_background(
            &geo_model(),
            (200, 100),
            DEFAULT_BALLOON_BACKGROUND,
        ),
    );
    let place = PlaceKey::balloon(&actor);
    let index = rt
        .marker_child_index(&window_children(&world, window), &place)
        .expect("差し込み口の位置");
    assert_eq!(index, 0);

    let markers = attach(&mut world, window, index, (200, 100), (0.0, 0.0));
    let owner = markers.owner();
    assert_eq!(
        window_children(&world, window),
        vec![owner, slot, picture],
        "印の面 → 文字の面 → 絵（先頭ほど手前）"
    );
    assert_eq!(
        world.get::<ChildOf>(owner).map(|c| c.parent()),
        Some(window)
    );
    assert_eq!(
        world.get::<Name>(owner).map(|n| n.as_str()),
        Some("emo-text-marker-surface")
    );
    assert!(world.get::<OwnSurface>(owner).is_some(), "描画面の持ち主");
    assert_eq!(world.get::<HitTest>(owner).copied(), Some(HitTest::none()));
    assert!(markers.nodes().is_empty());
    assert_eq!(markers.size(), (200, 100));

    markers.despawn(&mut world);
    assert_eq!(window_children(&world, window), vec![slot, picture]);
    assert!(world.get_entity(owner).is_err());
}

/// 箱が複数: 印の持ち主は各箱の文字の面の直前に挿さり、element番号の大きい順（b → a）が崩れない。
/// 箱の面を作り直す挿し位置は、手前の箱の文字の面と印の面の両方を数える。
#[test]
fn box_markers_keep_the_element_order_and_box_child_index_counts_them() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = layout();
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    rt.apply_cue(&text("0", "あ"));
    rt.apply_cue(&select("0", "b"));
    rt.apply_cue(&text("0", "い"));
    let shell = TextSlotBinding::new(slot, window, 1.0, (200, 300), (200, 300));
    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((shell, 0)))]);
    present_frame(&mut rt, &mut world, LATE).expect("提示フレーム");

    let key = |name: &str| PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(
            layout
                .placements(0)
                .iter()
                .find(|p| p.name.as_str() == name)
                .expect("箱")
                .name
                .clone(),
        ),
    };
    let (a, b) = (key("a"), key("b"));
    let text_of = |rt: &TextLayerRuntime, k: &PlaceKey| {
        rt.surfaces[k].surface.window_child().expect("箱の文字の面")
    };
    let (a_text, b_text) = (text_of(&rt, &a), text_of(&rt, &b));
    assert_eq!(window_children(&world, window), vec![slot, b_text, a_text]);

    let mut markers = Vec::new();
    for k in [&b, &a] {
        let index = rt
            .marker_child_index(&window_children(&world, window), k)
            .expect("箱の文字の面の位置");
        let m = attach(&mut world, window, index, (10, 10), (0.0, 0.0));
        markers.push(m.owner());
        rt.surfaces.get_mut(k).expect("箱の面").markers = Some(m);
    }
    let (b_mark, a_mark) = (markers[0], markers[1]);
    assert_eq!(
        window_children(&world, window),
        vec![slot, b_mark, b_text, a_mark, a_text],
        "箱ごとに印の面 → 文字の面、element番号の大きい順"
    );

    // 箱 a の面を外して作り直す: 挿し位置は b の文字の面と印の面の後ろ（3）。
    let render = rt.surfaces.remove(&a).expect("a の面");
    render.markers.expect("a の印").despawn(&mut world);
    render.surface.release(&mut world);
    let children = window_children(&world, window);
    assert_eq!(children, vec![slot, b_mark, b_text]);
    assert_eq!(rt.box_child_index(&children, &a), Some(3));
    present_frame(&mut rt, &mut world, LATE).expect("作り直しの提示");
    let a_text = text_of(&rt, &a);
    assert_eq!(
        window_children(&world, window),
        vec![slot, b_mark, b_text, a_text]
    );
}

/// 描いた矢印は 1 つにつき 1 つの節で入れ物に出て、当たりは入れ物の α ≥ 128 の画素だけ（拡大率 1）。
/// 出す矢印を空にして書き直すと、同じ回の合成で節と描画面が外れて何も当たらず、出し直すと同じ回に出る。
#[test]
fn drawn_arrow_shows_in_the_container_and_hits_only_opaque_pixels() {
    let (mut world, window, _slot) = com_world();
    let dc = record_dc(&world);
    let mut markers = attach(&mut world, window, 0, (40, 30), (0.0, 0.0));
    // 左の 1 列だけ α 100（< 0.5）、残りは α 200（≥ 0.5）。
    let mut bgra = [200u8; 4].repeat(4 * 3);
    for y in 0..3 {
        bgra[y * 16..y * 16 + 4].copy_from_slice(&[100; 4]);
    }
    let up = Arc::new(MarkerImage {
        asset: Default::default(),
        width: 4,
        height: 3,
        bgra,
    });
    let scale = ScaleContract::new(1.0, None);
    markers
        .draw(
            &mut world,
            &dc,
            &[placed(MarkerKind::Up, (2, 5), &up)],
            &scale,
        )
        .expect("描く");
    assert_eq!(markers.nodes().len(), 1, "出ている矢印 1 つにつき 1 つの節");
    assert_eq!(
        world.get::<HitTest>(markers.owner()).copied(),
        Some(HitTest::surface_alpha())
    );

    let bytes = container(&mut world, &markers);
    assert_eq!(alpha_at(&bytes, 40, 3, 6), 200, "矢印の画素が出る");
    assert_eq!(alpha_at(&bytes, 40, 2, 5), 100);
    assert_eq!(alpha_at(&bytes, 40, 1, 5), 0, "矢印の外は透明");
    assert_eq!(alpha_at(&bytes, 40, 30, 20), 0);

    assert_eq!(markers.hit(&world, (3.5, 6.5)), Some(MarkerKind::Up));
    assert_eq!(markers.hit(&world, (5.5, 7.5)), Some(MarkerKind::Up));
    assert_eq!(markers.hit(&world, (2.5, 6.5)), None, "α < 128 の画素");
    assert_eq!(markers.hit(&world, (6.5, 6.5)), None, "矢印の矩形の外");
    assert_eq!(markers.hit(&world, (3.5, 8.5)), None, "矢印の矩形の外");

    markers
        .draw(&mut world, &dc, &[], &scale)
        .expect("空で描く");
    assert!(markers.nodes().is_empty(), "矢印の節が外れる");
    assert_eq!(
        world.get::<HitTest>(markers.owner()).copied(),
        Some(HitTest::none()),
        "矢印が無ければ何も当たらない"
    );
    render_frame(&mut world);
    assert!(
        world
            .get::<SurfaceGraphics>(markers.owner())
            .is_some_and(|s| !s.is_valid()),
        "同じ回の合成で描画面が外れ、何も映らない"
    );
    assert!(matches!(markers.begin_read_back(&world), Ok(None)));
    assert_eq!(markers.hit(&world, (3.5, 6.5)), None, "矢印が無い");

    let up = [placed(MarkerKind::Up, (2, 5), &up)];
    markers
        .draw(&mut world, &dc, &up, &scale)
        .expect("出し直す");
    let bytes = container(&mut world, &markers);
    assert_eq!(
        alpha_at(&bytes, 40, 3, 6),
        200,
        "出し直した同じ回の合成で出る"
    );
    assert_eq!(markers.hit(&world, (3.5, 6.5)), Some(MarkerKind::Up));
}

/// 寸とバイト列が合わない絵（4×4 に 4 バイト）は `Err`・節も画素も当たりも描いた記録も前のまま。
#[test]
fn image_whose_size_and_bytes_disagree_is_err_and_leaves_the_surface_unchanged() {
    let (mut world, window, _slot) = com_world();
    let dc = record_dc(&world);
    let mut markers = attach(&mut world, window, 0, (40, 30), (0.0, 0.0));
    let scale = ScaleContract::new(1.0, None);
    let good = [placed(MarkerKind::Up, (2, 5), &solid(4, 3, 255))];
    markers.draw(&mut world, &dc, &good, &scale).expect("描く");
    let nodes = markers.nodes().to_vec();
    let before = container(&mut world, &markers);

    let short = Arc::new(MarkerImage {
        asset: Default::default(),
        width: 4,
        height: 4,
        bgra: vec![255; 4],
    });
    let bad = [placed(MarkerKind::Down, (20, 20), &short)];
    markers
        .draw(&mut world, &dc, &bad, &scale)
        .expect_err("寸とバイト列が合わない絵は描かない");

    assert_eq!(markers.nodes(), nodes.as_slice(), "節は前のまま");
    assert_eq!(container(&mut world, &markers), before, "画素は前のまま");
    assert!(markers.is_drawn(&good, 1.0), "描いた記録は前のまま");
    assert_eq!(markers.hit(&world, (3.5, 6.5)), Some(MarkerKind::Up));
    assert_eq!(markers.hit(&world, (21.5, 21.5)), None, "当たりは前のまま");
}

/// 拡大率 1.5: 左上 (10, 6)・4×4 の矢印は物理 px の [15, 21) × [9, 15) に描かれ、当たりも同じ所。
/// 2 つの矢印は両方とも出る（面の外へはみ出す分は面の端で切れる）。
#[test]
fn scale_one_and_a_half_places_and_sizes_the_arrows() {
    let (mut world, window, _slot) = com_world();
    let dc = record_dc(&world);
    let mut markers = attach(&mut world, window, 0, (60, 40), (0.0, 0.0));
    let image = solid(4, 4, 255);
    let scale = ScaleContract::new(1.5, None);
    markers
        .draw(
            &mut world,
            &dc,
            &[
                placed(MarkerKind::Up, (10, 6), &image),
                placed(MarkerKind::Down, (38, 24), &image),
            ],
            &scale,
        )
        .expect("描く");
    assert_eq!(markers.nodes().len(), 2);

    let bytes = container(&mut world, &markers);
    for (x, y) in [(15, 9), (20, 14), (17, 12)] {
        assert_eq!(alpha_at(&bytes, 60, x, y), 255, "({x},{y}) は矢印の内");
    }
    for (x, y) in [(14, 12), (21, 12), (17, 8), (17, 15)] {
        assert_eq!(alpha_at(&bytes, 60, x, y), 0, "({x},{y}) は矢印の外");
    }
    // 下の矢印は [57, 63) × [36, 42) で、面（60×40）の端で切れる。
    assert_eq!(alpha_at(&bytes, 60, 59, 39), 255);
    assert_eq!(alpha_at(&bytes, 60, 56, 37), 0);

    let hits: Vec<(u32, u32)> = (0..40)
        .flat_map(|y| (0..60).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            markers
                .hit(&world, (x as f32 + 0.5, y as f32 + 0.5))
                .is_some()
        })
        .collect();
    let expected: Vec<(u32, u32)> = (0..40)
        .flat_map(|y| (0..60).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            ((15..21).contains(&x) && (9..15).contains(&y))
                || ((57..60).contains(&x) && (36..40).contains(&y))
        })
        .collect();
    assert_eq!(hits, expected, "当たりは描いた所と同じ（面の端で切れる）");
}

/// 押下の届き方（押下の受け口の前提）: 印の持ち主は窓の直接の子なので、泡立ちの道は「送り手 → 窓」で、
/// 押下は窓の `OnPointerPressed`（普通のバルーンはバルーンの窓・箱はシェルの窓）が受ける。wintf は
/// 子を末尾から当てるので、矢印の下の絵が不透明ならその絵が送り手になり、絵が透けていれば印の持ち主が
/// 送り手になる。矢印の透けた画素は（絵も透けていれば）何も受けない。
#[test]
fn press_on_the_marker_container_alpha_bubbles_to_the_owning_window() {
    let (mut world, window, slot) = com_world();
    const WINDOW: (u32, u32) = (100, 50);
    world.despawn(slot);
    world
        .entity_mut(window)
        .insert((arranged(0.0, 0.0, WINDOW), HitTest::none()));
    // 絵: x ≥ 50 が不透明。製品と同じく印の面より後ろ（末尾）に並ぶ。
    let picture = spawn_picture(&mut world, WINDOW, 50);
    world.entity_mut(picture).insert(ChildOf(window));
    world.flush();

    let dc = record_dc(&world);
    let mut markers = attach(&mut world, window, 0, WINDOW, (0.0, 0.0));
    let marker = markers.owner();
    assert_eq!(window_children(&world, window), vec![marker, picture]);
    // 左の矢印は透けた絵の上、右の矢印は不透明な絵の上。左の矢印の 1 列目は透明（α 0）。
    let mut bgra = [255u8; 4].repeat(4 * 4);
    for y in 0..4 {
        bgra[y * 16..y * 16 + 4].copy_from_slice(&[0; 4]);
    }
    let left = Arc::new(MarkerImage {
        asset: Default::default(),
        width: 4,
        height: 4,
        bgra,
    });
    markers
        .draw(
            &mut world,
            &dc,
            &[
                placed(MarkerKind::Up, (10, 10), &left),
                placed(MarkerKind::Down, (70, 10), &solid(4, 4, 255)),
            ],
            &ScaleContract::new(1.0, None),
        )
        .expect("描く");
    render_frame(&mut world);

    let hit = |x: f32, y: f32| hit_test_in_window(&world, window, PointF::new(x, y));
    assert_eq!(
        hit(12.0, 12.0),
        Some(marker),
        "透けた絵の上の矢印は印の持ち主が受ける"
    );
    assert_eq!(hit(10.0, 12.0), None, "矢印の透けた画素は通す");
    assert_eq!(
        hit(72.0, 12.0),
        Some(picture),
        "不透明な絵の上では末尾の絵が先に当たる（送り手は絵）"
    );
    assert_eq!(
        build_bubble_path(&world, marker),
        vec![marker, window],
        "印の持ち主の押下は持ち主の窓へ泡立つ"
    );
    assert_eq!(build_bubble_path(&world, picture), vec![picture, window]);
}

/// `i32` の上限の近くの矢印でも、描く矩形の右端・下端があふれず、当たりの矩形
/// （`marker_span` の始まりの床〜終わりの天井）と一致する。右端・下端を別々に見る。
#[test]
fn draw_rect_near_i32_max_matches_the_hit_rect() {
    let k = 1.0;
    let scale = ScaleContract::new(k, None);
    // f32 の刻みは上限の近くで 128〜256 なので、右端が左端と別の値になる寸にする。
    let image = solid(300, 300, 255);
    let span = |at: i64, len: u32| {
        let (lo, hi) = marker_span(at, len, k);
        (lo.floor(), hi.ceil())
    };
    let near = i64::from(i32::MAX) - 200;
    // 右端だけが上限をまたぐ印と、下端だけが上限をまたぐ印。
    for at in [(near, 0), (0, near)] {
        let rect = marker_draw_rect(&placed(MarkerKind::Up, at, &image), &scale);
        let (x, y) = (span(at.0, 300), span(at.1, 300));
        assert!(rect.right > rect.left, "右端が左端より大きい: {at:?}");
        assert!(rect.bottom > rect.top, "下端が上端より大きい: {at:?}");
        assert_eq!((rect.left, rect.right), x, "横は当たりと同じ: {at:?}");
        assert_eq!((rect.top, rect.bottom), y, "縦は当たりと同じ: {at:?}");
    }
}

/// 一辺が上限を越える絵の矢印は描かないので節も当たりも持たない: その矩形の点は当たらず、矩形が重なる
/// 描けた矢印の画素は、先に並ぶ大きすぎる矢印でなく描けた矢印に当たる。
#[test]
fn over_limit_arrow_is_not_hit_even_where_it_overlaps_a_drawn_arrow() {
    let (mut world, window, _slot) = com_world();
    let dc = record_dc(&world);
    let mut markers = attach(&mut world, window, 0, (40, 30), (0.0, 0.0));
    let big = solid(super::super::present::MAX_SURFACE_SIDE + 1, 4, 255);
    let small = solid(4, 4, 255);
    let scale = ScaleContract::new(1.0, None);
    let shown = [
        placed(MarkerKind::Up, (0, 0), &big),
        placed(MarkerKind::Down, (2, 0), &small),
    ];
    markers.draw(&mut world, &dc, &shown, &scale).expect("描く");
    assert_eq!(markers.nodes().len(), 1, "描けた矢印だけが節になる");
    render_frame(&mut world);
    assert_eq!(
        markers.hit(&world, (0.5, 1.5)),
        None,
        "大きすぎる矢印だけの点"
    );
    assert_eq!(
        markers.hit(&world, (3.5, 1.5)),
        Some(MarkerKind::Down),
        "重なる点は描けた矢印"
    );
}

/// 上と下の矢印を出したまま、置き場と拡大率を変えても、印の面を作り直しても、絵は 1 枚ずつのまま。
/// 使い回した絵で描いた面は、初めて作った絵で描いた面と同じ画素になる。
#[test]
fn arrow_pictures_are_made_once_across_draws_and_rebuilt_surfaces() {
    let (mut world, window, _slot) = com_world();
    let dc = record_dc(&world);
    let (up, down) = (solid(4, 3, 200), solid(5, 4, 120));
    let pictures = Rc::new(ArrowPictures::default());
    let shown = |x| {
        [
            placed(MarkerKind::Up, (x, 5), &up),
            placed(MarkerKind::Down, (x + 9, 12), &down),
        ]
    };
    let scale = |k| ScaleContract::new(k, None);
    let surface = |world: &mut World, pictures: &Rc<ArrowPictures>| {
        attach(world, window, 0, (40, 30), (0.0, 0.0)).with_pictures(Rc::clone(pictures))
    };

    let mut markers = surface(&mut world, &pictures);
    for (x, k) in [(2, 1.0), (2, 1.0), (7, 1.0), (7, 1.5)] {
        markers
            .draw(&mut world, &dc, &shown(x), &scale(k))
            .expect("描く");
        assert_eq!(pictures.made.get(), 2, "x={x}・k={k}");
    }
    markers.despawn(&mut world);

    let mut rebuilt = surface(&mut world, &pictures);
    let mut fresh = surface(&mut world, &Rc::default());
    for markers in [&mut rebuilt, &mut fresh] {
        markers
            .draw(&mut world, &dc, &shown(2), &scale(1.5))
            .expect("描く");
    }
    assert_eq!(pictures.made.get(), 2, "面を作り直しても作らない");
    let bytes = container(&mut world, &rebuilt);
    assert_eq!(alpha_at(&bytes, 40, 5, 9), 200, "前提: 上の矢印が出ている");
    assert_eq!(
        alpha_at(&bytes, 40, 20, 20),
        120,
        "前提: 下の矢印が出ている"
    );
    assert_eq!(bytes, container(&mut world, &fresh));
}

/// 片方の絵が替わると 1 枚だけ作る。作れない絵は `Err` のまま覚えず、前の絵の覚えも壊さない。
#[test]
fn a_changed_arrow_image_makes_exactly_one_picture() {
    let (mut world, window, _slot) = com_world();
    let dc = record_dc(&world);
    let scale = ScaleContract::new(1.0, None);
    let mut markers = attach(&mut world, window, 0, (40, 30), (0.0, 0.0));
    let down = solid(4, 4, 255);
    let mut draw = |up: &Arc<MarkerImage>| {
        let shown = [
            placed(MarkerKind::Up, (2, 5), up),
            placed(MarkerKind::Down, (20, 5), &down),
        ];
        let drawn = markers.draw(&mut world, &dc, &shown, &scale).is_ok();
        let made = markers.pictures.made.get();
        let up_alpha = alpha_at(&container(&mut world, &markers), 40, 3, 6);
        (drawn, made, up_alpha)
    };
    assert_eq!(draw(&solid(4, 3, 200)), (true, 2, 200));
    let changed = solid(4, 3, 100);
    assert_eq!(draw(&changed), (true, 3, 100), "上の絵だけが替わった");
    let broken = Arc::new(MarkerImage {
        asset: Default::default(),
        width: 4,
        height: 4,
        bgra: vec![255; 4],
    });
    for _ in 0..2 {
        assert_eq!(draw(&broken), (false, 3, 100), "作れない絵は毎回 Err");
    }
    assert_eq!(draw(&changed), (true, 3, 100), "前の絵の覚えは残る");
}

/// あふれる行数の字と矢印の絵 `image` を持つ普通のバルーンを登録して提示する。
fn present_overflowing(
    rt: &mut TextLayerRuntime,
    world: &mut World,
    binding: TextSlotBinding,
    image: &Arc<MarkerImage>,
) {
    let actor = ActorKey::from("0");
    let pair = MarkerPair {
        up: Some(Arc::clone(image)),
        down: Some(Arc::clone(image)),
    };
    rt.set_balloon_markers(actor.clone(), pair);
    rt.register_actor_binding(actor, binding, &geo_model());
    overflow(rt);
    present_frame(rt, world, LATE).expect("提示");
}

fn overflow(rt: &mut TextLayerRuntime) {
    for _ in 0..8 {
        rt.apply_cue(&text("0", "あ"));
        rt.apply_cue(&instant("0", CueCommand::NewLine { ratio: 1.0 }));
    }
}

/// 場所の矢印の覚え。印の面が矢印を出し、同じ覚えを使っていることも確かめる。
fn arrows_of(rt: &TextLayerRuntime, place: &PlaceKey) -> Rc<ArrowPictures> {
    let arrows = Rc::clone(&rt.place_pictures[place].arrows);
    let markers = rt.surfaces[place].markers.as_ref().expect("印の面");
    assert_eq!(markers.nodes().len(), 1, "前提: 上の矢印だけが出ている");
    assert!(Rc::ptr_eq(&markers.pictures, &arrows));
    arrows
}

const BALLOON: (u32, u32) = (120, 40);

/// 描き手と印の面が作り直されても、矢印の絵は場所に残る。色空間が替わったときだけ 1 枚作る。
#[test]
fn a_rebuilt_painter_reuses_the_arrow_until_the_color_space_changes() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let place = balloon("0");
    let binding = TextSlotBinding::new(slot, window, 1.0, BALLOON, BALLOON);
    present_overflowing(&mut rt, &mut world, binding, &solid(10, 5, 255));
    let arrows = arrows_of(&rt, &place);
    assert_eq!(arrows.made.get(), 1);

    for (compose, made) in [(ComposeMode::U8, 1), (ComposeMode::F16, 2)] {
        let mut scaled = TextSlotBinding::new(slot, window, 1.25, physical(BALLOON, 1.25), BALLOON);
        scaled.compose = compose;
        assert!(rt.refresh_actor_binding(&place.actor, scaled, &geo_model()));
        assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を捨てた");
        present_frame(&mut rt, &mut world, LATE).expect("作り直しの提示");
        assert!(Rc::ptr_eq(&arrows_of(&rt, &place), &arrows));
        assert_eq!(arrows.made.get(), made, "{compose:?}");
    }
}

/// 場所の新しい覚えが 1 枚を作り、前の覚え `old` は手放されて（持ち手はこのテストだけ）使われていない。
fn assert_made_anew(rt: &TextLayerRuntime, place: &PlaceKey, old: &Rc<ArrowPictures>) {
    let new = arrows_of(rt, place);
    assert!(!Rc::ptr_eq(&new, old), "新しい覚え");
    assert_eq!((new.made.get(), old.made.get()), (1, 1));
    assert_eq!(Rc::strong_count(old), 1, "前の覚えを持つ者が残らない");
}

/// 装置が替わると、同じ絵でも新しい装置で作り直して出す。
#[test]
fn a_new_device_makes_the_arrow_again() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let binding = TextSlotBinding::new(slot, window, 1.0, BALLOON, BALLOON);
    present_overflowing(&mut rt, &mut world, binding, &solid(10, 5, 255));
    let place = balloon("0");
    let old = arrows_of(&rt, &place);

    insert_gpu(&mut world);
    present_frame(&mut rt, &mut world, LATE).expect("新しい装置の提示");
    assert_made_anew(&rt, &place, &old);
}

/// actor を忘れると、片付けを待つ描き手が居ても、次に出す矢印は作り直す。
#[test]
fn a_forgotten_actor_makes_the_arrow_again() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let binding = TextSlotBinding::new(slot, window, 1.0, BALLOON, BALLOON);
    let image = solid(10, 5, 255);
    present_overflowing(&mut rt, &mut world, binding, &image);
    let place = balloon("0");
    let old = arrows_of(&rt, &place);

    let scaled = TextSlotBinding::new(slot, window, 1.25, physical(BALLOON, 1.25), BALLOON);
    assert!(rt.refresh_actor_binding(&place.actor, scaled, &geo_model()));
    rt.forget_actor(&mut world, &place.actor);
    assert_eq!(rt.retired_renders.len(), 1, "前提: 退役の描き手が残る");
    present_overflowing(&mut rt, &mut world, binding, &image);
    assert_made_anew(&rt, &place, &old);
}

/// 箱の定義を入れ替えると、同じ名前の箱でも次に出す矢印は作り直す。
#[test]
fn new_box_definitions_make_the_box_arrow_again() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let image = solid(10, 5, 255);
    let pair = MarkerPair {
        up: Some(Arc::clone(&image)),
        down: Some(image),
    };
    rt.set_balloon_markers(ActorKey::from("0"), pair);
    let shell = TextSlotBinding::new(slot, window, 1.0, (200, 300), (200, 300));
    let mut show = |rt: &mut TextLayerRuntime| {
        rt.set_box_layout(&mut world, layout(), fake_resolver(), vec![]);
        rt.apply_cue(&emote("0", "0"));
        rt.apply_cue(&select("0", "a"));
        overflow(rt);
        rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((shell, 0)))]);
        present_frame(rt, &mut world, LATE).expect("提示");
    };
    show(&mut rt);
    let place = first_box_key(&rt);
    let old = arrows_of(&rt, &place);
    show(&mut rt);
    assert_made_anew(&rt, &place, &old);
}
