//! 再生表の `import` の行を取り込んだ絵のコマの列へ広げる。
//!
//! 絵のコマの列は合成の取り込んだ絵の表（[`EmoWorld::import_table`]）が正本で、ここはそれを時間の並び
//! （[`LoopFrame`] の列）にするだけ。着せ替えの中の行の子の表も同じ列から作る。記録の要る行は表を作るときに
//! 1 件 1 行で出す。

use std::collections::BTreeMap;

use areka_emo_compose::{
    ComposeMethod, EmoWorld, FirstFrameReason, ImportIssueKind, ImportKey, ImportSheet, ImportUse,
    PatternWord, pattern_word,
};
use areka_parsers::shell::{Animation, Pattern};
use dola::TimeSpan;

use crate::table::{
    FrameAct, FrameWait, LapLength, LoopAnimation, LoopFrame, LoopTrigger, always_trigger,
    total_wait,
};

fn is_import(p: &Pattern) -> bool {
    pattern_word(p.method.as_str()) == PatternWord::Import
}

/// `import` の行を 1 つでも含む animation か。
pub(crate) fn has_import(a: &Animation) -> bool {
    a.patterns.iter().any(is_import)
}

/// `import` の行 1 つのコマの列（再生表の展開と取り込んだ絵の子の列の唯一の作り方）。
///
/// 1 枚目の待ちは冒頭の待ち、k 枚目の待ちは k−1 枚目のコマの待ち。最後のコマの待ちが 0 より大きければ、
/// 同じ絵のコマをその待ちで 1 枚足す（最後のコマもその待ちの間出しておく）。待ちは置き換えない。
/// 描かない行は冒頭の待ちを持つ働きのコマ 1 枚。
pub(crate) fn row_frames(world: &EmoWorld, key: ImportKey, pattern: &Pattern) -> Vec<LoopFrame> {
    let imports = world.import_table();
    let sheet = match imports.row(key) {
        Some(ImportUse::Sheet(parent)) => imports.sheet(parent),
        Some(ImportUse::Skipped) | None => None,
    };
    let Some(sheet) = sheet else {
        return vec![crate::table_calls::loop_frame(pattern)];
    };
    sheet_frames(sheet, pattern.wait.into(), pattern.x, pattern.y)
}

fn sheet_frames(sheet: &ImportSheet, first_wait: FrameWait, x: i64, y: i64) -> Vec<LoopFrame> {
    let marker = sheet
        .frames
        .last()
        .copied()
        .filter(|_| sheet.delays_ms.last().is_some_and(|&d| d > 0));
    let waits =
        std::iter::once(first_wait).chain(sheet.delays_ms.iter().copied().map(FrameWait::fixed));
    sheet
        .frames
        .iter()
        .copied()
        .chain(marker)
        .zip(waits)
        .map(|(picture, wait)| LoopFrame {
            surface_id: -1,
            picture: Some(picture),
            method: ComposeMethod::Overlay,
            act: FrameAct::Draw,
            wait,
            x,
            y,
        })
        .collect()
}

/// 着せ替えの中の行の子の表（行ごとに [`row_frames`] と同じ列・位置 0・終わりなしの `always`）。
///
/// 待ちの合計が 0 の行は作らない（止まった絵は合成が経過 0 の答えで描く）。
pub(crate) fn child_animations(world: &EmoWorld) -> BTreeMap<ImportKey, LoopAnimation> {
    let imports = world.import_table();
    imports
        .children()
        .filter_map(|(key, child)| {
            let frames = sheet_frames(
                imports.sheet(child.sheet)?,
                FrameWait::fixed(child.wait_ms),
                0,
                0,
            );
            let period = total_wait(&frames);
            (period > TimeSpan::ZERO).then_some((
                key,
                LoopAnimation {
                    id: 0,
                    gate: 0,
                    trigger: LoopTrigger::Always {
                        lap: LapLength::Fixed(period),
                        laps: None,
                    },
                    needs_bind: false,
                    once_first: false,
                    hover: None,
                    options: Default::default(),
                    frames,
                },
            ))
        })
        .collect()
}

/// 取り込んだ絵の表の記録の要る行を 1 件 1 行の `warn!` にする（表を作るときに 1 度だけ呼ぶ）。
pub(crate) fn warn_issues(world: &EmoWorld) {
    for issue in world.import_table().issues() {
        let message = match issue.kind {
            ImportIssueKind::EmptyName => "seriko table: import のファイル名が無いので描かない",
            ImportIssueKind::NotBaked => "seriko table: import の画像が無いか読めないので描かない",
            ImportIssueKind::FirstFrameOnly(
                FirstFrameReason::AnimatedGif
                | FirstFrameReason::BrokenFrames
                | FirstFrameReason::ZeroTotalDelay,
            ) => "seriko table: import の画像を動く絵として扱えないので 1 枚目を 1 コマで描く",
        };
        tracing::warn!(
            surface_id = issue.key.surface,
            animation_id = issue.key.animation,
            pattern = issue.pattern,
            path = issue.path.as_str(),
            reason = ?issue.kind,
            "{message}"
        );
    }
}

/// 面ごとの表の `import` の行の位置のコマを [`row_frames`] の列で置き換え、`import` を含む `always` の
/// 周期を置き換えた後の待ちの合計で決める（合計 0 なら採らない）。
pub(crate) fn expand(world: &EmoWorld, table: &mut BTreeMap<u32, Vec<LoopAnimation>>) {
    for (&surface, animations) in table.iter_mut() {
        let Some(master) = world.surface(surface) else {
            continue;
        };
        animations.retain_mut(|l| {
            let Some(a) = master
                .animations
                .iter()
                .find(|a| a.id == l.id)
                .filter(|a| has_import(a))
            else {
                return true;
            };
            // 表のコマは pattern の番号の昇順に 1 対 1 で並ぶ（table.rs と同じ安定な並べ方）。
            let mut order: Vec<(usize, &Pattern)> = a.patterns.iter().enumerate().collect();
            order.sort_by_key(|(_, p)| p.index);
            debug_assert_eq!(order.len(), l.frames.len());
            let frames = std::mem::take(&mut l.frames);
            let mut shared = l.options.shared_patterns.is_some().then(Vec::new);
            l.frames = order
                .into_iter()
                .zip(frames)
                .flat_map(|((position, p), f)| {
                    let row = if is_import(p) {
                        let key = ImportKey {
                            surface,
                            animation: a.id,
                            position,
                        };
                        row_frames(world, key, p)
                    } else {
                        vec![f]
                    };
                    if let Some(s) = shared.as_mut() {
                        s.extend(std::iter::repeat_n(p.index, row.len()));
                    }
                    row
                })
                .collect();
            if let Some(s) = shared {
                l.options.shared_patterns = Some(s.into());
            }
            if !matches!(l.trigger, LoopTrigger::Always { .. }) {
                return true;
            }
            match always_trigger(surface, l.id, &l.frames) {
                Some(trigger) => {
                    l.trigger = trigger;
                    true
                }
                None => false,
            }
        });
    }
}

#[cfg(test)]
#[path = "table_import_tests.rs"]
mod tests;
