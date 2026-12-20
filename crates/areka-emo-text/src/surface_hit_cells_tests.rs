//! 箱の文字の面の当たり判定＝表示されている字の矩形の集まり の檻。
//!
//! GPU を使わない: 面の entity が装着の時に持つ当たり判定（[`box_hit_components`]）と、提示が
//! 字の矩形を入れ替える口（[`set_child_hit_cells`]）を、窓・絵・箱の 3 entity を手で組んだ World に
//! 当て、wintf の当たり判定の入口 `hit_test_in_window`（クリック透過の切り替えと窓のメッセージの
//! 振り分けが共に呼ぶ入口）で引く。座標は窓の位置 (0,0) のクライアント物理 px。

use super::*;

use wintf::ecs::{Arrangement, PointF, hit_test_in_window};

use crate::actor::test_support::{arranged, spawn_hit_window, spawn_picture};

/// シェルの窓の大きさ（物理 px）。
const WINDOW: (u32, u32) = (200, 120);
/// 箱の文字の面の左上と大きさ（物理 px）。左 80 px は絵の透明な所・右 40 px は不透明な所に掛かる。
const BOX_AT: (f32, f32) = (20.0, 20.0);
const BOX_SIZE: (u32, u32) = (120, 40);

fn cell(left: f32, top: f32, right: f32, bottom: f32) -> HitRectPx {
    HitRectPx {
        left,
        top,
        right,
        bottom,
    }
}

/// 窓（当たり判定なし）の子に、製品と同じ並び「箱 → 絵」で 2 entity を組む。返り値: (窓, 箱, 絵)。
fn shell_with_box() -> (World, Entity, Entity, Entity) {
    let mut world = World::new();
    let window = spawn_hit_window(&mut world, WINDOW);
    // 絵のマスク: x < 100 は透明（α 0）・x ≥ 100 は不透明（α 255）。
    let picture = spawn_picture(&mut world, WINDOW, 100);
    let box_entity = world
        .spawn((
            arranged(BOX_AT.0, BOX_AT.1, BOX_SIZE),
            box_hit_components(BOX_SIZE),
        ))
        .id();
    world
        .entity_mut(window)
        .add_children(&[box_entity, picture]);
    (world, window, box_entity, picture)
}

fn hit(world: &World, window: Entity, x: f32, y: f32) -> Option<Entity> {
    hit_test_in_window(world, window, PointF::new(x, y))
}

/// 装着したばかりの箱（字の矩形 0 個）は、箱の四角の中でも何も受けない（矩形全体へ縮退しない）。
#[test]
fn freshly_attached_box_receives_nothing() {
    let (world, window, box_entity, picture) = shell_with_box();
    assert_eq!(
        world.get::<HitTest>(box_entity).copied(),
        Some(HitTest::alpha_mask()),
        "箱の面の当たり判定はマスク（字の矩形の集まり）で決まる"
    );
    assert_eq!(hit(&world, window, 25.0, 25.0), None, "透明な絵の上は通す");
    assert_eq!(
        hit(&world, window, 130.0, 30.0),
        Some(picture),
        "不透明な絵の上は今までどおり絵が受ける"
    );
}

