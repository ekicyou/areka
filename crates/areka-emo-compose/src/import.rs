//! 取り込んだ絵（pattern定義の描画メソッド `import`）の表。
//!
//! [`crate::EmoWorld::bind_atlas`] の子への分解の後・外形の前に 1 度だけ、全部の面（シェルの面も
//! バルーンの面も同じに）の `import` の行を絵のコマの列へ解く。同じ画像は 1 つの列を共有する。
//! 動きの状態は持たない（animation の再生が持つ）。
//!
//! 記録は出さない（面の表はスコープの数だけ組まれる）。事実を値で返し、記録は seriko の表が出す。

use std::collections::BTreeMap;

use areka_emo_atlas::{AtlasTable, ElementId, SetId};
use areka_parsers::shell::{Animation, Interval};
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

use crate::film::{FilmSkipReason, check};
use crate::lenders::Lenders;
use crate::normalized::SurfaceMaster;
use crate::pattern::ImportFrame;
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

/// `import` を含む `always` の経過 0 の答え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportRest {
    /// 何も描かない（1 周目の冒頭の待ち・描くコマがまだ無い）。
    Nothing,
    /// animation の中の書いた位置の pattern定義（今までの経過 0 の pattern と同じ扱い）。
    Pattern(usize),
    /// 取り込んだ絵のコマ。
    Picture(ImportFrame),
}

/// 純 `bind` の着せ替えの中の `import` の行 1 つの子の定義。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportChild {
    /// `sheets` の親の絵の番号。
    pub sheet: u32,
    /// 冒頭の待ち（pattern定義の欄 3・ミリ秒）。
    pub wait_ms: u32,
    /// 経過 0 に描く絵の番号（冒頭の待ちが 0 より大きければ `None`）。
    pub rest: Option<u32>,
}

/// 面の表 1 つぶんの取り込んだ絵（`import` の行が無ければ空）。
#[derive(Debug, Default, Resource)]
pub struct ImportTable {
    pub(crate) rows: BTreeMap<ImportKey, ImportUse>,
    pub(crate) sheets: BTreeMap<u32, ImportSheet>,
    pub(crate) rests: BTreeMap<(u32, u32), ImportRest>,
    pub(crate) children: BTreeMap<ImportKey, ImportChild>,
    /// 面の番号 → animation の書いた順 → pattern の書いた順。
    pub(crate) issues: Vec<ImportIssue>,
}

pub(crate) static EMPTY_TABLE: ImportTable = ImportTable {
    rows: BTreeMap::new(),
    sheets: BTreeMap::new(),
    rests: BTreeMap::new(),
    children: BTreeMap::new(),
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

    /// `import` を含む `always` の animation の経過 0 の答え。
    pub fn rest(&self, surface: u32, animation: u32) -> Option<ImportRest> {
        self.rests.get(&(surface, animation)).copied()
    }

    /// 着せ替えの中の行の子（`Sheet` の行だけ・`Skipped` は `None`）。
    pub fn child(&self, key: ImportKey) -> Option<ImportChild> {
        self.children.get(&key).copied()
    }

    /// 着せ替えの中の行の子の全部（鍵の昇順）。
    pub fn children(&self) -> impl Iterator<Item = (ImportKey, ImportChild)> + '_ {
        self.children.iter().map(|(k, c)| (*k, *c))
    }

    /// 記録の要る行。
    pub fn issues(&self) -> &[ImportIssue] {
        &self.issues
    }
}

/// 束縛の済んだ面の表の `import` の行を解き、[`ImportTable`] を置く（モジュール冒頭）。絵は animation の借り口の
/// 組から引く（自前なら `set`）。
pub(crate) fn bind_imports(world: &mut World, lenders: &Lenders, atlas: &AtlasTable, set: SetId) {
    bind_imports_by(world, |key, path| {
        let set = lenders.set_of(lenders.animation_lender(key.surface, key.animation), set)?;
        let parent = atlas.resolve(set, path)?;
        let reason = first_frame_reason(parent, atlas);
        Some((sheet_of(parent, atlas, reason.is_none()), reason))
    });
}

/// [`bind_imports`] の中身。行の位置と欄 2 のパスから絵のコマの列（`frames[0]` が親）と 1 枚目だけの理由を引く答えを受ける
/// （焼けていなければ `None`）。
pub(crate) fn bind_imports_by(
    world: &mut World,
    mut resolve: impl FnMut(ImportKey, &str) -> Option<(ImportSheet, Option<FirstFrameReason>)>,
) {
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
                    resolve(key, &pattern.target).ok_or(ImportIssueKind::NotBaked)
                };
                let (used, kind) = match found {
                    Ok((sheet, reason)) => {
                        let parent = sheet.frames[0];
                        table.sheets.entry(parent).or_insert(sheet);
                        (
                            ImportUse::Sheet(parent),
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
            bind_answers(&mut table, master.id, animation);
        }
    }
    world.insert_resource(table);
}

/// `import` を含む animation の、`always` の経過 0 の答えと純 `bind` の行の子の定義を表へ足す。
fn bind_answers(table: &mut ImportTable, surface: u32, animation: &Animation) {
    let is_import =
        |p: &areka_parsers::shell::Pattern| pattern_word(p.method.as_str()) == PatternWord::Import;
    if !animation.patterns.iter().any(is_import) {
        return;
    }
    let sheet_at = |table: &ImportTable, position: usize| {
        let key = ImportKey {
            surface,
            animation: animation.id,
            position,
        };
        match table.rows.get(&key) {
            Some(ImportUse::Sheet(parent)) => Some((key, *parent)),
            _ => None,
        }
    };
    if animation.interval.is_always() {
        // 時刻 0 のあいだ最後の候補を更新し、待ちのある行で止める（番号, 書いた位置の順）。
        let mut order: Vec<usize> = (0..animation.patterns.len()).collect();
        order.sort_by_key(|&i| (animation.patterns[i].index, i));
        let mut rest = ImportRest::Nothing;
        'walk: for i in order {
            let pattern = &animation.patterns[i];
            if pattern.wait.min() > 0 {
                break;
            }
            if !is_import(pattern) {
                rest = ImportRest::Pattern(i);
            } else if let Some((_, parent)) = sheet_at(table, i) {
                let sheet = &table.sheets[&parent];
                for (&picture, &delay) in sheet.frames.iter().zip(&sheet.delays_ms) {
                    rest = ImportRest::Picture(ImportFrame {
                        picture,
                        x: pattern.x,
                        y: pattern.y,
                    });
                    if delay > 0 {
                        break 'walk;
                    }
                }
            }
        }
        table.rests.insert((surface, animation.id), rest);
    } else if matches!(animation.interval, Interval::Bind) {
        for (i, pattern) in animation.patterns.iter().enumerate() {
            let Some((key, parent)) = sheet_at(table, i) else {
                continue;
            };
            let sheet = &table.sheets[&parent];
            let rest = (pattern.wait.min() == 0).then(|| {
                let moving = sheet.delays_ms.iter().position(|&d| d > 0).unwrap_or(0);
                sheet.frames[moving]
            });
            table.children.insert(
                key,
                ImportChild {
                    sheet: parent,
                    wait_ms: pattern.wait.min(),
                    rest,
                },
            );
        }
    }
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
