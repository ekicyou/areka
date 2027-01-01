//! 本番の `frame_system` を実 GPU の World で回す土台。検体のゴーストとバルーンの置き場は呼ぶ側が渡す。

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};

use areka_emo_present::{EmoPresenter, PresentCommand};
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::spawn::GhostWindows;
use bevy_ecs::world::World;
use dola::cue::{ActorKey, CueCommand, TalkCue};

use super::test_support::{dpi_world, gpu_on, zero_clock};
use super::{RuntimeWiring, frame_system};
use crate::assets::build_boot_assets;
use crate::balloon_hover::BalloonHover;
use crate::move_cue::PositionCue;
use crate::spine::GpuPermit;
use crate::talk_lifecycle::TalkLifecycleSignal;
use crate::zorder_cue::ZOrderDirective;

/// 相順の檻の World（2 スコープ窓＋偽 `WindowHandle`＋全窓 DPI 96＋実 GPU 資源）。
///
/// attach 相のゲートは `GhostWindows`＋`GraphicsCore`＋`WucGraphicsResource::is_valid()` の
/// 連言ゆえ、本番の相順を駆動するにはこの 3 点が要る。本番 UI スレッドと同じ MTA で COM を
/// 初期化する（記憶: areka WUC は MTA スレッドで動く）。実 GPU（`GraphicsCore::new()` は D3D の HARDWARE・WARP には落ちない）。
///
/// 滞在の記録（`BalloonHover`）も置く。無いと「抑止なし」へ倒れる誤りのログが観測窓へ混ざる。
///
/// 先頭は GPU の装置の許可（`GpuPermit`）。組の束縛は後のものから捨てられるので、先頭に置くと装置より後に返る。
pub fn gpu_frame_world() -> (GpuPermit, World, GhostWindows) {
    let (mut world, gw) = dpi_world();
    let gpu = gpu_on(&mut world);
    world.put_first_seat_map(BalloonHover::default());
    (gpu, world, gw)
}

/// ゴースト（`ghost`）とバルーン（`balloon`）の置き場の資産で結線資源を組む（本番の `PreparedRuntime::finish` と同じ構築点）。
pub fn boot_wiring(
    ghost: &Path,
    balloon: &Path,
    rx: areka_actor::RetainedReceiver<PresentCommand>,
    lifecycle_rx: Receiver<TalkLifecycleSignal>,
) -> RuntimeWiring {
    let assets = build_boot_assets(ghost, balloon, &[0, 1], 96, 96)
        .expect("検体の BootAssets 組立は成功する");
    RuntimeWiring::new(
        EmoPresenter::new(),
        rx,
        mpsc::channel::<PositionCue>().1,
        lifecycle_rx,
        mpsc::channel::<ZOrderDirective>().1,
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        zero_clock(),
        assets,
    )
}

/// 本番の相順を 1 フレーム分回す（`frame_system` の donor 手順をそのまま通す）。
///
/// 相を個別に呼ばないのが要点である——相順の性質を見たい檻が相を自分で並べたら、檻は自分の
/// 並べ方を検査するだけになる。
pub fn advance_frame(world: &mut World, wiring: RuntimeWiring) -> RuntimeWiring {
    world.put_first_seat_map(wiring);
    frame_system(world);
    world
        .take_first_seat_map::<RuntimeWiring>()
        .expect("frame_system は取り出した結線資源を必ず戻す")
}

/// 当該 scope へ可視グリフを流し込む（`at=0ms` 起点・注入時刻が進むほど文字がリビールされる）。
pub fn reveal_text(wiring: &RuntimeWiring, scope: u32, text: &str) {
    wiring.runtime().borrow_mut().apply_cue(&TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from(scope.to_string()),
        CueCommand::Text(text.into()),
        dola::TimeSpan::from_millis(text.chars().count() as u32 * 250),
    ));
}
