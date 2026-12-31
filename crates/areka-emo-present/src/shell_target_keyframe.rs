//! 読み込みの入口からキーフレームの読み取りへのつなぎ（`shell_target` の子）。

use std::sync::Arc;

use areka_emo_compose::keyframe::{CopiedBraces, KeyframeReading, KeyframeSource, ShellKeyframes};
use areka_parsers::shell::{KeyframeText, Shell};

use super::ShellTarget;
use crate::shell_weave::Traced;

/// シェル自身と、借りた相手のキーフレームの行を読む。`shell` は、数字だけの欄を読み分け、借りたサーフェスを
/// 取り込んだ後の物。`traced` と `copied_from` は取り込みの結果（合成シェルでなければ `None` と空）。
pub(super) fn read_keyframes(
    text: &KeyframeText,
    shell: &Shell,
    traced: Option<&Traced>,
    copied_from: CopiedBraces,
) -> KeyframeReading {
    let lenders = traced.map_or(&[][..], |traced| &traced.shells);
    let lenders = lenders.iter().map(|read| KeyframeSource {
        text: &read.keyframes,
        shell: &read.shell,
    });
    let own = KeyframeSource { text, shell };
    let sources: Vec<_> = std::iter::once(own).chain(lenders).collect();
    KeyframeReading::new(&sources, copied_from)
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
