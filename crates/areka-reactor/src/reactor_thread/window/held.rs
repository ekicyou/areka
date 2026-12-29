//! 閉じた文章の窓の記述を手放してよいかの判断。

use std::cell::RefCell;
use std::collections::BTreeSet;

use crate::api::TextWindowId;

thread_local! {
    static WAITING: RefCell<Waiting> = RefCell::new(Waiting::default());
}

/// reactor のスレッドに 1 つだけ在る控えを使う。
pub(super) fn waiting<R>(f: impl FnOnce(&mut Waiting) -> R) -> R {
    WAITING.with_borrow_mut(f)
}

/// まだ窓になっていない、文章の窓を出す頼みの控え。
#[derive(Default)]
pub(super) struct Waiting(BTreeSet<TextWindowId>);

impl Waiting {
    /// 頼みが届いた。`reaches_open` は、開いていて閉じ始めていない窓に届くか。
    pub(super) fn asked(&mut self, id: TextWindowId, reaches_open: bool) {
        if !reaches_open {
            self.0.insert(id);
        }
    }

    /// 窓が開いた。`still_open` は、今も閉じ始めていないか。
    pub(super) fn opened(&mut self, id: TextWindowId, still_open: bool) {
        if still_open {
            self.0.remove(&id);
        }
    }

    /// 閉じた知らせを受けた。記述を手放してよければ `true`。
    pub(super) fn releases(&self, id: TextWindowId, open: bool) -> bool {
        !open && !self.0.contains(&id)
    }
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
