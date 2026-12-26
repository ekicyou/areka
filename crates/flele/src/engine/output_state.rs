//! 出力の組み立てと入れ替え（無音の続行を含む）と、鳴らす音も残響も無い間の出力の停止。

use std::sync::Arc;

use windows_core::HRESULT;

use super::Msg;
use super::core::Core;
use super::sound::SoundEntry;
use crate::output::silent::SilentOutput;
use crate::output::{Output, OutputError, VoiceId};

/// 鳴らす音が無い状態がこれだけ続いたら、出力を止める。
const SUSPEND_AFTER: i64 = 50_000_000;
/// 無音の続行の間に、組み立てを試す間隔。
const RETRY_AFTER: i64 = 20_000_000;
/// 始めた voice がこれだけの間どれも進まなければ、デバイスを失ったとみなす。
const STALL_AFTER: i64 = 10_000_000;
/// 組み立てた出力を据えるのを、組み立ての間に届かなかったブロックのために待つ、いちばん長い時間。
const SETTLE_WITHIN: i64 = 5_000_000;
/// `HRESULT_FROM_WIN32(ERROR_TIMEOUT)`
const TIMEOUT: HRESULT = HRESULT(0x8007_05B4_u32 as i32);

/// 始めた voice のどれかが最後に進んだ時刻と、そのときに鳴らし終えていたフレームの数。
pub(super) struct Progress {
    time: i64,
    played: Vec<(VoiceId, u64)>,
}

impl Core {
    /// まだ無ければ、出力を組み立てる。`self.now` は、組み立てを終えた時刻へ進む。
    pub(super) fn ensure_output(&mut self) {
        if self.output.is_some() {
            return;
        }
        match self.attach() {
            Ok(output) => self.reapply_all(output, false),
            Err(error) => self.enter_silent(&error),
        }
    }

    fn attach(&mut self) -> Result<Box<dyn Output>, OutputError> {
        let (from, inbox) = (self.output_serial, self.inbox.clone());
        // 送れないのはエンジンが終わった後だけで、合図を使う相手がもう居ない。
        let events = Arc::new(move |event| drop(inbox.send(Msg::Output { from, event })));
        let (output, attached_at) = self.outputs.attach(events, self.now);
        self.now = self.now.max(attached_at);
        self.tried_at = self.now;
        output
    }

    /// 喪失の合図を受けた。
    pub(super) fn output_lost(&mut self, error: OutputError) {
        if self.returning.take().is_none() {
            self.output_failed(error);
            return;
        }
        // 据える前に失った。この出力から遅れて届く合図を、次に組み立てる出力の物と取り違えない。
        self.output_serial += 1;
        tracing::debug!(
            hresult = ?error.code(),
            %error,
            "[mixer] the audio output was lost again before it was used"
        );
    }

    /// 出力の操作の失敗か、喪失の合図を受けた。入れ替えは、処理の区切りで `settle_output` が行う。
    pub(super) fn output_failed(&mut self, error: OutputError) {
        if self.silent {
            tracing::error!(
                hresult = ?error.code(),
                %error,
                "[mixer] an operation failed without an audio device"
            );
            return;
        }
        // 1 つの喪失から続けて届く失敗は、1 回と数える。
        self.failure.get_or_insert(error);
    }

    /// 出力を失っていれば無音の続行に入り、`wanted`（鳴らす音がある）なら、前の試しから 2 秒おきに戻る。
    pub(super) fn settle_output(&mut self, wanted: bool) {
        if let Some(error) = self.failure.take() {
            self.enter_silent(&error);
        }
        if !self.silent {
            return;
        }
        // 失敗は、無音の続行に入ったときに記録したので、もう記録しない。
        if self.returning.is_none() && wanted && self.now >= self.tried_at + RETRY_AFTER {
            self.returning = self.attach().ok();
        }
        // 組み立てている間も、時計で進む出力の上で音は進んでいる。その間に届かなかったブロックも、
        // 届いた後のここで、過ぎた分を鳴らし終える。
        self.on_deadline(self.now);
        // 組み立ての間に鳴らし切った音は、ブロックが届くと進んだ先へ追いつくので、それから据える。
        let dry = |sound: &SoundEntry| sound.playing().is_some() && sound.queue.is_empty();
        if self.now < self.tried_at + SETTLE_WITHIN && self.sounds.values().any(dry) {
            return;
        }
        if let Some(output) = self.returning.take() {
            self.reapply_all(output, false);
            if self.failure.take().is_some() {
                // 組み立てられても鳴らせないなら、デバイスはまだ戻っていない。次の試しは、ここから数える。
                self.tried_at = self.now;
                self.go_silent();
            }
        }
    }

    fn enter_silent(&mut self, error: &OutputError) {
        let (hresult, again) = (error.code(), self.loss_logged);
        if again {
            tracing::debug!(?hresult, %error, "[mixer] the audio output failed before it played");
        } else {
            tracing::warn!(
                ?hresult,
                %error,
                "[mixer] no audio output is available; continuing without sound"
            );
        }
        self.loss_logged = true;
        self.go_silent();
    }

    fn go_silent(&mut self) {
        // 前の出力から遅れて届く合図を、受けないようにする。次に組み立てる出力は、この番号を使う。
        self.output_serial += 1;
        self.reapply_all(Box::new(SilentOutput::new(self.now)), true);
    }

