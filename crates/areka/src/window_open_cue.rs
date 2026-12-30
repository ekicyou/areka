//! 台本の `\![open,readme]`・`\![open,configurationdialog,ID]` を受け、説明書と設定の窓を開く。

use areka_ghost::sink::{BootCueSink, BootKey};
use areka_input::input_slot::InputSlot;
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_session::ghost_switch::drain_change_requests;
use areka_session::readme::drain_readme_requests;
use areka_session::readme::readme_cue::{WindowOpen, classify_window_open};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use dola::cue::TalkCue;
use tracing::warn;
use wintf::ecs::Input;

use crate::menu::readme_window;
use crate::seat_cues::{self, BootSender, Unsent};
use crate::settings;

/// 台本の説明書の要求の綴り（記録の `tag`）。
const SCRIPT_README_TAG: &str = "\\![open,readme]";

/// 窓を開く 2 つの綴りだけを受ける受け口（ほかの cue の読み飛ばしと断りは areka-session の受け口が記録する）。
pub(crate) struct WindowOpenCueSink {
    tx: BootSender<WindowOpen>,
}

impl WindowOpenCueSink {
    pub(crate) fn new(tx: BootSender<WindowOpen>) -> Self {
        Self { tx }
    }
}

impl BootCueSink for WindowOpenCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.tx.clone()))
    }

    fn bind_boot(&mut self, boot: BootKey) {
        self.tx.bind_boot(boot);
    }
}

impl dola::cue::CueSink for WindowOpenCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let Some((name, params)) = cue.command.as_command_carrier() else {
            return;
        };
        let request = match classify_window_open(name, &params) {
            None => return,
            Some(Err(arguments)) => {
                warn!(
                    target: "areka_session::readme::readme_cue",
                    event = "readme_cue_unsupported",
                    arguments = ?arguments,
                    "[readme] 引数付きの説明書タグは語彙のみのため何もしない"
                );
                return;
            }
            Some(Ok(request)) => request,
        };
        // 鍵の無い送り口は、送り口が記録する。
        if let Err(Unsent::Closed(_)) = self.tx.send(request) {
            warn!(
                target: "areka_session::readme::readme_cue",
                event = "readme_cue_send_failed",
                "[readme] 開く系の要求を送り出せなかった（受信端が閉じている）"
            );
        }
    }
}

/// 受け口と取り出しの系を登録する（`register_body` から）。
///
/// 切替と読み直しの取り出しより後に走らせる。同じ刻みに席を据え直したら前の要求は捨て、読み直したら新しい置き場を開く。
pub(crate) fn register(world: &mut World) {
    let sink = WindowOpenCueSink::new(seat_cues::open(world));
    world
        .get_resource_or_init::<ScriptCueSinks>()
        .register(Box::new(sink));
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain
            .after(InputSlot::AfterBalloonLeave)
            .after(drain_change_requests)
            .before(drain_readme_requests),
    );
}

/// 届いている要求を全部取り出し、窓を開く。
pub(crate) fn drain(world: &mut World) {
    for (seat, request) in seat_cues::take::<WindowOpen>(world) {
        match request {
            WindowOpen::Readme => readme_window::show_readme(world, seat, SCRIPT_README_TAG),
            WindowOpen::Settings { id } => settings::open_from_script(world, seat, id.as_deref()),
        }
    }
}

#[cfg(test)]
#[path = "window_open_cue_tests.rs"]
mod tests;
