//! 倍率の変わりの相を本番の相順で回す檻。検体のゴーストとバルーンの置き場は呼ぶ側が渡す。

use std::path::Path;
use std::sync::mpsc;

use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::PresentCommand;
use areka_kanade::KanadeMsg;
use areka_placement::spawn::GhostWindows;
use bevy_ecs::world::World;
use wintf::ecs::DPI;

use super::RuntimeWiring;
use super::gpu_cage_test_support::{advance_frame, boot_wiring, gpu_frame_world};
use super::scale_notice::ScaleEventSeam;
use crate::scope_scale::scaling_text;
use crate::spine::GpuPermit;
use crate::talk_lifecycle::TalkLifecycleSignal;
use crate::target_map::{TargetWindow, shell_target};

/// 檻: GPU の World・runtime の結線・表示の指令の送出端。
pub struct Cage {
    pub world: World,
    wiring: Option<RuntimeWiring>,
    pub present_tx: areka_actor::RetainedSender<PresentCommand>,
    _lifecycle_tx: mpsc::Sender<TalkLifecycleSignal>,
    gw: GhostWindows,
    /// GPU の装置の許可。欄は宣言の順に落ちるので、最後に置いて装置の世界より後に返す。
    _gpu: GpuPermit,
}

impl Cage {
    /// ゴースト（`ghost`）とバルーン（`balloon`）の置き場の資産で組み、全窓の DPI を `dpi` にした檻（まだ 1 フレームも回さない）。
    pub fn with_samples(ghost: &Path, balloon: &Path, dpi: u16) -> Self {
        let (gpu, mut world, gw) = gpu_frame_world();
        for scope in gw.scopes().collect::<Vec<_>>() {
            for e in [
                gw.char_window(scope).expect("char 窓がある"),
                gw.balloon_window(scope).expect("balloon 窓がある"),
            ] {
                world.entity_mut(e).insert(DPI::from_dpi(dpi, dpi));
            }
        }
        let (present_tx, present_rx) = areka_actor::retained_channel::<PresentCommand>();
        let (lifecycle_tx, lifecycle_rx) = mpsc::channel::<TalkLifecycleSignal>();
        let wiring = boot_wiring(ghost, balloon, present_rx, lifecycle_rx);
        Self {
            world,
            wiring: Some(wiring),
            present_tx,
            _lifecycle_tx: lifecycle_tx,
            gw,
            _gpu: gpu,
        }
    }

    /// 継ぎ目を入れ、その受信端を返す。
    pub fn seam(&mut self) -> mpsc::Receiver<KanadeMsg> {
        let (tx, rx) = mpsc::channel();
        self.world.insert_resource(ScaleEventSeam(tx));
        rx
    }

    /// 本番の相順を 1 フレーム回す。
    pub fn frame(&mut self) {
        let wiring = self.wiring.take().expect("結線は檻が持つ");
        self.wiring = Some(advance_frame(&mut self.world, wiring));
    }

    /// scope 0 のシェルへ面 0 の表示を送る（次のフレームの drain が適用する）。
    pub fn show_shell(&self) {
        self.present_tx
            .send(PresentCommand::ShowSurface {
                target: shell_target(0),
                surface_id: 0,
                binds: BindSet::default(),
                pattern: PatternState::default(),
                reply: None,
            })
            .expect("受信端は結線資源が保持している");
    }

    /// scope 0 のシェルの窓の DPI を替える。
    pub fn set_shell_dpi(&mut self, dpi: u16) {
        let window = self.gw.char_window(0).expect("char 窓がある");
        self.world
            .entity_mut(window)
            .insert(DPI::from_dpi(dpi, dpi));
    }

    /// 表の scope 0 のシェルの `scaling` の文字（行が無ければ `None`）。
    pub fn shell_scaling(&self) -> Option<String> {
        let table = self.wiring.as_ref().expect("結線").scope_scale_table();
        table
            .get(0, TargetWindow::Shell)
            .map(|v| scaling_text(v.ratio, v.tag))
    }

    /// 装着し、scope 0 のシェルを表示した（倍率が初めて決まった）ところまで回す。
    pub fn boot_and_show_shell(&mut self) {
        self.frame();
        self.show_shell();
        self.frame();
    }
}
