//! `\b[ID]` の合図を見て、台本の順の今の面を表へ書く受け口。

use areka_seriko::{BalloonResolve, resolve_balloon_key};
use dola::cue::{CueCommand, CueSink, TalkCue};
use tracing::debug;

use crate::balloon_props::BalloonPropsTable;
use crate::target_map::{ActorScope, classify_actor};

/// バルーンの面の合図だけを拾い、頼まれた面を表へ書く受け口。
#[derive(Clone)]
pub struct BalloonFaceCueSink {
    table: BalloonPropsTable,
}

impl BalloonFaceCueSink {
    /// 表の取っ手から受け口を組む。
    pub fn new(table: BalloonPropsTable) -> Self {
        Self { table }
    }
}

impl CueSink for BalloonFaceCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let CueCommand::BalloonSurface { key } = &cue.command else {
            return;
        };
        let ActorScope::Fits(scope) = classify_actor(&cue.actor) else {
            debug!(
                event = "balloon_face_skip",
                actor = cue.actor.as_str(),
                "[BalloonFaceCueSink] 話し手が上限の中の数でない合図を読み飛ばす"
            );
            return;
        };
        let BalloonResolve::Show(face) = resolve_balloon_key(key) else {
            debug!(
                event = "balloon_face_skip",
                scope, key, "[BalloonFaceCueSink] 数の ID でない鍵を読み飛ばす"
            );
            return;
        };
        let result = self.table.note_requested(scope, face);
        debug!(
            event = "balloon_face_requested",
            scope,
            face,
            ?result,
            "[BalloonFaceCueSink] 頼まれた面を表へ書いた"
        );
    }
}

#[cfg(test)]
#[path = "balloon_face_cue_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "balloon_face_agreement_tests.rs"]
mod agreement_tests;
