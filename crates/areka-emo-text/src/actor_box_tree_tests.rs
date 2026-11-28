//! 箱の文字の描画面の持ち主（シェルの窓の子）の檻。
//!
//! 実 GPU で箱を提示して wintf の段を回し、持ち主の部分木・重なりの順・字の矩形の当たり・片付け・
//! 送りだけのフレームの写しと画素を読む。箱の束は `actor_box_sync_tests.rs` の文面を使う。

use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::entity::Entity;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use dola::TimePoint;
use dola::time::testing::ms;
use wintf::ecs::{AlphaMaskResource, HitTest, OwnSurface, VisualDrawContent};

use super::box_sync_tests::{layout, select};
use super::test_support::{
    add_child_slot, com_world, cue, damage_row, emote, fake_resolver, field, opaque_count,
    read_container, render_frame, text, window_children,
};
use super::{TextLayerRuntime, TextSlotBinding, present_frame};
use crate::place::{PlaceKey, TextPlace};
use crate::scroll_marker::ScrollDir;
use crate::state::TextLayerConfig;

const DONE: TimePoint = TimePoint::MAX;

struct Shell {
    world: World,
    rt: TextLayerRuntime,
    window: Entity,
    slot: Entity,
    picture: Entity,
    a: PlaceKey,
    b: PlaceKey,
}

/// シェルの窓（差し込み口 → 絵）にサーフェス 0 の箱 a・b を登録し、b に `lines` 行を書いて提示する。
fn shell(lines: usize) -> Shell {
    let (mut world, window, slot) = com_world();
    let picture = add_child_slot(&mut world, window, "picture");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = layout();
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    rt.apply_cue(&text("0", "あ"));
    rt.apply_cue(&select("0", "b"));
    for i in 0..lines {
        let at = ms(1000 * i as u32);
        rt.apply_cue(&cue("0", at, CueCommand::Text(format!("{}行", i + 1))));
        if i + 1 < lines {
            rt.apply_cue(&cue("0", at + ms(500), CueCommand::NewLine { ratio: 1.0 }));
        }
    }
    let binding = TextSlotBinding::new(slot, window, 1.0, (200, 300), (200, 300));
    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((binding, 0)))]);
    present_frame(&mut rt, &mut world, DONE).expect("提示フレーム");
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
    Shell {
        a: key("a"),
        b: key("b"),
        world,
        rt,
        window,
        slot,
        picture,
    }
}

fn owner(s: &Shell, place: &PlaceKey) -> Entity {
    s.rt.surface_at(place)
        .and_then(|t| t.window_child())
        .expect("箱の文字の面")
}

fn mask_ptr(world: &World, owner: Entity) -> *const wintf::ecs::widget::bitmap_source::AlphaMask {
    world
        .get::<AlphaMaskResource>(owner)
        .and_then(AlphaMaskResource::mask)
        .expect("当たりのマスク")
}

