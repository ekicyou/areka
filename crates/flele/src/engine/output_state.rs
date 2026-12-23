//! 出力の組み立てと、鳴らす音が無い間の出力の停止。

use std::sync::Arc;

use super::core::Core;
use crate::output::silent::SilentOutput;
use crate::types::SoundId;

/// 鳴らす音が無い状態がこれだけ続いたら、出力を止める。
const SUSPEND_AFTER: i64 = 50_000_000;

impl Core {
    /// まだ無ければ、出力を組み立てる。`self.now` は、組み立てを終えた時刻へ進む。
    pub(super) fn ensure_output(&mut self) {
        if self.output.is_some() {
            return;
        }
        let events = Arc::clone(&self.output_events);
        let (output, attached_at) = self.outputs.attach(events, self.now);
        self.now = self.now.max(attached_at);
        self.output = Some(output.unwrap_or_else(|error| {
            tracing::warn!(
                hresult = ?error.code(),
                %error,
                "[mixer] could not open the audio output; continuing without sound"
            );
            Box::new(SilentOutput::new(self.now))
        }));
    }

    /// 音 `id` を鳴らすために、止めている出力を始め直す。voice を始める前に呼ぶ。
    pub(super) fn wake_output(&mut self, id: SoundId) {
        self.quiet_since = None;
        if !self.suspended {
            return;
        }
        match self
            .output
            .as_mut()
            .map_or(Ok(()), |output| output.resume())
        {
            Ok(()) => self.suspended = false,
            Err(error) => self.output_failed(id, &error),
        }
    }

    /// 鳴らす音（読み込み中を含み、一時停止は含まない）が無いまま 5 秒たっていたら、出力を止める。
    pub(super) fn suspend_if_quiet(&mut self, now: i64) {
        if self.suspended || self.sounds.values().any(|sound| !sound.paused) {
            return;
        }
        let since = *self.quiet_since.get_or_insert(now);
        // 合図を頼んでいる間は、絞っている voice がまだ聞こえる。
        if !self.ticking
            && now >= since + SUSPEND_AFTER
            && let Some(output) = &mut self.output
        {
            output.suspend();
            self.suspended = true;
        }
    }

    /// 出力を止める時刻。合図を頼んでいる間は、合図か絞りの締め切りで起きる。
    pub(super) fn next_suspend(&self) -> Option<i64> {
        self.quiet_since
            .filter(|_| !self.suspended && !self.ticking)
            .map(|since| since + SUSPEND_AFTER)
    }
}
