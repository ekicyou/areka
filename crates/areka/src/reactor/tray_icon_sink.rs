//! 通知領域のアイコンを差し替えるタグ（`\![set,tasktrayicon,…]`）の受け口。

use areka_ghost::sink::{BootCueSink, BootKey};
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_runtime::tray_icon_cue::{TagRefusal, TrayIconCue, parse_tray_icon};
use areka_talk::{ScriptOrigin, TalkId, TalkMeta, TalkRunner};
use bevy_ecs::world::World;
use dola::cue::TalkCue;
use tracing::{debug, info, warn};

use crate::seat_cues::{self, BootSender, Unsent};

/// 差し替えのタグを拾い、実行したゴーストを添えて送る受け口。
pub(crate) struct TrayIconCueSink {
    tx: BootSender<TrayIconCue>,
    runner: TalkRunner,
}

impl TrayIconCueSink {
    pub(crate) fn new(tx: BootSender<TrayIconCue>) -> Self {
        Self {
            tx,
            runner: TalkRunner::default(),
        }
    }
}

impl BootCueSink for TrayIconCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.tx.clone()))
    }

    fn bind_boot(&mut self, boot: BootKey) {
        self.tx.bind_boot(boot);
    }

    fn begin_talk(&mut self, _talk_id: TalkId, _origin: ScriptOrigin, meta: &TalkMeta) {
        self.runner = meta.runner.clone();
    }
}

impl dola::cue::CueSink for TrayIconCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let carrier = cue.command.as_command_carrier();
        let Some(("set", ["tasktrayicon", args @ ..])) =
            carrier.as_ref().map(|(name, params)| (*name, &params[..]))
        else {
            debug!(
                event = "tray_icon_tag_skip",
                command = cue.command.kind(),
                "[tray_icon] 担当外の cue を読み飛ばす"
            );
            return;
        };
        let ghost = self.runner.name.as_str();
        let tag = match parse_tray_icon(args) {
            Ok(tag) => tag,
            Err(refusal) => {
                let (reason, arg) = match refusal {
                    TagRefusal::NoFileField => ("no_file_field", ""),
                    TagRefusal::OptionInFileField(arg) => ("option_in_file_field", arg),
                };
                warn!(
                    event = "tray_icon_tag_refused",
                    ghost,
                    reason,
                    arg,
                    "[tray_icon] ファイル名の欄が無いか指定なので、アイコンを替えない"
                );
                return;
            }
        };
        if let Some(arg) = tag.text_option {
            warn!(
                event = "tray_icon_tag_option_as_text",
                ghost, arg, "[tray_icon] テキストの欄の指定は文言に出さない"
            );
        }
        if !tag.playback.is_empty() {
            info!(
                event = "tray_icon_tag_playback_ignored",
                ghost,
                options = ?tag.playback,
                "[tray_icon] 再生の指定は働かせず、絵を動かさない"
            );
        }
        if !tag.extra.is_empty() {
            warn!(
                event = "tray_icon_tag_extra_ignored",
                ghost,
                args = ?tag.extra,
                "[tray_icon] 余りの引数は読まない"
            );
        }
        let sent = self.tx.send(TrayIconCue {
            directive: tag.directive,
            runner: self.runner.clone(),
        });
        // 鍵の無い送り口は、送り口が記録する。
        if let Err(Unsent::Closed(_)) = sent {
            warn!(
                event = "tray_icon_tag_send_failed",
                ghost, "[tray_icon] 差し替えの頼みを送り出せなかった（受信端が閉じている）"
            );
        }
    }
}

/// 受け端を開き、受け口を登録する。
pub(super) fn register(world: &mut World) {
    let sink = TrayIconCueSink::new(seat_cues::open(world));
    world
        .get_resource_or_init::<ScriptCueSinks>()
        .register(Box::new(sink));
}

#[cfg(test)]
#[path = "tray_icon_sink_tests.rs"]
mod tests;
