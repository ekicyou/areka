//! 借りたサーフェスを `\s` の鍵で引くための表（まとめ書きと相手ごとの表）。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 並べた順に表を引き、番号の並びが空でない最初の行の先頭を採る。
pub(crate) fn first_id<'a>(
    tables: impl IntoIterator<Item = Option<&'a BTreeMap<String, Vec<u32>>>>,
    key: &str,
) -> Option<u32> {
    tables
        .into_iter()
        .flatten()
        .find_map(|table| table.get(key)?.first().copied())
}

/// まとめ書き 1 行（書いた順に見る）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BulkRef {
    /// `*` の前の字。
    pub prefix: String,
    /// 残りの字を引く表（[`LentKeys::tables`] の添字）。
    pub table: usize,
}

/// 相手 1 つの、その側で引く表。相手が合成シェルなら `bulks` で次の表を指す。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyTable {
    /// 頭の無い `surface.alias` の別名。
    pub shared: BTreeMap<String, Vec<u32>>,
    /// その側の別名。
    pub aliases: BTreeMap<String, Vec<u32>>,
    /// サーフェスの名前（`name`）。
    pub names: BTreeMap<String, Vec<u32>>,
    /// 相手の番号 → 割り当てた番号。
    pub numbers: BTreeMap<u32, u32>,
    /// まとめ書き（頭の無い表の行が先、側の表の行が後）。
    pub bulks: Vec<BulkRef>,
}

/// 合成シェルの鍵の表。合成シェルでなければ空。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LentKeys {
    /// 自前の番号と割り当てた番号。
    pub known: BTreeSet<u32>,
    /// 頭の無い `surface.alias` に書いたまとめ書き。
    pub shared_bulks: Vec<BulkRef>,
    /// スコープごとの別名のブレスに書いたまとめ書き。
    pub scope_bulks: BTreeMap<u32, Vec<BulkRef>>,
    /// まとめ書きが指す表（面の表どうしで分け合う）。
    pub tables: Arc<[KeyTable]>,
}

impl LentKeys {
    /// まとめ書きを、頭の無い表・キャラクターの表の順に、書いた順で引く。
    pub(crate) fn find(&self, character: Option<u32>, key: &str) -> Option<u32> {
        let scope = character.and_then(|n| self.scope_bulks.get(&n));
        let rows = self.shared_bulks.iter().chain(scope.into_iter().flatten());
        // 台本の鍵は長さに上限が無いので、再帰でなく積んで引く。後に見る行を下に積む。
        let mut waiting: Vec<_> = matching(rows, key).collect();
        waiting.reverse();
        // 残りの字は必ず鍵の末尾なので、長さで見分けられる。
        let mut visited = BTreeSet::new();
        while let Some((index, rest)) = waiting.pop() {
            let number = rest.parse::<i64>().ok();
            if number == Some(-1) || !visited.insert((index, rest.len())) {
                continue;
            }
            let table = &self.tables[index];
            let named = [&table.shared, &table.aliases, &table.names].map(Some);
            let number = || table.numbers.get(&u32::try_from(number?).ok()?).copied();
            if let Some(id) = first_id(named, rest).or_else(number) {
                return Some(id);
            }
            let from = waiting.len();
            waiting.extend(matching(&table.bulks, rest));
            waiting[from..].reverse();
        }
        None
    }
}

/// 鍵に当たるまとめ書きの、指す表と残りの字。
fn matching<'a>(
    rows: impl IntoIterator<Item = &'a BulkRef>,
    key: &'a str,
) -> impl Iterator<Item = (usize, &'a str)> {
    rows.into_iter()
        .filter_map(move |row| Some((row.table, key.strip_prefix(&row.prefix)?)))
}

#[cfg(test)]
#[path = "lent_keys_tests.rs"]
mod tests;
