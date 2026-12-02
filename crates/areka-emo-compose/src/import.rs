//! 取り込んだ絵（pattern定義の描画メソッド `import`）の表。
//!
//! [`crate::EmoWorld::bind_atlas`] の子への分解の後・外形の前に 1 度だけ、全部の面（シェルの面も
//! バルーンの面も同じに）の `import` の行を絵のコマの列へ解く。同じ画像は 1 つの列を共有する。
//! 動きの状態は持たない（animation の再生が持つ）。
//!
//! 記録は出さない（面の表はスコープの数だけ組まれる）。事実を値で返し、記録は seriko の表が出す。

use std::collections::BTreeMap;

use areka_emo_atlas::{AtlasTable, ElementId, SetId};
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

use crate::film::{FilmSkipReason, check};
use crate::normalized::SurfaceMaster;
use crate::pattern_word::{PatternWord, pattern_word};

/// `import` の行の位置（面の番号, animation の番号, animation の中の書いた位置）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImportKey {
    pub surface: u32,
    pub animation: u32,
    pub position: usize,
}

/// 取り込んだ絵のコマの列（親の絵 1 つに 1 つ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSheet {
    /// 記録に出す相対パス。
    pub path: String,
    /// コマの絵の番号（`ElementId` の値）。1 枚以上。`frames[0]` は親。
    pub frames: Vec<u32>,
    /// コマごとの「出しておく時間」（ミリ秒・0 は 0 のまま）。`frames` と同じ長さ。1 コマなら `[0]`。
    pub delays_ms: Vec<u32>,
    /// 全部のコマに共通の原寸（幅, 高さ）。
    pub original: (u32, u32),
}

/// 記録の要る行の理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportIssueKind {
    /// 欄 2 が空（描かない）。
    EmptyName,
    /// 焼けていない＝ファイルが無いか画像として読めない（描かない・読めなかった理由は焼く側の記録の同じパスの行）。
    NotBaked,
    /// 動く絵として扱えないので 1 枚目を 1 コマで描く。
    FirstFrameOnly(FirstFrameReason),
}

/// 1 枚目だけを描く理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstFrameReason {
    AnimatedGif,
    /// コマの並びが約束と違う（[`FilmSkipReason::BrokenFrames`] と同じ検査）。
    BrokenFrames,
    /// 待ちの合計が 0（[`FilmSkipReason::ZeroTotalDelay`] と同じ検査）。
    ZeroTotalDelay,
}

/// 記録の要る行 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportIssue {
    pub key: ImportKey,
    /// pattern定義の番号。
    pub pattern: u32,
    /// 欄 2 の原文。
    pub path: String,
    pub kind: ImportIssueKind,
}

/// 行の解き方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportUse {
    /// `sheets` の親の絵の番号。
    Sheet(u32),
    /// 描かない（理由は `issues`）。
    Skipped,
}

/// 面の表 1 つぶんの取り込んだ絵（`import` の行が無ければ空）。
#[derive(Debug, Default, Resource)]
pub struct ImportTable {
    pub(crate) rows: BTreeMap<ImportKey, ImportUse>,
    pub(crate) sheets: BTreeMap<u32, ImportSheet>,
    /// 面の番号 → animation の書いた順 → pattern の書いた順。
    pub(crate) issues: Vec<ImportIssue>,
}

pub(crate) static EMPTY_TABLE: ImportTable = ImportTable {
    rows: BTreeMap::new(),
    sheets: BTreeMap::new(),
    issues: Vec::new(),
};

impl ImportTable {
    /// 行 `key` の解き方（`import` の行でなければ `None`）。
    pub fn row(&self, key: ImportKey) -> Option<ImportUse> {
        self.rows.get(&key).copied()
    }

    /// 親の絵 `parent` の絵のコマの列。
    pub fn sheet(&self, parent: u32) -> Option<&ImportSheet> {
        self.sheets.get(&parent)
    }

    /// 記録の要る行。
    pub fn issues(&self) -> &[ImportIssue] {
        &self.issues
    }
}

/// 束縛の済んだ面の表の `import` の行を解き、[`ImportTable`] を置く（モジュール冒頭）。
pub(crate) fn bind_imports(world: &mut World, atlas: &AtlasTable, set: SetId) {
    let mut masters: Vec<&SurfaceMaster> = world.query::<&SurfaceMaster>().iter(world).collect();
    masters.sort_by_key(|m| m.id);

    let mut table = ImportTable::default();
    for master in masters {
        for animation in &master.animations {
            for (position, pattern) in animation.patterns.iter().enumerate() {
                if pattern_word(pattern.method.as_str()) != PatternWord::Import {
                    continue;
                }
                let key = ImportKey {
                    surface: master.id,
                    animation: animation.id,
                    position,
                };
                let found = if pattern.target.is_empty() {
                    Err(ImportIssueKind::EmptyName)
                } else {
                    atlas
                        .resolve(set, &pattern.target)
                        .ok_or(ImportIssueKind::NotBaked)
                };
                let (used, kind) = match found {
                    Ok(parent) => {
                        let reason = first_frame_reason(parent, atlas);
                        table
                            .sheets
                            .entry(parent.0)
                            .or_insert_with(|| sheet_of(parent, atlas, reason.is_none()));
                        (
                            ImportUse::Sheet(parent.0),
                            reason.map(ImportIssueKind::FirstFrameOnly),
                        )
                    }
                    Err(kind) => (ImportUse::Skipped, Some(kind)),
                };
                table.rows.insert(key, used);
                if let Some(kind) = kind {
                    table.issues.push(ImportIssue {
                        key,
                        pattern: pattern.index,
                        path: pattern.target.clone(),
                        kind,
                    });
                }
            }
        }
    }
    world.insert_resource(table);
}

/// 動く絵として扱えない理由（動く絵で検査に落ちた・動く GIF）。1 枚だけの絵と 1 枚へ縮めた動く絵は `None`。
fn first_frame_reason(parent: ElementId, atlas: &AtlasTable) -> Option<FirstFrameReason> {
    match atlas.animation(parent) {
        Some(anim) => check(parent, anim, atlas).err().map(|reason| match reason {
            FilmSkipReason::BrokenFrames => FirstFrameReason::BrokenFrames,
            FilmSkipReason::ZeroTotalDelay => FirstFrameReason::ZeroTotalDelay,
        }),
        None => atlas
            .is_animated_gif(parent)
            .then_some(FirstFrameReason::AnimatedGif),
    }
}

/// 親 `parent` の絵のコマの列（`moving` で動く絵なら全部のコマ、そうでなければ 1 枚目の 1 コマ）。
fn sheet_of(parent: ElementId, atlas: &AtlasTable, moving: bool) -> ImportSheet {
    let original = atlas.entry(parent).original;
    let (frames, delays_ms) = match atlas.animation(parent) {
        Some(anim) if moving => (
            anim.frames.iter().map(|f| f.0).collect(),
            anim.delays_ms.clone(),
        ),
        _ => (vec![parent.0], vec![0]),
    };
    ImportSheet {
        path: atlas.key(parent).rel_path.clone(),
        frames,
        delays_ms,
        original: (original.w, original.h),
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
