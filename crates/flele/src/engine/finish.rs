//! 終わりの知らせ（音ごとにちょうど 1 回）と、終わった音の片付けと、絞りの終わり。

use std::path::Path;

use super::core::{Core, no_such_sound};
use super::gain::Written;
use crate::output::VoiceId;
use crate::types::{Bus, EndReason, FailureKind, Notice, SoundId};

/// 絞りを始めてから待つ合図の数。3 つ目の区切りで大きさが 0 になり、4 つ目でその区切りが終わる。
const TAPER_TICKS: u32 = 4;
/// これだけの間に次の合図が来なければ、もう来ないとみなす。
const TAPER_TIMEOUT: i64 = 600_000;

/// 絞りの進み具合。
#[derive(Default)]
pub(super) struct Taper {
    /// 大きさを書いた回数。絞り始めの 1 回と、その後の合図の数。
    passes: u32,
    deadline: i64,
}

impl Taper {
    /// 次の大きさを書く前に呼ぶ。もう絞り終えていたら `true`。
    pub(super) fn pass(&mut self, new_quantum: bool, now: i64) -> bool {
        if self.passes == 0 || new_quantum {
            self.passes += 1;
            self.deadline = now + TAPER_TIMEOUT;
        }
        self.passes > TAPER_TICKS || now >= self.deadline
    }
}

/// 絞り終えたら壊す voice。終わった音か、シークで移った音の物。
pub(super) struct Tapering {
    pub(super) id: SoundId,
    pub(super) voice: VoiceId,
    pub(super) bus: Bus,
    pub(super) written: Written,
    pub(super) taper: Taper,
}

impl Core {
    /// 開いている音を全部止める。出力は、処理の区切りで `settle_close` が壊す。
    pub(super) fn close(&mut self) {
        self.closing = true;
        while let Some((&id, _)) = self.sounds.first_key_value() {
            self.finish(id, self.now, EndReason::Stopped);
        }
    }

    /// 閉じている途中で、聞こえている voice も響きももう無ければ、出力を壊す。
    pub(super) fn settle_close(&mut self, new_quantum: bool, now: i64) {
        if let Some(error) = self.failure.take() {
            tracing::debug!(
                hresult = ?error.code(),
                %error,
                "[mixer] the audio output failed while closing"
            );
        } else if !self.silent
            && (self.fade_reverbs_out(new_quantum, now) || !self.tapering.is_empty())
        {
            return;
        }
        self.tapering.clear();
        self.returning = None;
        self.output = None;
        // 壊した出力から遅れて届く合図を、受けないようにする。
        self.output_serial += 1;
    }

    /// 閉じた後の片付けが終わって、もう出力も締め切りも無い。
    pub(crate) fn is_closed(&self) -> bool {
        self.closing && self.output.is_none()
    }

    /// 音を一覧から取り出して片付け、終わりの知らせを出す。一覧に無い音には何もしない。
    pub(super) fn finish(&mut self, id: SoundId, time: i64, reason: EndReason) {
        let Some(mut sound) = self.sounds.remove(&id) else {
            return;
        };
        if let Some(output) = &mut self.output {
            // 最後まで鳴った音には、絞る残りが無い。
            if reason == EndReason::Completed
                && let Some(voice) = sound.voice.take()
            {
                output.destroy_voice(voice);
                self.reverbs[sound.bus as usize].sounded(time);
            }
            self.tapering.extend(sound.retire_voice(id, &mut **output));
        }
        for reply in sound.take_seeks() {
            reply.send(Err(no_such_sound(id)));
        }
        self.notify_end(id, time, reason);
        self.update_duck(time);
    }

    /// 絞りを 1 回分進め、絞り終えた voice を、一時停止の音なら止め、ほかは壊す。
    /// シークで移った音は、前の voice を壊してから鳴らし始める。
    pub(super) fn settle_tapers(&mut self, new_quantum: bool, now: i64) {
        let Some(output) = &mut self.output else {
            return;
        };
        let mut destroyed = Vec::new();
        self.tapering.retain_mut(|tapering| {
            let done = tapering.taper.pass(new_quantum, now);
            if done {
                output.destroy_voice(tapering.voice);
                self.reverbs[tapering.bus as usize].sounded(now);
                destroyed.push(tapering.id);
            }
            !done
        });
        let mut failure = None;
        for sound in self.sounds.values_mut() {
            if let (Some(voice), Some(taper)) = (sound.voice, &mut sound.taper)
                && taper.pass(new_quantum, now)
            {
                sound.taper = None;
                self.reverbs[sound.bus as usize].sounded(now);
                if let Err(error) = output.stop(voice) {
                    failure = Some(error);
                }
            }
        }
        if let Some(error) = failure {
            self.output_failed(error);
        }
        for id in destroyed {
            self.begin(id);
        }
    }

    pub(super) fn is_tapering(&self, voice: VoiceId) -> bool {
        self.tapering.iter().any(|tapering| tapering.voice == voice)
    }

    /// 絞りの合図を待つのをやめる、最も早い時刻。
    pub(super) fn next_taper_timeout(&self) -> Option<i64> {
        self.sounds
            .values()
            .filter_map(|sound| sound.taper.as_ref())
            .chain(self.tapering.iter().map(|tapering| &tapering.taper))
            .chain(
                self.reverbs
                    .iter()
                    .filter_map(|reverb| reverb.fading.as_ref()),
            )
            // `flush` の途中で始まった絞りは、まだ締め切りを持たない。次の区切りの合図で `flush` が決める。
            .filter(|taper| taper.passes > 0)
            .map(|taper| taper.deadline)
            .min()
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

    fn notify_end(&mut self, id: SoundId, time: i64, reason: EndReason) {
        self.notices.push(Notice::Ended { id, time, reason });
    }
}
