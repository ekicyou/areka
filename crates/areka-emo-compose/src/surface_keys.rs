//! 面の指定に使う名前の表（キャラクターごとの別名・頭の無い別名・surface ブレスの名前・借り口の鍵の表）。

use std::collections::BTreeMap;

use areka_parsers::shell::AliasOwner;

use crate::lent_keys::{LentKeys, first_id};

/// `\s` の鍵を引いた答え。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAnswer {
    /// 隠す（`-1`）。
    Hide,
    /// このサーフェスを出す（シェルに在るとは限らない）。
    Surface(u32),
    /// 解けない。
    Unresolved,
}

/// 面の指定に使う名前の表。キャラクターごとの別名と、全キャラクター共通の別名と面の名前を分けて持つ。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceKeys {
    characters: BTreeMap<u32, BTreeMap<String, Vec<u32>>>,
    names: BTreeMap<String, Vec<u32>>,
    shared: BTreeMap<String, Vec<u32>>,
    pub(crate) lent: LentKeys,
}

impl SurfaceKeys {
    /// そのキャラクターの `\s[key]` を解く。
    ///
    /// 順: `-1` → 頭の無い別名 → キャラクターの別名 → 面の名前 → 在る番号 → まとめ書き → どこにも無い番号。
    /// 別名と名前は字面で引き、番号の並びが空なら無いものとして次へ進み、並びの先頭を採る。
    /// `character` が None なら、キャラクターの表は引かない。
    pub fn resolve(&self, character: Option<u32>, key: &str) -> KeyAnswer {
        let number = key.parse::<i64>().ok();
        if number == Some(-1) {
            return KeyAnswer::Hide;
        }
        let aliases = character.and_then(|n| self.characters.get(&n));
        if let Some(id) = first_id([Some(&self.shared), aliases, Some(&self.names)], key) {
            return KeyAnswer::Surface(id);
        }
        let number = number.and_then(|n| u32::try_from(n).ok());
        number
            .filter(|n| self.lent.known.contains(n))
            .or_else(|| self.lent.find(character, key))
            .or(number)
            .map_or(KeyAnswer::Unresolved, KeyAnswer::Surface)
    }

    /// 最初に出すサーフェスの候補 `number` の行き先。合成シェルに `number` が無ければ、そのキャラクターの
    /// 別名（並びの先頭）・まとめ書きの順に引く。先が無いときと、合成シェルでないときは `number` のまま。
    pub fn initial_surface(&self, character: u32, number: u32) -> u32 {
        let known = &self.lent.known;
        if known.contains(&number) {
            return number;
        }
        let key = number.to_string();
        first_id([self.characters.get(&character)], &key)
            .or_else(|| self.lent.find(Some(character), &key))
            .filter(|id| known.contains(id))
            .unwrap_or(number)
    }

    /// 別名かまとめ書きをキャラクターのブレスに持つキャラクターの番号（重なりうる）。
    pub fn characters(&self) -> impl Iterator<Item = u32> + '_ {
        (self.characters.keys())
            .chain(self.lent.scope_bulks.keys())
            .copied()
    }

    /// そのキャラクターの別名（無ければ None）。
    pub fn character_alias(&self, character: u32, key: &str) -> Option<&[u32]> {
        self.characters.get(&character)?.get(key).map(Vec::as_slice)
    }

    /// surface ブレスの name（無ければ None）。
    pub fn surface_name(&self, key: &str) -> Option<&[u32]> {
        self.names.get(key).map(Vec::as_slice)
    }

    /// 頭の無い `surface.alias` の別名（無ければ None）。
    pub fn shared_alias(&self, key: &str) -> Option<&[u32]> {
        self.shared.get(key).map(Vec::as_slice)
    }

    /// 後勝ちで載せる。知らない持ち主は載せず false。
    pub fn insert(&mut self, owner: AliasOwner, key: String, ids: Vec<u32>) -> bool {
        match owner {
            AliasOwner::Character(n) => {
                self.characters.entry(n).or_default().insert(key, ids);
            }
            AliasOwner::SurfaceName => {
                self.names.insert(key, ids);
            }
            AliasOwner::Shared => {
                self.shared.insert(key, ids);
            }
            _ => return false,
        }
        true
    }

    /// 別名も面の名前も 1 つも無いとき true。
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
            && self.shared.is_empty()
            && self.characters.values().all(BTreeMap::is_empty)
    }
}

impl From<BTreeMap<String, Vec<u32>>> for SurfaceKeys {
    fn from(names: BTreeMap<String, Vec<u32>>) -> Self {
        Self {
            names,
            ..Self::default()
        }
    }
}
