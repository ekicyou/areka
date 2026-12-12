//! 箱の文字の面（シェルの窓の直接の子）の装着と片付けの檻。
//!
//! World だけで組む（GPU を使わない）。

use super::*;

use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::name::Name;

use wintf::ecs::{Arrangement, GraphicsCommandList, HitTest, OwnSurface, Visual};

use crate::actor::TextSlotBinding;
use crate::actor::test_support::{spawn_reserved_slot, window_children};

/// 窓と、その直接の子 2 つ（差し込み口・絵）を組む。返り値は (window, slot, picture)。
fn spawn_window_with_slot_and_picture(world: &mut World) -> (Entity, Entity, Entity) {
    let (window, slot) = spawn_reserved_slot(world);
    let picture = world
        .spawn((Name::new("picture"), Visual::default(), ChildOf(window)))
        .id();
    world.flush();
    (window, slot, picture)
}

/// 窓の子の面は、指定の並び位置（差し込み口の直後＝1）に挿さり、字の矩形 0 個のマスクの当たり判定を持ち、
/// 物理 px の位置と大きさを持つ描画面の持ち主になる。片付けると entity が消え、窓の子の並びから外れる。
#[test]
fn window_child_is_inserted_at_index_with_empty_hit_mask_and_despawned_on_cleanup() {
    let mut world = World::new();
    let (window, slot, picture) = spawn_window_with_slot_and_picture(&mut world);

    let surface = TextSurface::attach_window_child(
        &mut world,
        window,
        ComposeMode::U8,
        "box",
        1,
        &TextArea::flat((5, 4), (12.0, 7.0)),
    )
    .expect("attach_window_child 失敗");
    let child = surface
        .window_child()
        .expect("窓の子の面は自分の entity を持つ");

    assert_eq!(
        window_children(&world, window),
        vec![slot, child, picture],
        "窓の子の面は Children の指定位置（1）へ挿さる"
    );
    assert_eq!(
        world.get::<ChildOf>(child).map(|c| c.parent()),
        Some(window),
        "窓の直接の子（差し込み口の下の子ではない・要件 3.6）"
    );

    assert_eq!(
        world.get::<HitTest>(child).copied(),
        Some(HitTest::alpha_mask()),
        "箱の面はマスク（字の矩形の集まり）で当たりを決める"
    );
    let mask = world
        .get::<wintf::ecs::AlphaMaskResource>(child)
        .and_then(wintf::ecs::AlphaMaskResource::mask)
        .expect("空のマスクを持つ（無いと wintf は矩形全体の判定へ縮退する）");
    assert_eq!(
        (mask.width(), mask.height()),
        (5, 4),
        "マスクは面と同じ物理寸"
    );
    assert!(
        (0..4).all(|y| (0..5).all(|x| !mask.is_hit(x, y))),
        "装着の時は字が無いので何も受けない"
    );

    let arr = world.get::<Arrangement>(child).expect("Arrangement がある");
    assert_eq!((arr.size.width, arr.size.height), (5.0, 4.0));
    assert_eq!((arr.offset.x, arr.offset.y), (12.0, 7.0));
    assert!(
        world.get::<OwnSurface>(child).is_some(),
        "描画面の持ち主（wintf が描画面を持たせる）"
    );
    assert!(
        world.get::<GraphicsCommandList>(child).is_none(),
        "GraphicsCommandList は持たない（背景の絵を描かない）"
    );

    surface.release(&mut world);
    assert!(
        world.get_entity(child).is_err(),
        "片付けで窓の子の entity が消える"
    );
    assert_eq!(
        window_children(&world, window),
        vec![slot, picture],
        "片付けた後の窓の子は元の並びに戻る"
    );
}

