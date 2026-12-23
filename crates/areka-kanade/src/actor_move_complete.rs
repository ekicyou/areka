//! 殻の移動の終わりの知らせの口（入力への写し・往復の後に区切りを解く）。

use crate::actor_sstp::FirstReply;
use crate::msg::MoveFinished;
use crate::schedule::Input;
use crate::talk::ReleaseHandle;

/// 往復の後に使う控え（記録の名前と、区切りを解く取っ手）。
pub(crate) struct MoveCompleteDone {
    name: String,
    release: Option<ReleaseHandle>,
}

/// 伝言を運行表の入力へ写し、取っ手を控えに移す。取っ手があれば同期の移動として NOTIFY を頼む。
pub(crate) fn input_of(finished: MoveFinished) -> (Input, MoveCompleteDone) {
    let MoveFinished {
        flow,
        notice,
        release,
    } = finished;
    let done = MoveCompleteDone {
        name: notice.event_name().to_string(),
        release,
    };
    let input = Input::MoveComplete {
        flow,
        notice,
        notify: done.release.is_some(),
    };
    (input, done)
}

/// 往復が済んだ後（送らなかったときも）に、SHIORI の失敗を記録し、取っ手があれば今の時刻で区切りを解く。
pub(crate) fn finish(done: MoveCompleteDone, first: Option<&FirstReply>) {
    let MoveCompleteDone { name, release } = done;
    if matches!(first, Some(FirstReply::Failed)) {
        tracing::warn!(target: "kanade", event = "move_complete_failed", name = %name, has_release = release.is_some(), "移動の終わりの知らせの SHIORI 呼び出しが失敗した——区切りがあれば解く");
    }
    let Some(handle) = release else {
        return;
    };
    let flow = handle.flow();
    let at = dola::now();
    if handle.release(at).is_err() {
        tracing::warn!(target: "kanade", event = "move_release_send_failed", name = %name, talk_id = flow.main_talk().map(|t| t.0), flow = flow.parallel().map(tracing::field::debug), "区切りを解く指示を再生の側へ入れられなかった（受け箱は止まっている）");
    }
}