    /// 出力を `output` に替え、音量と全部の音の voice を作り直す。組み立てた出力は、必ずここを通って入る。
    pub(super) fn reapply_all(&mut self, output: Box<dyn Output>, silent: bool) {
        let ids: Vec<_> = self.sounds.keys().copied().collect();
        // 新しい出力の音量を、どの voice より先に、段を踏まずに書けるように、先に全部の voice を手放す。
        let kept: Vec<_> = ids.iter().map(|&id| self.leave_voice(id)).collect();
        self.output = Some(output);
        // 時計で進む出力への操作は、最後に進めた時刻に効く。据えるのを待たせた出力は、まだ進めていない。
        self.advance(self.now);
        self.silent = silent;
        self.suspended = false;
        self.sound_effects_omitted = false;
        self.master_reset_logged = false;
        self.quiet_since = None;
        self.progress = None;
        self.tapering.clear();
        self.uncommitted = false;
        self.ticked = false;
        self.ticking = false;
        for level in self.buses.iter_mut().chain([&mut self.master]) {
            level.forget_written();
        }
        for reverb in &mut self.reverbs {
            reverb.forget_output();
        }
        // 作ったばかりの出力のリミッターは、切ってある。
        if self.limiter {
            self.set_limiter(true);
        }
        for (id, kept) in ids.into_iter().zip(kept) {
            if kept {
                self.rebuild_voice(id);
            } else {
                self.begin(id);
            }
        }
        self.update_duck(self.now);
        // 処理の区切りの途中で替えても、新しい出力の見張りがここから始まる。
        self.watch_progress();
    }

    /// 始めた voice が 1 秒の間どれも進まなければ、デバイスを失ったとみなす。
    /// 失った後に組み立てた出力が初めて進んだら、戻ったと記録する。
    pub(super) fn watch_progress(&mut self) {
        let Some(output) = self.output.as_deref().filter(|_| !self.silent) else {
            return;
        };
        // 読み込みが追いつかない voice は、デバイスが在っても進まない。
        let played: Vec<_> = self
            .sounds
            .values()
            .filter(|sound| !sound.queue.is_empty())
            .filter_map(SoundEntry::playing)
            .map(|voice| (voice, output.frames_played(voice)))
            .collect();
        let time = self.now;
        let Some(last) = self.progress.as_mut().filter(|_| !played.is_empty()) else {
            self.progress = (!played.is_empty()).then_some(Progress { time, played });
            return;
        };
        let watched = |voice| last.played.iter().any(|&(known, _)| known == voice);
        let moved = played
            .iter()
            .any(|now| watched(now.0) && !last.played.contains(now));
        // 新しく始まった voice だけでは、数え直さない。止まった出力でも、音は次々に始められる。
        if moved || !played.iter().any(|now| watched(now.0)) {
            last.time = time;
        }
        let stalled = time >= last.time + STALL_AFTER;
        last.played = played;
        if moved {
            self.output_moved();
        }
        if stalled {
            self.output_failed(OutputError::new(TIMEOUT, "the audio output has stalled"));
        }
    }

    /// 組み立てた出力が鳴らしていると分かった。失った後に初めて分かったなら、戻ったと記録する。
    pub(super) fn output_moved(&mut self) {
        if !self.silent && std::mem::take(&mut self.loss_logged) {
            tracing::info!("[mixer] the audio output is back");
        }
    }

    /// 見張りか、組み立ての試しか、組み立てた出力を待たずに据える、次の時刻。
    pub(super) fn next_output_check(&self) -> Option<i64> {
        if self.returning.is_some() {
            Some(self.tried_at + SETTLE_WITHIN)
        } else if self.silent {
            self.wants_sound().then_some(self.tried_at + RETRY_AFTER)
        } else {
            self.progress.as_ref().map(|last| last.time + STALL_AFTER)
        }
    }

    /// 鳴らす音（読み込み中を含み、一時停止は含まない）がある。
    pub(super) fn wants_sound(&self) -> bool {
        self.sounds.values().any(|sound| !sound.paused)
    }

    /// 音を鳴らすために、止めている出力を始め直し、無音の続行なら戻れるか試す。voice を始める前に呼ぶ。
    pub(super) fn wake_output(&mut self) {
        self.quiet_since = None;
        if self.suspended
            && let Some(output) = &mut self.output
        {
            match output.resume() {
                Ok(()) => self.suspended = false,
                Err(error) => self.output_failed(error),
            }
        }
        self.settle_output(true);
    }

    /// 鳴らす音が無くなった時刻 `since` から 5 秒たち、残響も鳴り終わる時刻。
    fn suspend_time(&self, since: i64) -> i64 {
        let quiet = since + SUSPEND_AFTER;
        self.last_tail_end().map_or(quiet, |end| end.max(quiet))
    }

    /// 鳴らす音が無いまま 5 秒たち、残響も鳴り終わっていたら、出力を止める。
    pub(super) fn suspend_if_quiet(&mut self, now: i64) {
        // 時計で進む出力は、鳴らす音が無ければ、止めなくても起きる用が無い。
        if self.suspended || self.silent || self.wants_sound() {
            return;
        }
        let since = *self.quiet_since.get_or_insert(now);
        // 合図を頼んでいる間は、絞っている voice がまだ聞こえるか、大きさがまだ動いている。
        if !self.ticking
            && now >= self.suspend_time(since)
            && let Some(output) = &mut self.output
        {
            output.suspend();
            self.suspended = true;
        }
    }

    /// 出力を止める時刻。合図を頼んでいる間は、合図か絞りの締め切りで起きる。
    pub(super) fn next_suspend(&self) -> Option<i64> {
        let since = self.quiet_since.filter(|_| !self.suspended)?;
        if self.ticking {
            // 合図が来なくても、残響の終わりで、動いている途中の大きさを着かせる。
            self.last_tail_end().filter(|&end| end > self.now)
        } else {
            Some(self.suspend_time(since))
        }
    }
}