/// 余白つきの箱の面は、持ち主そのものを左上へ余白の分ずらして広げ、当たりのマスクも面と同じ寸で持つ。
/// 幅が変われば面とマスクの寸が追い、片付けると窓の子が元の並びに戻る。
#[test]
fn a_margin_widens_the_window_child_itself() {
    let mut world = World::new();
    let (window, slot, picture) = spawn_window_with_slot_and_picture(&mut world);
    let mut area = TextArea {
        margin: Margin {
            left: 3,
            top: 2,
            right: 1,
            bottom: 4,
        },
        ..TextArea::flat((5, 4), (12.5, 7.25))
    };
    let mut surface =
        TextSurface::attach_window_child(&mut world, window, ComposeMode::U8, "box", 1, &area)
            .expect("attach_window_child 失敗");
    let child = surface.window_child().expect("窓の子");
    let shape = |world: &World| {
        let a = world.get::<Arrangement>(child).expect("配置");
        let mask = world
            .get::<wintf::ecs::AlphaMaskResource>(child)
            .and_then(wintf::ecs::AlphaMaskResource::mask)
            .expect("マスク");
        (
            (a.size.width, a.size.height),
            (a.offset.x, a.offset.y),
            (mask.width(), mask.height()),
        )
    };
    assert_eq!(shape(&world), ((9.0, 10.0), (9.5, 5.25), (9, 10)));
    assert_eq!(surface.owner(), child);
    assert_eq!(surface.slot_owner(), None);
    assert_eq!((surface.size(), surface.region_size()), ((9, 10), (5, 4)));
    assert_eq!(surface.margin(), area.margin);
    assert_eq!(window_children(&world, child), vec![surface.scroll_node()]);

    surface.set_hit_cells(&mut world, Vec::new());
    area.margin.left = 6;
    surface.set_area(&mut world, &area);
    surface.set_hit_cells(&mut world, Vec::new());
    assert_eq!(
        shape(&world),
        ((12.0, 10.0), (6.5, 5.25), (12, 10)),
        "同じ矩形でも、余白が変われば面の寸で焼き直す"
    );

    surface.release(&mut world);
    assert!(world.get_entity(child).is_err());
    assert_eq!(window_children(&world, window), vec![slot, picture]);
}

/// 並び位置が子の数を超えるときは末尾へ挿さる（`surface_window_child.rs` が子の数で切り詰める）。
#[test]
fn window_child_index_past_end_is_clamped_to_last() {
    let mut world = World::new();
    let (window, slot, picture) = spawn_window_with_slot_and_picture(&mut world);

    let surface = TextSurface::attach_window_child(
        &mut world,
        window,
        ComposeMode::U8,
        "box",
        99,
        &TextArea::flat((2, 2), (0.0, 0.0)),
    )
    .expect("attach_window_child 失敗");
    let child = surface.window_child().expect("entity を持つ");
    assert_eq!(window_children(&world, window), vec![slot, picture, child]);
}

/// 窓の entity が居ないときは panic せず `Device` の誤りを返し、子を作らない（log-first）。
#[test]
fn window_child_attach_fails_without_panic_when_window_missing() {
    let mut world = World::new();
    let window = world.spawn_empty().id();
    world.despawn(window);
    let before = world.query::<Entity>().iter(&world).count();

    let err = TextSurface::attach_window_child(
        &mut world,
        window,
        ComposeMode::U8,
        "box",
        0,
        &TextArea::flat((2, 2), (0.0, 0.0)),
    )
    .err()
    .expect("窓が居なければ Err");
    assert!(matches!(err, TextLayerError::Device { .. }), "{err:?}");
    assert_eq!(
        world.query::<Entity>().iter(&world).count(),
        before,
        "子の entity を残さない"
    );
}

/// 差し込み口へ装着した面は窓の子を持たない（片付けの対象は窓の子の面だけ）。
#[test]
fn slot_attached_surface_has_no_window_child() {
    let mut world = World::new();
    let (window, slot, _picture) = spawn_window_with_slot_and_picture(&mut world);
    let binding = TextSlotBinding::new(slot, window, 1.0, (10, 8), (10, 8));
    let surface = crate::surface::TextSurface::attach(
        &mut world,
        &binding,
        &TextArea::flat((2, 2), (0.0, 0.0)),
    )
    .expect("attach 失敗");
    assert_eq!(surface.window_child(), None);
}
