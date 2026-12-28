//! 取り込んだシェルを、絵の組ごとの焼く一覧へ分ける。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use areka_emo_atlas::SetId;
use areka_emo_compose::Lenders;
use areka_emo_compose::fold::{MAX_COPIED_LINES, expand_targets};
use areka_parsers::shell::{
    Animation, DrawMethod, Element, ElementOptions, ElementPath, LenderId, PatternWord, Surface,
    pattern_word, same_canonical,
};

const ASIS: &str = "asis";

/// 借り口の絵の組（合成シェル自身は 0）。
pub(crate) fn set_of(lenders: &Lenders, lender: LenderId) -> SetId {
    lenders.facts(lender).map_or(SetId(0), |facts| facts.set)
}

/// 絵の組 1 つの焼く一覧。
#[derive(Default)]
pub(crate) struct BakeList {
    pub surfaces: Vec<Surface>,
    /// `surfaces` のうち `surface.append` のブレスの範囲。
    pub appends: Range<usize>,
}

/// `sets` 個の組ごとの焼く一覧（添字は [`SetId`]）。
///
/// `element` は絵の持ち主の組へ、`import` の行は書いたシェルの組へ、写さずに移す。その組に絵の無いブレスは
/// 置かない。`writers` はブレスごとの書いたシェルの借り口（足りない分は自前）。`import` の行は書いたシェルの組に
/// 移すので、相手と番号が重なって捨てられる行も、相手のフォルダを開かない。見出しは自前の組だけに残す
/// （焼く段は自前の組の見出しだけを記録する）。
pub(crate) fn split_by_set(
    surfaces: Vec<Surface>,
    appends: &Range<usize>,
    writers: &[LenderId],
    lenders: &Lenders,
    sets: usize,
) -> Vec<BakeList> {
    let mut lists: Vec<BakeList> = (0..sets).map(|_| BakeList::default()).collect();
    let asis = asis_pictures(&surfaces, lenders);
    for (at, surface) in surfaces.into_iter().enumerate() {
        let mut parts: BTreeMap<u32, (Vec<Element>, Vec<Animation>)> = BTreeMap::new();
        for element in surface.elements {
            let set = set_of(lenders, element.path.lender()).0;
            parts.entry(set).or_default().0.push(element);
        }
        let writer = set_of(lenders, writers.get(at).copied().unwrap_or_default()).0;
        for mut animation in surface.animations {
            let patterns = &mut animation.patterns;
            patterns.retain(|p| pattern_word(p.method.as_str()) == PatternWord::Import);
            if !patterns.is_empty() {
                parts.entry(writer).or_default().1.push(animation);
            }
        }
        let mut targets = surface.targets;
        for (set, (elements, animations)) in parts {
            let Some(list) = lists.get_mut(set as usize) else {
                continue;
            };
            list.appends.start += usize::from(at < appends.start);
            list.appends.end += usize::from(at < appends.end);
            list.surfaces.push(Surface {
                targets: match set {
                    0 => std::mem::take(&mut targets),
                    _ => Vec::new(),
                },
                elements,
                collisions: Vec::new(),
                animations,
            });
        }
    }
    for (set, element) in asis {
        if let Some(list) = lists.get_mut(set as usize) {
            list.surfaces.push(Surface {
                targets: Vec::new(),
                elements: vec![element],
                collisions: Vec::new(),
                animations: Vec::new(),
            });
        }
    }
    lists
}

/// `asis` のコマが指すサーフェスのうち、組の中に絵を 1 枚だけ持つものの絵を、`asis` で置く行にしたもの。
///
/// 焼く段は、組ごとの一覧に全部のコマと見出しが在るときに同じ絵を選ぶ。全部を組の数だけ写さずに済むよう、
/// 選んだ結果だけを渡す。
fn asis_pictures(surfaces: &[Surface], lenders: &Lenders) -> Vec<(u32, Element)> {
    let animations = surfaces.iter().flat_map(|s| &s.animations);
    let targets: BTreeSet<i64> = animations
        .flat_map(|a| &a.patterns)
        .filter(|p| same_canonical(p.method.as_str(), ASIS))
        .map(|p| p.surface_id)
        .collect();
    if targets.is_empty() {
        return Vec::new();
    }
    // 2 枚目が在れば `None`。
    let mut only: BTreeMap<(u32, u32), Option<&str>> = BTreeMap::new();
    for surface in surfaces {
        let ids = expand_targets(&surface.targets);
        // 畳み込みが捨てる大きさのブレスは、どのサーフェスにも入らない。
        if ids.len().saturating_mul(surface.elements.len()) > MAX_COPIED_LINES {
            continue;
        }
        for id in ids.into_iter().filter(|&id| targets.contains(&id.into())) {
            for element in &surface.elements {
                let set = set_of(lenders, element.path.lender()).0;
                let picture = only.entry((set, id));
                picture
                    .and_modify(|picture| *picture = None)
                    .or_insert(Some(element.path.as_str()));
            }
        }
    }
    let pictures = only.into_iter();
    let pictures: BTreeSet<(u32, &str)> = pictures
        .filter_map(|((set, _), picture)| Some((set, picture?)))
        .collect();
    let element = |path: &str| Element {
        layer: 0,
        path: ElementPath::new(path.to_string()),
        x: 0,
        y: 0,
        method: DrawMethod::new(ASIS.to_string()),
        options: ElementOptions::new(String::new()),
    };
    let pictures = pictures.into_iter();
    pictures.map(|(set, path)| (set, element(path))).collect()
}

#[cfg(test)]
#[path = "shell_weave_sets_tests.rs"]
mod tests;
