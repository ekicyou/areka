//! 借り口の表: 借りたサーフェスの持ち主と、着せ替えの鍵とアニメーションの番号の対応。

use std::collections::BTreeMap;
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::package::ScopeBinds;
use areka_parsers::shell::{LenderId, SortOrder};
use bevy_ecs::prelude::Resource;

use crate::lent_keys::LentKeys;
use crate::world::{AliasMap, AssetColorSpace, DEFAULT_ANIMATION_SORT, EmoWorld};

/// 借り口を読み直しをまたいで見分ける鍵（フォルダと側の組）。合成シェルが直に借りたとき、`borrower` の側は 0 に固定する。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LenderKey {
    /// 借りる側のシェルのフォルダと側。
    pub borrower: (String, u32),
    /// 相手のフォルダと側。
    pub lender: (String, u32),
}

/// 借り口 1 つの、相手のシェルから決まる値。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LenderFacts {
    /// 読み直しをまたいで見分ける鍵。
    pub key: LenderKey,
    /// 絵の組（相手のフォルダ 1 つに 1 つ）。
    pub set: SetId,
    /// 絵の素材の色空間。
    pub asset_space: AssetColorSpace,
    /// `animation-sort` の値（書かれていなければ `None`）。
    pub animation_sort: Option<SortOrder>,
    /// 相手のその側の着せ替えの表。間のシェルの上書きを重ねた後。
    pub binds: ScopeBinds,
    /// 合成シェルが直に借りたか。
    pub direct: bool,
}

/// 借りたサーフェスの、記録に書く出どころ（相手のフォルダの字・側・相手での番号）。
pub(crate) type Origin<'a> = (&'a str, u32, u32);

/// サーフェスの記録 1 行。自前（出どころが `None`）なら `$level`、借りたサーフェスなら、
/// 割り当てた番号の代わりに出どころを書いて `debug!`。
macro_rules! log_surface {
    ($origin:expr, $level:ident, $([$($head:tt)+],)? $id:ident = $surface:expr, $($rest:tt)+) => {
        match $origin {
            None => tracing::$level!(
                target: "areka_emo_compose",
                $($($head)+,)?
                $id = $surface,
                $($rest)+
            ),
            Some((lender, side, number)) => tracing::debug!(
                target: "areka_emo_compose",
                $($($head)+,)?
                lender,
                side,
                $id = number,
                $($rest)+
            ),
        }
    };
}
pub(crate) use log_surface;

/// 畳み込みが記録のために引く借り口の表（面の表を組む入口が畳み込みの前に置く）。
#[derive(Resource)]
pub(crate) struct LentTable(pub(crate) Arc<Lenders>);

/// どの着せ替えの集合にも入らない鍵。
const NEVER_WORN: u32 = u32::MAX;

/// 借り口の表。空なら合成シェルでない。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lenders {
    home: Option<String>,
    facts: Vec<LenderFacts>,
    surfaces: BTreeMap<u32, (LenderId, u32)>,
    gates: BTreeMap<(LenderId, u32), u32>,
    bindgroups: BTreeMap<u32, (LenderId, u32)>,
    writers: BTreeMap<(u32, u32), LenderId>,
}

impl Lenders {
    /// 合成シェルの表を組む。`facts` は借り口 1 番から順に並べる。`surfaces` は割り当てた番号 →（借り口, 相手での番号）、
    /// `gates` は（借り口, 着せ替えの番号）→ 鍵で、鍵どうしは重ならない。
    pub fn new(
        home: String,
        facts: Vec<LenderFacts>,
        surfaces: BTreeMap<u32, (LenderId, u32)>,
        gates: BTreeMap<(LenderId, u32), u32>,
    ) -> Self {
        let bindgroups: BTreeMap<_, _> = gates.iter().map(|(&from, &gate)| (gate, from)).collect();
        debug_assert_eq!(bindgroups.len(), gates.len(), "着せ替えの鍵が重なっている");
        Self {
            home: Some(home),
            facts,
            surfaces,
            gates,
            bindgroups,
            writers: BTreeMap::new(),
        }
    }

    /// 借りたサーフェスに借りる側が足したアニメーション（割り当てた番号, アニメーションの番号）→ 足したシェルの借り口
    /// （合成シェル自身は 0）を載せる。相手のそのサーフェスに在る番号は入れない。
    pub fn with_writers(mut self, writers: BTreeMap<(u32, u32), LenderId>) -> Self {
        self.writers = writers;
        self
    }

    /// 合成シェルのフォルダの字（合成シェルでなければ `None`）。
    pub(crate) fn home(&self) -> Option<&str> {
        self.home.as_deref()
    }

