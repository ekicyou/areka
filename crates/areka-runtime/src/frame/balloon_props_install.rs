//! バルーンのプロパティの表へ面ごとの値を入れる UI スレッドの書き手と、起動のスコープの先入れ。

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use bevy_ecs::world::World;
use tracing::{debug, error, warn};
use wintf::ecs::GraphicsCore;

use areka_emo_present::balloon_definitions::ScopeBalloonDefinitions;
use areka_emo_text::draw::{DWriteMetrics, ResolvedFont};
use areka_emo_text::layout::GlyphMetrics;
use areka_emo_text::state::TextLayerConfig;
use areka_emo_text::writing::WritingMode;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};

use super::balloon_face::FaceCause;
use super::{BalloonScopeAssets, RuntimeWiring};
use crate::balloon_face_facts::BalloonPropsSource;
use crate::balloon_props::BalloonPropsTable;
use crate::balloon_props_derive::{MeasureAdvance, derive_face_props};

/// 面ごとの値を導いて表へ入れ、名前の値も入れる。表が採った面を返す（入れなかったら None）。
/// `tools` は 1 回の装着（または切り替え）のスコープ全部で使い回す測りの道具。
pub(super) fn install_scope_props(
    wiring: &RuntimeWiring,
    world: &World,
    seat: GhostSeatId,
    scope: u32,
    source: &BalloonPropsSource,
    cause: FaceCause,
    tools: &MeasureTools,
) -> Option<u32> {
    let ghost = seat_ghost_name(world, seat);
    let Some(definitions) = wiring.balloon_definitions.get(&scope) else {
        error!(
            seat = %seat,
            ghost,
            scope,
            "balloon_props: 面の定義の束が無いスコープには値を入れない"
        );
        return None;
    };
    let core = world.get_resource::<GraphicsCore>();
    let config = &wiring.line_config;
    let selected = install_derived(
        &wiring.balloon_props,
        scope,
        definitions,
        source,
        config,
        &|font, text| tools.advance(core, config, font, text),
    );
    debug!(
        event = "balloon_props_installed",
        seat = %seat,
        ghost,
        scope,
        faces = source.facts.faces.len(),
        selected,
        cause = ?cause,
        "balloon_props: 面ごとの値を表へ入れた"
    );
    selected
}

/// スコープの値を表から忘れる（外す・足すのに失敗した・作成待ちを取り消した時）。
pub(super) fn forget_scope_props(
    wiring: &RuntimeWiring,
    world: &World,
    seat: GhostSeatId,
    scope: u32,
) {
    wiring.balloon_props.forget(scope);
    debug!(
        event = "balloon_props_forgotten",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        "balloon_props: スコープの値を表から忘れた"
    );
}

/// 起動のスコープぶんを実行系を起こす前に表へ入れる（起動の最初の台本が装着より先に流れ得るため）。
/// 半角 1 字の幅は DirectWrite が要るので装着の時に足し、それまでは値なし。
pub(crate) fn prefill_boot_props(
    table: &BalloonPropsTable,
    balloons: &[BalloonScopeAssets],
    config: &TextLayerConfig,
) {
    for balloon in balloons {
        let selected = install_derived(
            table,
            balloon.scope,
            &balloon.definitions,
            &balloon.props,
            config,
            &|_, _| None,
        );
        debug!(
            event = "balloon_props_installed",
            scope = balloon.scope,
            faces = balloon.props.facts.faces.len(),
            selected,
            cause = "boot",
            "balloon_props: 起動のスコープの値を先に表へ入れた"
        );
    }
}

fn install_derived(
    table: &BalloonPropsTable,
    scope: u32,
    definitions: &ScopeBalloonDefinitions,
    source: &BalloonPropsSource,
    config: &TextLayerConfig,
    measure: MeasureAdvance<'_>,
) -> Option<u32> {
    let faces: BTreeMap<_, _> = source
        .facts
        .faces
        .iter()
        .map(|(&face, fact)| {
            let model = &definitions.for_face(face).model;
            (face, derive_face_props(model, fact, config, measure))
        })
        .collect();
    let selected = table.install(scope, faces, source.facts.image_count);
    table.set_names(Arc::clone(&source.names));
    selected
}

type FontKey = (String, Vec<String>, u32);

/// 横書きの書式で半角の字を測る道具の控え。道具はフォント（候補の列と高さ）ごとに 1 度だけ作り、
/// 作れないときの警告も控え 1 つにつき 1 回。
#[derive(Default)]
pub(super) struct MeasureTools {
    tools: RefCell<HashMap<FontKey, Option<DWriteMetrics>>>,
    warned: Cell<bool>,
}

#[cfg(test)]
thread_local! {
    static TOOLS_MADE: Cell<usize> = const { Cell::new(0) };
}

impl MeasureTools {
    fn advance(
        &self,
        core: Option<&GraphicsCore>,
        config: &TextLayerConfig,
        font: &ResolvedFont,
        text: &str,
    ) -> Option<f32> {
        let key = (
            font.name.clone(),
            font.fallback_chain.clone(),
            font.height.to_bits(),
        );
        let mut tools = self.tools.borrow_mut();
        let tool = tools
            .entry(key)
            .or_insert_with(|| self.make_tool(core, config, font));
        tool.as_ref().map(|m| m.advance(text, font.height))
    }

    fn make_tool(
        &self,
        core: Option<&GraphicsCore>,
        config: &TextLayerConfig,
        font: &ResolvedFont,
    ) -> Option<DWriteMetrics> {
        #[cfg(test)]
        TOOLS_MADE.with(|n| n.set(n.get() + 1));
        let made = match core.and_then(GraphicsCore::dwrite_factory) {
            Some(factory) => DWriteMetrics::new(
                factory.as_interface::<crate::bindings::IDWriteFactory2>(),
                font,
                WritingMode::HorizontalTb,
                config,
            )
            .map_err(|e| e.to_string()),
            None => Err("dwrite_factory が無い".to_owned()),
        };
        made.inspect_err(|reason| {
            if !self.warned.replace(true) {
                warn!(
                    font = %font.name,
                    reason,
                    "balloon_props: 半角の字の測りの道具を作れないので char_width は値なし"
                );
            }
        })
        .ok()
    }
}

#[cfg(test)]
#[path = "balloon_props_install_tests.rs"]
mod tests;
