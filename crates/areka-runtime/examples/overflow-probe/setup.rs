//! emo2 のキャラクターの窓を 1 枚だけ組む準備と、窓を閉じて終わる口。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use bevy_ecs::prelude::*;
use sample_ghost_kit::SampleRoot;

use areka_emo_present::EmoPresenter;
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_placement::DefaultSurfaces;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::resolver::Anchor;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_placement::seat_windows::put_seat_state;
use areka_placement::spawn::{GhostWindowMarker, spawn_ghost_windows};
use areka_runtime::assets::{build_boot_assets_with_shell, read_ghost_compose_mode};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::talk_clock::TalkClock;
use wintf::ecs::pointer::OnPointerPressed;
use wintf::ecs::window::{OnFilesDropped, OnKeyDown, StayOnTop};
use wintf::ecs::{ShowWithoutActivation, WindowHidden};

use super::drive::{Probe, on_drop, on_key, on_press};
use super::script::Step;

/// 準備を行う。失敗したら理由を記録して終わる。
pub(super) fn build(world: &mut World, steps: Option<Vec<Step>>) {
    if let Err(e) = try_build(world, steps) {
        tracing::error!("overflow-probe: 準備に失敗: {e}");
        close(world);
    }
}

fn try_build(
    world: &mut World,
    steps: Option<Vec<Step>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let sample = SampleRoot::acquire("emo2")?;
    let ghost_root = sample.folder().to_path_buf();
    let balloon_root = sample.balloon("emo2-kakukaku")?.to_path_buf();

    let mut prepared = areka_placement::prepare_ghost_windows(&ghost_root, &balloon_root)?;
    let mut assets = build_boot_assets_with_shell(
        &ghost_root,
        &balloon_root,
        &[0],
        prepared.author_dpi.shell,
        prepared.author_dpi.balloon,
        None,
        &areka_emo_present::shell_locator::NoLocator,
        &DefaultSurfaces::builtin(),
        read_ghost_compose_mode(&ghost_root),
    )?;
    let shell = assets.shells.pop().ok_or("スコープ 0 のシェルが無い")?;

    prepared.placements.retain(|p| p.scope == 0);
    for p in &mut prepared.placements {
        // 画面の下端へ戻されると、モニタの境へ置けない。
        p.anchor = Anchor::Free;
    }

    world.insert_resource(areka_placement::follow::MonitorSnapshot::from_monitors(
        &wintf::ecs::window::monitor::enumerate_monitors(),
    ));
    let name = prepared.titles.title(0).to_string();
    let names = GhostSeatNames {
        name: name.clone(),
        sakura_name: name,
    };
    let (seat, _) = GhostSeatIndex::allocate(world, names);
    put_seat_state(world, seat, DisplayScaling::default());
    let windows = spawn_ghost_windows(world, seat, &prepared.placements, &prepared.titles);
    let (Some(window), Some(balloon)) = (windows.char_window(0), windows.balloon_window(0)) else {
        return Err("スコープ 0 の窓が無い".into());
    };
    world.entity_mut(balloon).insert(WindowHidden);
    world.entity_mut(window).insert((
        ShowWithoutActivation,
        StayOnTop,
        OnKeyDown(on_key),
        OnPointerPressed(on_press),
        OnFilesDropped(on_drop),
    ));

    // 台本を受けないので、送り手は置かない。
    let wiring = RuntimeWiring::new(
        EmoPresenter::new(),
        areka_actor::retained_channel().1,
        mpsc::channel().1,
        mpsc::channel().1,
        mpsc::channel().1,
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        TalkClock::new(Arc::new(dola::now)),
        assets,
    );
    world.insert_non_send(Probe::new(
        wiring,
        seat,
        window,
        shell,
        prepared.author_dpi.shell,
        steps.unwrap_or_default(),
    ));
    Ok(())
}

/// 窓を全部閉じて終わる。
pub(super) fn close(world: &mut World) {
    let windows: Vec<Entity> = world
        .query_filtered::<Entity, With<GhostWindowMarker>>()
        .iter(world)
        .collect();
    for window in windows {
        world.despawn(window);
    }
    match world.get_non_send::<wintf::AppExit>() {
        Some(exit) => exit.request_exit(),
        None => tracing::error!("overflow-probe: 終了の受け口が無い"),
    }
}
