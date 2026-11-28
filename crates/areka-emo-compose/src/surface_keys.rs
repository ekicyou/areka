//! 面の指定に使う名前の表（キャラクターごとの別名と surface ブレスの名前）。

use std::collections::BTreeMap;

use areka_parsers::shell::AliasOwner;

/// 面の指定に使う名前の表。キャラクターごとの別名と、全キャラクター共通の面の名前を分けて持つ。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceKeys {
    characters: BTreeMap<u32, BTreeMap<String, Vec<u32>>>,
    names: BTreeMap<String, Vec<u32>>,
}

impl SurfaceKeys {
    /// そのキャラクターの別名（無ければ None）。
    pub fn character_alias(&self, character: u32, key: &str) -> Option<&[u32]> {
        self.characters.get(&character)?.get(key).map(Vec::as_slice)
    }

    /// surface ブレスの name（無ければ None）。
    pub fn surface_name(&self, key: &str) -> Option<&[u32]> {
        self.names.get(key).map(Vec::as_slice)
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
            _ => return false,
        }
        true
    }

    /// 別名も面の名前も 1 つも無いとき true。
    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.characters.values().all(BTreeMap::is_empty)
    }
}

impl From<BTreeMap<String, Vec<u32>>> for SurfaceKeys {
    fn from(names: BTreeMap<String, Vec<u32>>) -> Self {
        Self {
            characters: BTreeMap::new(),
            names,
        }
    }
}
