//! 出力の組み立て。

use std::sync::Arc;

use super::core::Core;
use crate::output::silent::SilentOutput;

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
}
