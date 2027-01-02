//! 翻訳（`OnTranslate`）のために外から渡す関数の型。
//!
//! 運行は台詞の環境変数の値も MAKOTO の DLL も知らない。値の源（ghost）と MAKOTO の鎖は、
//! それぞれ素のクロージャとして渡される（[`crate::resources::ResourceSink`] と同じ疎結合の口）。口の引数は文字列だけで、
//! DLL・プロセス・文字コードの型を持たない。
//!
//! 運行表の側の翻訳（`schedule::translate`）とは別のモジュールで、`crate::change` と
//! `schedule::change` と同じ分け方をとる。

/// 台詞の環境変数を展開する（値の無い名前は綴りのまま返す）。
///
/// kanade のスレッドで同期に呼ばれ、返るまで運行は進まない。
pub type ScriptExpander = Box<dyn Fn(&str) -> String + Send>;

/// MAKOTO の鎖を差し込む口。引数は（台詞, 元のイベントの ID）。返すのは台詞。
///
/// kanade のスレッドで同期に呼ばれ、返るまで運行は進まない。DLL の鎖を差し込む実装は、
/// SHIORI の往復と同じく期限つきで返す責任を持つ。
pub type MakotoChain = Box<dyn Fn(&str, &str) -> String + Send>;

/// 溜まった通知を捨てるかを答える口。
///
/// kanade のスレッドで、メッセージを 1 通受けるたびに同期に呼ばれる。真の間は、毎秒の刻み・マウス・
/// 選択待ちの期限の知らせだけを処理せずに捨てる。
pub type DiscardBacklog = Box<dyn Fn() -> bool + Send>;

/// 翻訳のために外から渡す関数（展開・MAKOTO の口・溜まった通知を捨てるか）の束。
pub struct TranslateSeams {
    /// 台詞の環境変数の展開（`OnTranslate` の手前で呼ぶ）。
    pub expand: ScriptExpander,
    /// MAKOTO の鎖（`OnTranslate` の後・再生の前で呼ぶ）。
    pub makoto: MakotoChain,
    /// 翻訳を待つ間に溜まった通知を捨てるか（片付けのときに真になる）。
    pub discard_backlog: DiscardBacklog,
}

impl TranslateSeams {
    /// 展開も MAKOTO も台詞をそのまま返し、通知は捨てない（口を渡さない構成・テストの既定）。
    ///
    /// この素通しだけが kanade の持つ MAKOTO の実装。
    pub fn passthrough() -> Self {
        Self {
            expand: Box::new(str::to_owned),
            makoto: Box::new(|script, _source_id| script.to_owned()),
            discard_backlog: Box::new(|| false),
        }
    }
}

#[cfg(test)]
#[path = "translate_tests.rs"]
mod tests;
