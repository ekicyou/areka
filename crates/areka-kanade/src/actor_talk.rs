//! 殻が再生の側へトークの指示を送る口。

use std::sync::mpsc::Sender;

use crate::talk::TalkCommand;

/// talk 再生系へ [`TalkCommand`] を送出する**唯一の実行点**。
///
/// 送出失敗（sakura／中継の切断）は `error!`（event=`talk_command_send_failed`）を残したうえで
/// **運行を継続する**——当該指示は不成立（起動なら talk が起きず TalkDone も来ない・解決なら
/// バリアが解けない）だが、選択・再生の失敗でゴーストを終了させないという既存の起動失敗規律と
/// 同一の扱いである。
/// 種別は `kind` フィールドで区別でき、沈黙の失敗経路は持たない。
pub(crate) fn send_talk_command(sakura: &Sender<TalkCommand>, command: TalkCommand) {
    let (kind, talk_id) = match &command {
        TalkCommand::Start(start) => ("start", start.talk_id.0),
        TalkCommand::StartParallel(start) => ("start_parallel", start.talk_id.0),
        TalkCommand::ResolveChoice { talk_id, .. } => ("resolve_choice", talk_id.0),
        TalkCommand::CancelChoice { talk_id } => ("cancel_choice", talk_id.0),
    };
    if sakura.send(command).is_err() {
        tracing::error!(
            target: "kanade",
            event = "talk_command_send_failed",
            kind = %kind,
            talk_id = talk_id,
            "talk 指示の送出に失敗（再生系切断）——当該指示は不成立・運行は継続"
        );
    }
}
