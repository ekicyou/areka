//! 読み込みの入口からキーフレームの読み取りへのつなぎ（`shell_target` の子）。

use std::sync::Arc;

use areka_emo_compose::keyframe::{CopiedBraces, KeyframeReading, KeyframeSource, ShellKeyframes};
use areka_parsers::shell::{KeyframeText, Shell};

use super::ShellTarget;

/// シェル自身のキーフレームの行を読む。`shell` は、数字だけの欄を読み分け、借りたサーフェスを取り込んだ後の物。
pub(super) fn read_keyframes(text: &KeyframeText, shell: &Shell) -> KeyframeReading {
    KeyframeReading::new(&[KeyframeSource { text, shell }], CopiedBraces::default())
}

impl ShellTarget {
    /// このシェルのキーフレーム（組む面の表すべてが同じ実体を分け合う）。
    pub fn keyframes(&self) -> &Arc<ShellKeyframes> {
        &self.keyframes
    }
}

#[cfg(test)]
#[path = "shell_target_keyframe_tests.rs"]
mod tests;
