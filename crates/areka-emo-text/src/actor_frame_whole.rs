//! 文字の提示のフレームの全体の鍵（提示の答えを左右する入力が前のフレームと同じなら抜ける門）。
//!
//! 鍵は場所ごとの入力の並びと、場所によらない入力（片付けの残り・装置と WUC の資源の世代）。
//! 前のフレームが失敗なく終わったときだけ持ち主の欄に上書きして持ち、次のフレームの初めに借用で
//! 比べる。失敗や未解決の場所のあったフレームの後は門を閉じる（毎フレーム試し直す道を変えない）。
//!
//! **提示が読む値を足したら鍵にも足す**（足し忘れると前の答えを見せ続ける）。

use std::borrow::Cow;
use std::sync::Arc;

use areka_emo_present::balloon_marker::MarkerImage;
use bevy_ecs::change_detection::Tick;
use bevy_ecs::prelude::World;
use wintf::ecs::{Arrangement, GraphicsCore, WucGraphicsResource};

use crate::place::{PlaceKey, TextPlace};
use crate::scroll_marker::PlaceScroll;

use super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, scroll};
use super::{FrameKey, fade, frame_key};

/// フレームの全体の鍵（[`TextLayerRuntime`] の欄に上書きして持つ）。
#[derive(Default)]
pub(crate) struct FrameWholeKey {
    /// 前のフレームが失敗も未解決の場所もなく終わったか（偽なら次のフレームは門を通らない）。
    settled: bool,
    globals: Globals,
    places: Vec<PlaceFrame<'static>>,
}

/// 場所によらない入力。
#[derive(Clone, Copy, Default, PartialEq)]
struct Globals {
    /// 片付けの残り（差し込み口から外す描き手の数）。
    retired: usize,
    /// 装置の世代（`GraphicsCore` の変わった時刻）。
    graphics: Option<Tick>,
    /// WUC の資源の変わった時刻（作れなかった面の試し直しの鍵）。
    wuc: Option<Tick>,
}

/// 1 場所の入力。
#[derive(Clone, PartialEq)]
struct PlaceFrame<'a> {
    place: Cow<'a, PlaceKey>,
    binding: Option<TextSlotBinding>,
    /// 差し込み口が見えるか（隠れている間は矢印を出さない）。
    slot_visible: Option<bool>,
    input: Option<Cow<'a, ResolvedBalloonText>>,
    origin: (f32, f32),
    limit: Option<(f32, f32)>,
    frame: Option<FrameKey>,
    scroll: Option<PlaceScroll>,
    /// 出しうる矢印の絵（上・下）。
    markers: [Option<Cow<'a, Arc<MarkerImage>>>; 2],
    render: Option<RenderFrame>,
    boxed: Option<BoxFrame>,
    /// 途中の字（薄れている字・動いている字）があればそのフレームの時刻（途中の間は毎フレーム提示する）。
    fade: Option<dola::TimePoint>,
}

/// 描き手の状態のうち、提示の外で替わりうるもの。
#[derive(Clone, Copy, PartialEq)]
struct RenderFrame {
    /// 配置の覚えを持つか（持たない描き手は付け直された直後）。
    memo: bool,
    /// 消去の要求（片付けの残り）。
    clear_pending: bool,
    /// 区画の置き場と寸（提示が毎フレーム合わせ直していた値）。
    arrangement: Option<Arrangement>,
}

/// 箱の場所だけが読む入力（文字の出ている箱の写しの材料）。
#[derive(Clone, Copy, PartialEq)]
struct BoxFrame {
    shown: bool,
    element: Option<u32>,
    size: Option<(u32, u32)>,
}

impl PlaceFrame<'_> {
    fn into_owned(self) -> PlaceFrame<'static> {
        PlaceFrame {
            place: Cow::Owned(self.place.into_owned()),
            binding: self.binding,
            slot_visible: self.slot_visible,
            input: self.input.map(|i| Cow::Owned(i.into_owned())),
            origin: self.origin,
            limit: self.limit,
            frame: self.frame,
            scroll: self.scroll,
            markers: self.markers.map(|m| m.map(|m| Cow::Owned(m.into_owned()))),
            render: self.render,
            boxed: self.boxed,
            fade: self.fade,
        }
    }
}

