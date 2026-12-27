//! 借りたサーフェスを `\s` の鍵で引くための表（まとめ書きと相手ごとの表）。

use std::collections::{BTreeMap, BTreeSet};

/// まとめ書き 1 行（書いた順に見る）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BulkRef {
    /// `*` の前の字。
    pub prefix: String,
    /// 残りの字を引く表（[`LentKeys::tables`] の添字）。
    pub table: usize,
}

/// 相手 1 つの、その側で引く表。相手が合成シェルなら `bulks` で次の表を指す。
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// まとめ書きが指す表。
    pub tables: Vec<KeyTable>,
}
