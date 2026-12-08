//! 受けた答え（選択肢・アンカー）の語彙と、kanade の外へ渡す口。

use std::sync::OnceLock;

/// 受けた答えの種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerKind {
    Choice,
    Anchor,
}

/// 運行表が受理した選択肢またはアンカーの答え 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedAnswer {
    pub kind: AnswerKind,
    pub id: String,
    /// 選択肢のラベル、またはアンカーの範囲の文字。
    pub text: String,
    pub references: Vec<String>,
    pub scope: u32,
    /// SHIORI へイベントを送る答えか（`script:` の選択肢だけが偽）。
    pub to_ghost: bool,
}

/// 受けた答えの届け先（実行系のゴースト名を添えて呼ばれる）。
pub type AnswerOutlet = fn(ghost: &str, answer: AcceptedAnswer);

static OUTLET: OnceLock<AnswerOutlet> = OnceLock::new();

/// 受けた答えの外の口を 1 度だけ設置する。2 度目以降は何もせず false。
pub fn install_answer_outlet(outlet: AnswerOutlet) -> bool {
    OUTLET.set(outlet).is_ok()
}

pub(crate) fn publish(ghost: &str, answer: AcceptedAnswer) {
    match OUTLET.get() {
        Some(outlet) => outlet(ghost, answer),
        None => {
            tracing::trace!(target: "kanade", event = "answer_outlet_missing", ghost, "受けた答えの口が無いので捨てる")
        }
    }
}
