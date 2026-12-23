//! 終わりの知らせ（音ごとにちょうど 1 回）と、終わった音の片付け。

use std::path::Path;

use super::core::Core;
use crate::output::OutputError;
use crate::types::{EndReason, FailureKind, Notice, SoundId};

impl Core {
    /// 音を一覧から取り出して片付け、終わりの知らせを出す。一覧に無い音には何もしない。
    pub(super) fn finish(&mut self, id: SoundId, time: i64, reason: EndReason) {
        let Some(sound) = self.sounds.remove(&id) else {
            return;
        };
        if let (Some(voice), Some(output)) = (sound.voice, &mut self.output) {
            output.destroy_voice(voice);
        }
        self.notify_end(id, time, reason);
    }

    /// 「終わったら止める」フェードが時刻 `until` までに終わった音を、早い順に、その時刻で終わらせる。
    pub(super) fn stop_faded(&mut self, until: i64) {
        while let Some((end, id)) = self.next_fade_stop().filter(|&(end, _)| end <= until) {
            self.finish(id, end, EndReason::Stopped);
        }
    }

    /// 次に「終わったら止める」フェードが終わる時刻と、その音。
    pub(super) fn next_fade_stop(&self) -> Option<(i64, SoundId)> {
        self.sounds
            .iter()
            .filter(|(_, sound)| sound.stop_at_end)
            .map(|(&id, sound)| (sound.volume.end(), id))
            .min()
    }

    /// 一覧に入れずに断った音の、記録と終わりの知らせを出す。
    pub(super) fn refuse(&mut self, id: SoundId, path: &Path, kind: FailureKind, message: String) {
        tracing::warn!(
            sound = id.0,
            path = %path.display(),
            error = %message,
            "[mixer] could not play the sound"
        );
        self.notify_end(id, self.now, EndReason::Failed { kind, message });
    }

    /// 出力の操作に失敗した音を、記録を残して終わらせる。
    ///
    /// 音を終わらせるのは仮の扱い。出力が失敗しても無音で鳴らし続ける仕組みが入れば、終わらせない。
    pub(super) fn output_failed(&mut self, id: SoundId, error: &OutputError) {
        let Some(sound) = self.sounds.get(&id) else {
            return;
        };
        tracing::warn!(
            sound = id.0,
            path = %sound.path.display(),
            hresult = ?error.code(),
            %error,
            "[mixer] the audio output failed"
        );
        let reason = EndReason::Failed {
            kind: FailureKind::Read,
            message: format!("the audio output failed: {error}"),
        };
        self.finish(id, self.now, reason);
    }

    fn notify_end(&mut self, id: SoundId, time: i64, reason: EndReason) {
        self.notices.push(Notice::Ended { id, time, reason });
    }
}