/// 字の矩形の内は、絵が透明でも受ける。字の間・字の無い所で絵が透明なら通す。絵が不透明なら
/// 今までどおり受ける。字の矩形を空にすると（`\c` など）、また通す。
#[test]
fn glyph_cells_receive_over_transparent_picture_and_gaps_pass_through() {
    let (mut world, window, box_entity, picture) = shell_with_box();
    // 面の左上を原点とする字の矩形 2 つ（20×20）。間に 20 px の隙間。
    let cells = [cell(0.0, 0.0, 20.0, 20.0), cell(40.0, 0.0, 60.0, 20.0)];
    set_child_hit_cells(&mut world, box_entity, BOX_SIZE, &cells);

    assert_eq!(
        hit(&world, window, 25.0, 25.0),
        Some(box_entity),
        "1 字目の矩形（絵は透明）"
    );
    assert_eq!(
        hit(&world, window, 65.0, 25.0),
        Some(box_entity),
        "2 字目の矩形（絵は透明）"
    );
    assert_eq!(
        hit(&world, window, 50.0, 25.0),
        None,
        "字の間の隙間（絵は透明）は通す"
    );
    assert_eq!(
        hit(&world, window, 25.0, 50.0),
        None,
        "箱の四角の中でも字の無い所（絵は透明）は通す"
    );
    assert_eq!(
        hit(&world, window, 130.0, 30.0),
        Some(picture),
        "箱の四角の中でも絵が不透明なら今までどおり受ける"
    );
    assert_eq!(hit(&world, window, 10.0, 100.0), None, "箱の外の透明な絵");
    assert_eq!(
        hit(&world, window, 150.0, 100.0),
        Some(picture),
        "箱の外の不透明な絵"
    );

    set_child_hit_cells(&mut world, box_entity, BOX_SIZE, &[]);
    assert_eq!(
        hit(&world, window, 25.0, 25.0),
        None,
        "字の矩形が無くなれば、前に字のあった所も通す"
    );
}

/// マスクの画素の内外: 矩形 `[left, right) × [top, bottom)` を外側へ丸めた画素が内。面の外へ
/// はみ出す矩形は面の端で切り、面の外の矩形は何も足さない（panic しない）。
#[test]
fn mask_rounds_cells_outward_and_clips_to_surface() {
    let mask = hit_cells_mask(
        (10, 6),
        &[
            cell(0.5, 0.5, 2.5, 1.2),
            cell(-5.0, 4.0, 1.0, 9.0),
            cell(20.0, 20.0, 30.0, 30.0),
        ],
    );
    let inside = |x, y| mask.is_hit(x, y);
    for (x, y) in [(0, 0), (2, 0), (0, 1), (2, 1), (0, 4), (0, 5)] {
        assert!(inside(x, y), "({x},{y}) は内");
    }
    for (x, y) in [(3, 0), (0, 2), (1, 4), (9, 5), (5, 3)] {
        assert!(!inside(x, y), "({x},{y}) は外");
    }
}

/// マスクの覚え: 同じ字の矩形なら焼き直さず、変われば前に退いた予備のマスクを焼き直して
/// 使い回す（2 枚を入れ替える）。当たりの答えは焼き直しのたびに新しい矩形に従う。
#[test]
fn hit_mask_cache_skips_same_cells_and_reuses_the_spare() {
    let (mut world, window, box_entity, _) = shell_with_box();
    let mut cache = HitMaskCache::default();
    let a = vec![cell(0.0, 0.0, 20.0, 20.0)];
    let b = vec![cell(40.0, 0.0, 60.0, 20.0)];
    let live = |cache: &HitMaskCache| Arc::as_ptr(cache.live.as_ref().expect("焼いたマスク"));

    cache.update(&mut world, box_entity, BOX_SIZE, a.clone());
    let first = live(&cache);
    cache.update(&mut world, box_entity, BOX_SIZE, a.clone());
    assert_eq!(live(&cache), first, "同じ矩形なら焼き直さない");

    cache.update(&mut world, box_entity, BOX_SIZE, b);
    assert_ne!(live(&cache), first, "予備がまだ無いので新しく作る");
    assert_eq!(hit(&world, window, 65.0, 25.0), Some(box_entity));
    assert_eq!(hit(&world, window, 25.0, 25.0), None);

    cache.update(&mut world, box_entity, BOX_SIZE, a.clone());
    assert_eq!(live(&cache), first, "退いた 1 枚目を焼き直して使い回す");
    assert_eq!(hit(&world, window, 25.0, 25.0), Some(box_entity));
    assert_eq!(hit(&world, window, 65.0, 25.0), None);

    cache.invalidate();
    cache.update(&mut world, box_entity, BOX_SIZE, a);
    assert_ne!(live(&cache), first, "寸が変わった後は同じ矩形でも焼き直す");
}

