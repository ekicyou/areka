//! トークの持ち主の欄（トークの間だけ要る物を集め、トークの終わりに返す）。
//!
//! 画面に出ている物を描くのに要る物（見えている行・その絵の控え・面）はここに置かない。
//! 字の幅の控えのように上限を持ってトークをまたいで使い回す控えも置かない。

use areka_sakura::contract::TalkCue;

use crate::viewbox_draw::RecordScratch;

/// トークの持ち主の欄。
#[derive(Default)]
pub(crate) struct TalkOwner {
    /// 先渡しの列の写し（届いた合図が列と食い違えば捨てる）。
    pub(crate) upcoming: Option<Vec<TalkCue>>,
    /// 先渡しの列のうち、本番で届いた数。
    pub(crate) delivered: usize,
    /// 文字が 1 つ進むフレームの行の記録の作業の入れ物。
    pub(crate) record: RecordScratch,
}

impl TalkOwner {
    /// まだ届いていない先渡しの合図が残っているか（受け取っていない・捨てた・終わったなら偽）。
    pub(crate) fn has_rest(&self) -> bool {
        self.upcoming
            .as_ref()
            .is_some_and(|cues| cues.len() > self.delivered)
    }

    /// 合図の列の終わり: 欄の物を全部返す。
    ///
    /// 先渡しを受け取っていた印は空の列として残す: 終わった後の空回しのやり直しは、
    /// 全部届いた列のやり直しと同じく今の内容をそのまま今の区間の全文にする。
    pub(crate) fn end(&mut self) {
        let received = self.upcoming.is_some();
        *self = TalkOwner::default();
        if received {
            self.upcoming = Some(Vec::new());
        }
    }

    /// 欄が何も持っていないか（入れ物の容量まで 0）。
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.upcoming.as_ref().is_none_or(|c| c.capacity() == 0) && self.record.is_empty()
    }
}