    /// 割り当てた番号 →（借り口, 相手での番号）。
    pub(crate) fn surfaces(&self) -> &BTreeMap<u32, (LenderId, u32)> {
        &self.surfaces
    }

    /// 合成シェルの表か（相手が 1 つも見つからなくても真）。
    pub fn is_composite(&self) -> bool {
        self.home.is_some()
    }

    /// 借り口の値（合成シェル自身の 0 と、無い番号は `None`）。
    pub fn facts(&self, lender: LenderId) -> Option<&LenderFacts> {
        self.facts.get(lender.0.checked_sub(1)? as usize)
    }

    /// サーフェスの借り口と相手での番号。自前なら `None`。
    pub fn lent(&self, surface: u32) -> Option<(LenderId, u32)> {
        self.surfaces.get(&surface).copied()
    }

    /// サーフェスの記録に書く出どころ。自前なら `None`。
    pub(crate) fn origin(&self, surface: u32) -> Option<Origin<'_>> {
        let (lender, number) = self.lent(surface)?;
        let (folder, side) = &self.facts(lender)?.key.lender;
        Some((folder, *side, number))
    }

    /// アニメーションを書いたシェルの借り口。自前と、借りたサーフェスに足した自前のアニメーションは 0。
    pub fn animation_lender(&self, surface: u32, animation: u32) -> LenderId {
        if let Some(&writer) = self.writers.get(&(surface, animation)) {
            return writer;
        }
        self.lent(surface)
            .map_or(LenderId::default(), |(lender, _)| lender)
    }

    /// 着せ替えの鍵。自前のアニメーションは番号のまま、相手の着せ替えの表に無い番号は誰も着ない鍵。
    pub fn gate(&self, surface: u32, animation: u32) -> u32 {
        self.gate_of(self.animation_lender(surface, animation), animation)
            .unwrap_or(NEVER_WORN)
    }

    /// 借り口の着せ替えの番号の鍵（相手の着せ替えの表に無い番号は `None`）。
    pub fn gate_of(&self, lender: LenderId, bindgroup: u32) -> Option<u32> {
        if lender == LenderId::default() {
            return Some(bindgroup);
        }
        self.gates.get(&(lender, bindgroup)).copied()
    }

    /// 借り口の絵の組（自前なら `own`）。表に無い借り口は、よその絵を当てずに `None`。
    pub(crate) fn set_of(&self, lender: LenderId, own: SetId) -> Option<SetId> {
        if lender == LenderId::default() {
            return Some(own);
        }
        let set = self.facts(lender).map(|facts| facts.set);
        if set.is_none() {
            tracing::error!(
                target: "areka_emo_compose",
                lender = lender.0,
                "借り口の表に無い借り口の絵: 束縛しない"
            );
        }
        set
    }

    /// サーフェスの重なりの順（自前なら `own`・相手に書かれていなければ既定）。
    pub(crate) fn animation_sort<'a>(&'a self, surface: u32, own: &'a SortOrder) -> &'a SortOrder {
        match self.lent(surface) {
            None => own,
            Some((lender, _)) => self
                .facts(lender)
                .and_then(|facts| facts.animation_sort.as_ref())
                .unwrap_or(&DEFAULT_ANIMATION_SORT),
        }
    }

    /// サーフェスの中で、鍵 `gate` が指すアニメーションの番号。
    pub fn animation_of(&self, surface: u32, gate: u32) -> Option<u32> {
        let (lender, animation) = self
            .bindgroups
            .get(&gate)
            .copied()
            .unwrap_or((LenderId::default(), gate));
        (self.animation_lender(surface, animation) == lender).then_some(animation)
    }
}

impl EmoWorld {
    /// 借り口の表と鍵の表を載せる。[`EmoWorld::bind_atlas`] の前に 1 度だけ呼ぶ。
    pub fn set_lenders(&mut self, lenders: Arc<Lenders>, keys: LentKeys) {
        self.lenders = lenders;
        self.world_mut().resource_mut::<AliasMap>().0.lent = keys;
    }

    /// 借り口の表（載せていなければ空の表）。
    pub fn lenders(&self) -> &Arc<Lenders> {
        &self.lenders
    }

    /// 絵の組ごとの素材の色空間（添字は [`SetId`]・0 は合成シェル自身）。
    pub fn asset_spaces(&self) -> Vec<AssetColorSpace> {
        let mut spaces = vec![self.asset_space()];
        for facts in &self.lenders.facts {
            let set = facts.set.0 as usize;
            if spaces.len() <= set {
                spaces.resize(set + 1, self.asset_space());
            }
            spaces[set] = facts.asset_space;
        }
        spaces
    }
}

#[cfg(test)]
#[path = "lenders_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "lenders_plan_tests.rs"]
mod plan_tests;