fn mask_inside(world: &World, owner: Entity) -> usize {
    let mask = world
        .get::<AlphaMaskResource>(owner)
        .and_then(AlphaMaskResource::mask)
        .expect("当たりのマスク");
    (0..mask.height())
        .flat_map(|y| (0..mask.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| mask.is_hit(x, y))
        .count()
}

/// 箱の持ち主はシェルの窓の直接の子の描画面の持ち主で、差し込み口の直後から element番号の大きい順に
/// 並び（絵より手前）、子は送りの節 1 つだけ・その子が行の節。当たりは字の矩形のマスク。
#[test]
fn box_owner_is_a_window_child_surface_owner_with_a_scroll_node_in_element_order() {
    let mut s = shell(1);
    let (a, b) = (owner(&s, &s.a), owner(&s, &s.b));
    assert_eq!(
        window_children(&s.world, s.window),
        vec![s.slot, b, a, s.picture],
        "差し込み口 → element番号の大きい箱 → 小さい箱 → 絵"
    );
    for (name, o) in [("a", a), ("b", b)] {
        assert!(
            s.world.get::<OwnSurface>(o).is_some(),
            "箱 {name} は描画面の持ち主"
        );
        assert_eq!(
            s.world.get::<Name>(o).map(|n| n.as_str()),
            Some("emo-text-box-surface")
        );
        assert_eq!(
            s.world.get::<HitTest>(o).copied(),
            Some(HitTest::alpha_mask())
        );
        let scroll = window_children(&s.world, o);
        assert_eq!(scroll.len(), 1, "箱 {name} の子は送りの節だけ");
        let lines = window_children(&s.world, scroll[0]);
        assert!(!lines.is_empty(), "箱 {name} の送りの節の下に行の節");
        assert!(
            lines
                .iter()
                .all(|l| s.world.get::<VisualDrawContent>(*l).is_some()),
            "行の節は命令の列を持つ"
        );
    }
    render_frame(&mut s.world);
    assert!(
        opaque_count(&read_container(&s.world, b)) > 0,
        "箱 b の字が入れ物に出る"
    );
}

/// 字の矩形が変わった提示で当たりが合い、同じ矩形の提示ではマスクを作り直さない。
#[test]
fn box_hit_follows_glyph_cells_in_the_same_frame_and_keeps_the_mask_when_unchanged() {
    let mut s = shell(1);
    let b = owner(&s, &s.b);
    let before = mask_inside(&s.world, b);
    assert!(before > 0, "字の矩形は受ける");
    let ptr = mask_ptr(&s.world, b);
    present_frame(&mut s.rt, &mut s.world, DONE).expect("変化なしの提示");
    assert_eq!(
        mask_ptr(&s.world, b),
        ptr,
        "同じ矩形ならマスクを作り直さない"
    );

    s.rt.apply_cue(&cue("0", ms(20_000), CueCommand::Text("ふむ".into())));
    present_frame(&mut s.rt, &mut s.world, DONE).expect("追記の提示");
    assert!(
        mask_inside(&s.world, b) > before,
        "追記した同じ提示で当たりが増える"
    );
}

/// 箱の束の差し替えで箱の持ち主は部分木ごと消え、シェルの窓と差し込み口と絵は残る。
#[test]
fn teardown_despawns_only_the_box_subtree() {
    let mut s = shell(1);
    let b = owner(&s, &s.b);
    let scroll = window_children(&s.world, b)[0];
    let lines = window_children(&s.world, scroll);
    s.rt.set_box_layout(&mut s.world, layout(), fake_resolver(), vec![]);
    for e in [b, scroll].into_iter().chain(lines) {
        assert!(s.world.get_entity(e).is_err(), "箱の部分木 {e:?} が消える");
    }
    assert_eq!(
        window_children(&s.world, s.window),
        vec![s.slot, s.picture],
        "シェルの窓とほかの子は残る"
    );
}

/// 箱でも送りだけのフレームは描画面の写しで済み（`shift_area > 0`）、画素は同じ見える範囲を
/// 新しく付けた箱の最初の合成とバイトで一致する。
#[test]
fn box_scroll_only_frame_copies_and_matches_a_full_draw() {
    let mut s = shell(8);
    assert!(
        s.rt.has_hidden_lines_at(&s.b),
        "8 行は箱 b からあふれる前提"
    );
    // wintf の記録の行は持ち主の名前で引くので、箱 a の名前を分ける。
    let a = owner(&s, &s.a);
    s.world.entity_mut(a).insert(Name::new("box-a"));
    render_frame(&mut s.world);
    let b = owner(&s, &s.b);

    s.rt.scroll_manual_at(&s.b, ScrollDir::Older, 1);
    present_frame(&mut s.rt, &mut s.world, DONE).expect("送りだけの提示");
    let events = render_frame(&mut s.world);
    let row = damage_row(&s.world, &events, b).expect("箱の持ち主の記録の行");
    assert_eq!(row.field_str("mode"), Some("partial"), "{row:?}");
    assert!(field(row, "shift_area") > 0, "{row:?}");
    let live = read_container(&s.world, b);

    let render = s.rt.surfaces.remove(&s.b).expect("描き手");
    s.rt.retired_renders.push(render);
    present_frame(&mut s.rt, &mut s.world, DONE).expect("付け直しの提示");
    render_frame(&mut s.world);
    let full = read_container(&s.world, owner(&s, &s.b));
    assert!(opaque_count(&full) > 0);
    assert!(live == full, "写しの答えが全部描いた答えと違う");
}
