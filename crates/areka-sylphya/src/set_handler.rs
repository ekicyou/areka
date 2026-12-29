//! 名前での書きを受け手へ渡す口（プロパティの SET の受け手・名前の形ごとの登録の表）。

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::key::PropPath;
use crate::pull::PullShape;

/// 名前での書き 1 件。
pub struct SetRequest<'a> {
    /// 読んだ名前（半角の英字は小文字）。
    pub path: &'a PropPath,
    /// 書かれた綴りのままの名前。
    pub raw_key: &'a str,
    pub value: &'a str,
}

/// 値を住み場所に置かず、自分で受ける受け手。
///
/// 番人のスレッドで呼ばれる。約束: ほかのスレッドの返事を待たない・sylphya を呼び戻さない。
/// 断るときは何も変えず、理由（英語の短い句）を返す。
pub trait SetHandler: Send + Sync {
    fn set(&self, request: SetRequest<'_>) -> Result<(), &'static str>;
}

/// 名前の形 → 書きの受け手の表（読み口の複製どうしと番人が分け合う）。
#[derive(Clone, Default)]
pub(crate) struct SetRegistry {
    inner: Arc<RwLock<BTreeMap<PullShape, Arc<dyn SetHandler>>>>,
}

impl SetRegistry {
    /// 同じ形への 2 度目の登録は前の受け手を置き換える。
    pub(crate) fn register(&self, shape: PullShape, handler: Arc<dyn SetHandler>) {
        // poison でも表は常に整合な値なので中身で続ける（`PullRegistry` と同じ）。
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        guard.insert(shape, handler);
    }

    /// 写してから鍵を外す（受け手を呼ぶのは鍵の外）。
    pub(crate) fn find(&self, path: &PropPath) -> Option<Arc<dyn SetHandler>> {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        guard.get(&PullShape::of(path)).cloned()
    }
}

#[cfg(test)]
#[path = "set_handler_tests.rs"]
mod tests;
