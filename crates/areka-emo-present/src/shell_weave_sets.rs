//! 取り込んだシェルを、絵の組ごとの焼く一覧へ分ける。

use areka_emo_atlas::SetId;
use areka_emo_compose::Lenders;
use areka_emo_compose::fold::expand_targets;
use areka_parsers::shell::{LenderId, PatternWord, Surface, pattern_word};

/// 借り口の絵の組（合成シェル自身は 0）。
pub(crate) fn set_of(lenders: &Lenders, lender: LenderId) -> SetId {
    lenders.facts(lender).map_or(SetId(0), |facts| facts.set)
}

/// `sets` 個の組ごとの焼く一覧（添字は [`SetId`]）。
///
/// どの組にも全部のブレスを同じ順に置き、`element` と `import` の行だけを、絵の持ち主の組に残す。
pub(crate) fn split_by_set(
    surfaces: &[Surface],
    lenders: &Lenders,
    sets: usize,
) -> Vec<Vec<Surface>> {
    let of_set = |set: SetId| {
        let mut surfaces = surfaces.to_vec();
        for surface in &mut surfaces {
            let elements = &mut surface.elements;
            elements.retain(|e| set_of(lenders, e.path.lender()) == set);
            let ids = expand_targets(&surface.targets);
            for animation in &mut surface.animations {
                let number = animation.id;
                let owned = ids
                    .iter()
                    .any(|&id| set_of(lenders, lenders.animation_lender(id, number)) == set);
                let patterns = &mut animation.patterns;
                patterns
                    .retain(|p| owned || pattern_word(p.method.as_str()) != PatternWord::Import);
            }
        }
        surfaces
    };
    (0..sets as u32).map(SetId).map(of_set).collect()
}

#[cfg(test)]
#[path = "shell_weave_sets_tests.rs"]
mod tests;
