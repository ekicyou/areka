use std::cell::{Cell, RefCell};
use std::rc::Rc;

use areka_emo_present::EmoPresenter;
use areka_emo_present::balloon_definitions::{FaceDefinition, ScopeBalloonDefinitions};
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_emo_text::writing::WritingDirectionDecision;
use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;

use super::super::shared_test_support::wiring_with;
use super::super::test_support::{gpu_attach_world, synth_assets};
use super::super::{RuntimeWiring, balloon_target, run_attach_phase};
use super::*;
use crate::assets::build_boot_assets;
use crate::balloon_props::BalloonQuantity;
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use crate::spine::GpuPermit;

const QUANTITIES: [BalloonQuantity; 13] = [
    BalloonQuantity::Num,
    BalloonQuantity::Count,
    BalloonQuantity::ValidWidth,
    BalloonQuantity::ValidWidthInitial,
    BalloonQuantity::ValidHeight,
    BalloonQuantity::ValidHeightInitial,
    BalloonQuantity::Lines,
    BalloonQuantity::LinesInitial,
    BalloonQuantity::BaseposX,
    BalloonQuantity::BaseposY,
    BalloonQuantity::CharWidth,
    BalloonQuantity::BackgroundColor,
    BalloonQuantity::Vertical,
];

/// emo2 のバルーンを、スコープ 0 だけ縦書きにして装着する。
fn attach_emo2(balloon_author_dpi: u16) -> (GpuPermit, World, RuntimeWiring) {
    let (gpu, mut world, _gw) = gpu_attach_world();
    let mut assets = build_boot_assets(
        &emo2_root(),
        &emo2_balloon_root(),
        &[0, 1],
        96,
        balloon_author_dpi,
    )
    .expect("emo2 の資産");
    let sakura = &mut assets.balloons[0];
    let face0 = sakura.definitions.face0();
    sakura.definitions = ScopeBalloonDefinitions::single(
        0,
        FaceDefinition {
            model: face0.model.clone().with_vertical_raw(Some("1".to_owned())),
            arrows: face0.arrows.clone(),
        },
    );
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    let mut wiring = wiring_with(assets, runtime, EmoPresenter::new());
    run_attach_phase(&mut wiring, GhostSeatId::FIRST, &mut world);
    assert_eq!(
        wiring.balloon_model_scopes(),
        vec![0, 1],
        "前提: 両方を装着"
    );
    (gpu, world, wiring)
}

fn table_values(wiring: &RuntimeWiring, scope: u32) -> Vec<Option<String>> {
    QUANTITIES
        .iter()
        .map(|&q| wiring.balloon_props.scope_text(scope, q))
        .collect()
}

#[test]
fn attach_answers_every_quantity_with_each_scopes_writing_direction() {
    let (_gpu, _world, wiring) = attach_emo2(96);
    for (scope, expected) in [(0, "1"), (1, "0")] {
        let decided = WritingDirectionDecision::resolve(&wiring.balloon_models[&scope])
            .vertical_property_value()
            .to_string();
        assert_eq!(decided, expected, "前提: scope{scope} の書字方向");
        assert_eq!(
            wiring
                .balloon_props
                .scope_text(scope, BalloonQuantity::Vertical),
            Some(decided)
        );
        for (q, value) in QUANTITIES.iter().zip(table_values(&wiring, scope)) {
            assert!(value.is_some(), "scope{scope} の {q:?} が答えない");
        }
        let char_width: u32 = wiring
            .balloon_props
            .scope_text(scope, BalloonQuantity::CharWidth)
            .unwrap()
            .parse()
            .expect("整数");
        assert!(char_width > 0);
    }
}

#[test]
fn one_attach_makes_one_measuring_tool_per_font() {
    let before = TOOLS_MADE.with(Cell::get);
    let (_gpu, _world, wiring) = attach_emo2(96);
    assert_eq!(
        wiring
            .balloon_props
            .scope_text(0, BalloonQuantity::CharWidth),
        wiring
            .balloon_props
            .scope_text(1, BalloonQuantity::CharWidth),
        "前提: 両方のスコープが同じフォントで測られた"
    );
    assert_eq!(TOOLS_MADE.with(Cell::get) - before, 1);
}

#[test]
fn removing_a_scope_leaves_no_value() {
    let (_gpu, mut world, mut wiring) = attach_emo2(96);
    wiring.remove_scope(GhostSeatId::FIRST, &mut world, 1, "test");
    assert!(table_values(&wiring, 1).iter().all(Option::is_none));
    assert!(table_values(&wiring, 0).iter().all(Option::is_some));
}

#[test]
fn facts_face_size_is_the_size_handed_to_the_text_layer() {
    let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("emo2 の資産");
    let facts: Vec<_> = assets
        .balloons
        .iter()
        .map(|b| b.props.facts.faces[&0].extent)
        .collect();
    let (_gpu, _world, wiring) = attach_emo2(96);
    for (scope, extent) in facts.into_iter().enumerate() {
        let view = wiring
            .presenter
            .text_slot_view(balloon_target(scope as u32))
            .expect("文字の配置先");
        assert_eq!(view.surface_size(), extent, "scope{scope}");
    }
}

#[test]
fn the_display_scale_alone_does_not_change_the_values() {
    let (_gpu_a, _world_a, plain) = attach_emo2(96);
    let plain_scale = plain
        .presenter
        .text_slot_view(balloon_target(0))
        .unwrap()
        .scale();
    let plain_values: Vec<_> = [0, 1].map(|s| table_values(&plain, s)).into();
    drop((_world_a, plain, _gpu_a));

    let (_gpu, _world, scaled) = attach_emo2(192);
    let scaled_scale = scaled
        .presenter
        .text_slot_view(balloon_target(0))
        .unwrap()
        .scale();
    assert_ne!(plain_scale, scaled_scale, "前提: 表示の拡大率が違う");
    let scaled_values: Vec<_> = [0, 1].map(|s| table_values(&scaled, s)).into();
    assert_eq!(plain_values, scaled_values);
}

#[test]
fn a_scope_without_definitions_is_not_installed() {
    let wiring = wiring_with(
        synth_assets(&[(0, 0)]),
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        EmoPresenter::new(),
    );
    let mut source = BalloonPropsSource::default();
    source.facts.faces.insert(
        0,
        crate::balloon_face_facts::FaceFact {
            extent: (100, 100),
            dominant_color: None,
        },
    );
    source.facts.image_count = 1;
    let installed = install_scope_props(
        &wiring,
        &World::new(),
        GhostSeatId::FIRST,
        0,
        &source,
        FaceCause::Attach,
        &MeasureTools::default(),
    );
    assert_eq!(installed, None);
    assert_eq!(
        wiring.balloon_props.scope_text(0, BalloonQuantity::Num),
        None
    );
}

#[test]
fn boot_prefill_answers_everything_but_char_width() {
    let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("emo2 の資産");
    let table = BalloonPropsTable::default();
    prefill_boot_props(&table, &assets.balloons, &TextLayerConfig::default());
    for scope in [0, 1] {
        for q in QUANTITIES {
            let value = table.scope_text(scope, q);
            assert_eq!(value.is_some(), q != BalloonQuantity::CharWidth, "{q:?}");
        }
    }
}