/// 余白つきの箱の面でも、窓の中でポインタを受ける画素が余白なしと同じ（縁をまたぐ字の矩形は文字の領域で切れ、
/// 縁の外の矩形は受けず、画素の境のごく近くの端も同じ側へ丸まる）。
#[test]
fn a_margined_box_receives_the_same_pixels_as_a_flat_one() {
    let margin = Margin {
        left: 18,
        top: 15,
        right: 30,
        bottom: 25,
    };
    let cells = [
        cell(-6.0, -4.0, 10.5, 9.25),
        cell(20.0, 12.0, 30.000002, 22.000002),
        cell(50.5, 8.0, 50.5, 18.0),
        cell(110.0, 30.0, 135.0, 55.0),
        cell(60.0, 44.0, 70.0, 54.0),
    ];
    let received = |margin: Margin| {
        let mut world = World::new();
        let window = spawn_hit_window(&mut world, WINDOW);
        let area = TextArea {
            margin,
            ..TextArea::flat(BOX_SIZE, BOX_AT)
        };
        let mut surface =
            TextSurface::attach_window_child(&mut world, window, ComposeMode::U8, "box", 0, &area)
                .expect("attach_window_child 失敗");
        surface.set_hit_cells(&mut world, cells.to_vec());
        let owner = surface.owner();
        let at = world.get::<Arrangement>(owner).expect("配置").offset;
        world
            .entity_mut(owner)
            .insert(arranged(at.x, at.y, surface.size()));
        let mut received = Vec::new();
        for y in 0..WINDOW.1 {
            for x in 0..WINDOW.0 {
                if hit(&world, window, x as f32 + 0.5, y as f32 + 0.5).is_some() {
                    received.push((x, y));
                }
            }
        }
        received
    };
    let flat = received(Margin::default());
    for at in [(20, 20), (50, 42), (70, 30), (139, 59)] {
        assert!(flat.contains(&at), "前提: {at:?} は受ける");
    }
    assert_eq!(received(margin), flat);
}

/// 窓の根の `Visual` が見えない間（不透明度・0 の軸で当たりを切った窓）は、箱の字の矩形も受けない。
/// 見えない間に挿した箱も同じ。根が見えれば、どちらも今までどおり受ける。
#[test]
fn glyph_cells_do_not_receive_while_the_window_root_is_invisible() {
    let (mut world, window, box_entity, _) = shell_with_box();
    world.entity_mut(window).insert(Visual::default());
    let glyph = [cell(0.0, 0.0, 20.0, 20.0)];
    set_child_hit_cells(&mut world, box_entity, BOX_SIZE, &glyph);
    assert_eq!(hit(&world, window, 25.0, 25.0), Some(box_entity), "較正");

    world.get_mut::<Visual>(window).unwrap().set_visible(false);
    assert_eq!(hit(&world, window, 25.0, 25.0), None);

    let late_at = (BOX_AT.0, 70.0);
    let late = TextSurface::attach_window_child(
        &mut world,
        window,
        ComposeMode::U8,
        "late",
        0,
        &TextArea::flat(BOX_SIZE, late_at),
    )
    .expect("attach_window_child 失敗")
    .window_child()
    .expect("窓の子の面は自分の entity を持つ");
    world
        .entity_mut(late)
        .insert(arranged(late_at.0, late_at.1, BOX_SIZE));
    set_child_hit_cells(&mut world, late, BOX_SIZE, &glyph);
    assert_eq!(
        hit(&world, window, 25.0, 75.0),
        None,
        "見えない間に挿した箱"
    );

    world.get_mut::<Visual>(window).unwrap().set_visible(true);
    assert_eq!(hit(&world, window, 25.0, 25.0), Some(box_entity));
    assert_eq!(hit(&world, window, 25.0, 75.0), Some(late));
}
