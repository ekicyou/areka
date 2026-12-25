//! 呼出側の判定を短く書くための補助（[`expect_one`]・[`events_containing`]・[`ExpectField`]）。

use crate::CapturedEvent;

/// 構造化フィールドの Debug 表現を引き、欠落を失敗として扱う（フィールド名も契約のうち）。
///
/// 正準型は同名の固有メソッド `field()` を `Option<&str>` で持つ。固有メソッドは拡張
/// トレイトより先に解決されるため、この補助は**別名**でなければ黙って無視される。
pub trait ExpectField {
    /// 構造化フィールドの Debug 表現。欠落は失敗。
    #[track_caller]
    fn expect_field(&self, name: &str) -> &str;
}

impl ExpectField for CapturedEvent {
    #[track_caller]
    fn expect_field(&self, name: &str) -> &str {
        self.field(name)
            .unwrap_or_else(|| panic!("ログフィールド `{name}` が無い: {:?}", self.fields_map()))
    }
}

/// メッセージに `needle` を含むイベントを、届いた順に全部返す（0 件なら空）。
pub fn events_containing<'a>(events: &'a [CapturedEvent], needle: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.message().contains(needle))
        .collect()
}

/// メッセージに `needle` を含むイベントが**ちょうど 1 件**在ることを主張して返す。
#[track_caller]
pub fn expect_one<'a>(events: &'a [CapturedEvent], needle: &str) -> &'a CapturedEvent {
    let hits = events_containing(events, needle);
    assert_eq!(
        hits.len(),
        1,
        "`{needle}` を含むログがちょうど 1 件ではない: {events:?}"
    );
    hits[0]
}

#[cfg(test)]
#[path = "expect_tests.rs"]
mod tests;