fn globals(runtime: &TextLayerRuntime, world: &World) -> Globals {
    Globals {
        retired: runtime.retired_renders.len(),
        graphics: world
            .get_resource_change_ticks::<GraphicsCore>()
            .map(|t| t.changed),
        wuc: world
            .get_resource_change_ticks::<WucGraphicsResource>()
            .map(|t| t.changed),
    }
}

/// 提示する普通のバルーンの場所（中身か既に作った供給面のどちらかがある場所）。
pub(super) fn balloon_places(runtime: &TextLayerRuntime) -> impl Iterator<Item = PlaceKey> + '_ {
    runtime
        .state
        .actors()
        .map(|(key, state)| (PlaceKey::balloon(key), state))
        .filter(|(place, state)| !state.items().is_empty() || runtime.surfaces.contains_key(place))
        .map(|(place, _)| place)
}

/// 場所の今の入力。提示する場所でなければ `None`。
fn place_frame<'a>(
    runtime: &'a TextLayerRuntime,
    world: &World,
    place: &'a PlaceKey,
    frame_now: dola::TimePoint,
) -> Option<PlaceFrame<'a>> {
    let member = match &place.place {
        TextPlace::Balloon => runtime
            .state
            .place_state(place)
            .is_some_and(|s| !s.items().is_empty() || runtime.surfaces.contains_key(place)),
        TextPlace::Box(_) => runtime.box_sites.contains_key(place),
    };
    if !member {
        return None;
    }
    let binding = runtime.routing.get(place).copied();
    let render = runtime.surfaces.get(place).map(|r| RenderFrame {
        memo: r.frame_memo.is_some(),
        clear_pending: r.executor.clear_pending(),
        arrangement: world
            .get::<Arrangement>(r.surface.slot_owner().unwrap_or(r.surface.owner()))
            .copied(),
    });
    let boxed = match &place.place {
        TextPlace::Balloon => None,
        TextPlace::Box(name) => Some(BoxFrame {
            shown: runtime.box_still_shown(place),
            element: runtime.box_sites.get(place).map(|site| site.element),
            size: runtime.box_layout.def(name).map(|def| def.size),
        }),
    };
    let slot_visible = fade::slot_visible(runtime, world, place);
    Some(PlaceFrame {
        place: Cow::Borrowed(place),
        binding,
        slot_visible,
        input: runtime.layout_input.get(place).map(Cow::Borrowed),
        origin: runtime.box_origin(place),
        limit: binding.map(|b| runtime.image_limit(place, &b)),
        frame: frame_key(runtime, place, frame_now),
        scroll: runtime.scrolls.get(place).cloned(),
        markers: scroll::marker_images(&runtime.balloon_markers, &runtime.box_markers, place)
            .map(|m| m.map(Cow::Borrowed)),
        render,
        boxed,
        fade: fade::gate_time(runtime, place, slot_visible, frame_now),
    })
}

/// 提示の答えを左右する入力が前のフレームの鍵と同じか（借用で比べ、確保しない）。
pub(super) fn unchanged(
    runtime: &TextLayerRuntime,
    world: &World,
    frame_now: dola::TimePoint,
) -> bool {
    #[cfg(test)]
    if runtime.frame_gate_off {
        return false;
    }
    let key = &runtime.frame_whole;
    key.settled
        && key.globals == globals(runtime, world)
        && balloon_places(runtime).count() + runtime.box_sites.len() == key.places.len()
        && key.places.iter().all(|stored| {
            place_frame(runtime, world, &stored.place, frame_now).is_some_and(|now| *stored == now)
        })
}

/// フレームの終わりに鍵を上書きする。`settled` が偽なら門を閉じる。
pub(super) fn record(
    runtime: &mut TextLayerRuntime,
    world: &World,
    places: &[PlaceKey],
    frame_now: dola::TimePoint,
    settled: bool,
) {
    let mut key = std::mem::take(&mut runtime.frame_whole);
    key.places.clear();
    key.settled = settled;
    if settled {
        key.globals = globals(runtime, world);
        key.places.extend(
            places
                .iter()
                .filter_map(|p| place_frame(runtime, world, p, frame_now))
                .map(PlaceFrame::into_owned),
        );
    }
    runtime.frame_whole = key;
}
