//! 上の層の事情を下の層へ伝える印（忙しさの印と、起こすのを待たせる印）。

use std::collections::BTreeSet;

use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::{Resource, World};

/// 切替・読み直し・シェルとバルーンの切替を断ってほしい事情（理由の語の集まり）。
#[derive(Resource, Default, Debug)]
pub struct BusyMarks {
    raised: BTreeSet<&'static str>,
}

impl BusyMarks {
    /// 理由の語を立てる・下ろす。
    pub fn set(&mut self, word: &'static str, raised: bool) {
        if raised {
            self.raised.insert(word);
        } else {
            self.raised.remove(word);
        }
    }

    /// 理由の語が立っているか。
    pub fn is_raised(&self, word: &'static str) -> bool {
        self.raised.contains(word)
    }
}

/// 理由の語が立っているか（資源が無ければ偽）。
pub fn is_busy(world: &World, word: &'static str) -> bool {
    world
        .get_resource::<BusyMarks>()
        .is_some_and(|marks| marks.is_raised(word))
}

/// このフォルダへの切替では、降ろした後に起こすのを待たせる（高々 1 件）。
#[derive(Resource, Default, Debug)]
pub struct BootHold(pub Option<BootHoldFor>);

/// 起こすのを待たせる切替先と、切替を頼んだ席。
#[derive(Debug)]
pub struct BootHoldFor {
    /// 切替先のフォルダ名。
    pub folder: String,
    /// 切替を頼んだ席（決まっていなければ `None`）。
    pub seat: Option<GhostSeatId>,
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
