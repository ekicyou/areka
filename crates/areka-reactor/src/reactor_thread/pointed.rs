//! メニューで指している行の決め方。

/// 今指している行の通し番号。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "メニューの行のイベントを登録するまで使い手が無い")
)]
#[derive(Debug, Default)]
pub(super) struct PointedState(Option<u32>);

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "メニューの行のイベントを登録するまで使い手が無い")
)]
impl PointedState {
    /// カーソルか選択が `row` に来た。今の行が変わったら `true`。
    pub(super) fn arrive(&mut self, row: u32) -> bool {
        self.0.replace(row) != Some(row)
    }

    /// カーソルか選択が `row` から去った。今の行が変わったら `true`。
    pub(super) fn leave(&mut self, row: u32) -> bool {
        let current = self.0 == Some(row);
        if current {
            self.0 = None;
        }
        current
    }
}

#[cfg(test)]
#[path = "pointed_tests.rs"]
mod tests;
