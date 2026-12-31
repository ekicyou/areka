//! 上書きの記録。当てられなかった見出しと、上書きの中に書かれた誤り。

use std::collections::{BTreeSet, HashSet};

use areka_emo_compose::{BoxIssue, Lenders, NestIssue, ShapeIssue};
use areka_parsers::shell::{LenderId, PatternWord, pattern_word};

use super::Traced;
use super::log::{LenderLoad, TARGET, nest_surface, shape_surface, written};
use super::overrides::{NoteKind, OverrideNote, cut};
use crate::shell_target::issue_log::{log_box_issue, log_nest_issue, log_shape_issues};

/// 当てられなかった上書きを記録する。`notes` は合成シェルの書いた分。相手の中の見出しは、相手の作者の問題なので
/// `debug!` に留める。`names` は、合成シェルの読んだファイルの名前（読んだ順）。
pub(crate) fn log_overrides(notes: &[OverrideNote], names: &[String], traced: &Traced) {
    for note in notes.iter().chain(&traced.lent_notes) {
        let name = note.name.as_ref().map(written).unwrap_or_default();
        let (name, heading) = (name.as_str(), &*note.heading);
        let names = match note.writer {
            Some(writer) => &traced.shells[writer].files.names,
            None => names,
        };
        let file = match (note.file, names) {
            (Some(at), names) => Some(names[at].as_str()),
            (None, [only]) => Some(only.as_str()),
            (None, _) => None,
        };
        if let Some(writer) = note.writer {
            let event = match &*note.kind {
                NoteKind::Refused { .. } => "shell_lender_line_refused",
                NoteKind::NotFound(_) => "shell_lender_missing",
                NoteKind::Missing(_) => "shell_lender_surface_missing",
                NoteKind::Unused(_) => "shell_lender_override_unused",
                NoteKind::Early(_) => "shell_lender_append_early",
                NoteKind::Duplicate { .. } => "shell_lender_animation_duplicate",
            };
            let mut detail = format!("{:?}", note.kind);
            cut(&mut detail);
            tracing::debug!(
                target: TARGET,
                event,
                name,
                folder = %traced.shells[writer].dir.display(),
                file,
                heading,
                detail = %detail,
                "shell: 借りる相手の上書きを当てない"
            );
            continue;
        }
        match &*note.kind {
            NoteKind::Refused { text, reason } => tracing::warn!(
                target: TARGET,
                event = "shell_lender_line_refused",
                file,
                heading,
                text = text.as_str(),
                reason,
                "shell: 借りる書き方を断った"
            ),
            NoteKind::NotFound(miss) => tracing::warn!(
                target: TARGET,
                event = "shell_lender_missing",
                name,
                file,
                heading,
                searched = ?miss.searched,
                reason = miss.reason,
                "shell: 見出しの相手が見つからない"
            ),
            NoteKind::Missing(surfaces) => tracing::warn!(
                target: TARGET,
                event = "shell_lender_surface_missing",
                name,
                file,
                heading,
                ?surfaces,
                "shell: 借りる相手に無い番号は上書きしない"
            ),
            NoteKind::Unused(surfaces) => tracing::debug!(
                target: TARGET,
                event = "shell_lender_override_unused",
                name,
                file,
                heading,
                ?surfaces,
                "shell: 合成シェルが使っていない相手の番号は上書きしない"
            ),
            NoteKind::Early(surfaces) => tracing::warn!(
                target: TARGET,
                event = "shell_lender_append_early",
                name,
                file,
                heading,
                ?surfaces,
                "shell: surface で置き換える前に書いた surface.append は当てない"
            ),
            NoteKind::Duplicate {
                surfaces,
                animations,
            } => tracing::warn!(
                target: TARGET,
                event = "shell_lender_animation_duplicate",
                name,
                file,
                heading,
                ?surfaces,
                ?animations,
                "shell: animation番号の二重定義: 先に在る方を残し、後の行を捨てる"
            ),
        }
    }
}

/// 割り当てた番号を、相手の書かれた名前と相手での番号へ戻す。自前なら `None`。
pub(crate) fn written_number(
    traced: &Traced,
    lenders: &Lenders,
    surface: u32,
) -> Option<(String, u32)> {
    let (lender, n) = lenders.lent(surface)?;
    let entry = traced.lenders.get(lender.0 as usize - 1)?;
    Some((written(&entry.name), n))
}

/// 合成シェルの作者が書いた `element` の行（サーフェス, `element` の番号, 欄）。
pub(super) type OwnNests<'a> = HashSet<(u32, u32, &'a str)>;

/// 入れ子の報告が在るサーフェスの、合成シェルの作者が書いた行を集める。
pub(super) fn own_nests<'a>(load: &'a LenderLoad<'_>) -> OwnNests<'a> {
    let surfaces: BTreeSet<u32> = load.nest.iter().map(nest_surface).collect();
    let rows = surfaces.into_iter().flat_map(|id| {
        let master = load.world.surface(id).into_iter();
        let elements = master.flat_map(|master| &master.elements);
        elements.map(move |e| (id, e))
    });
    let own = rows.filter(|(_, e)| e.path.lender() == LenderId::default());
    own.map(|(id, e)| (id, e.layer, e.path.as_str())).collect()
}

/// 合成シェルの作者が書いた `element` の行の報告か。
pub(super) fn is_own_nest(own: &OwnNests<'_>, issue: &NestIssue) -> bool {
    match issue {
        NestIssue::MissingTarget {
            surface,
            element,
            target,
        } => own.contains(&(*surface, *element, target.as_str())),
        NestIssue::Cycle {
            surface,
            element,
            target,
        } => own.contains(&(*surface, *element, target.to_string().as_str())),
    }
}

/// 合成シェルの作者が書いたアニメーションの報告か。
pub(super) fn is_own_shape(load: &LenderLoad<'_>, issue: &ShapeIssue) -> bool {
    match issue {
        ShapeIssue::Cycle {
            surface, animation, ..
        }
        | ShapeIssue::UndrawnPattern {
            surface, animation, ..
        } => load.world.lenders().animation_lender(*surface, *animation) == LenderId::default(),
        ShapeIssue::UnknownAnimationSort { .. } => true,
    }
}

/// 借りたサーフェスに上書きで足した行の誤りを記録する。合成シェルの作者の行は、相手の名前と相手での番号で
/// `warn!` に（写しがいくつ在っても 1 行）、相手の作者の行は `debug!` にする。
pub(super) fn log_mistakes(load: &LenderLoad<'_>) {
    let lenders = load.world.lenders();
    let written = |surface| written_number(load.traced, lenders, surface);

    let mut seen = BTreeSet::new();
    let dangling: BTreeSet<u32> = load.dangling.iter().map(|&(surface, _)| surface).collect();
    for surface in dangling {
        let (Some((shell, n)), Some(master)) = (written(surface), load.world.surface(surface))
        else {
            continue;
        };
        let lender = lenders.lent(surface).map(|(lender, _)| lender);
        for animation in &master.animations {
            let writer = lenders.animation_lender(surface, animation.id);
            if Some(writer) == lender {
                continue;
            }
            for pattern in &animation.patterns {
                let Ok(target) = u32::try_from(pattern.surface_id) else {
                    continue;
                };
                if pattern_word(pattern.method.as_str()) != PatternWord::Draw
                    || !load.dangling.contains(&(surface, target))
                {
                    continue;
                }
                if writer != LenderId::default() {
                    // 指す番号は写すときに代わりの番号へ替わっているので書かない。
                    tracing::debug!(
                        target: TARGET,
                        name = shell.as_str(),
                        surface_id = n,
                        animation_id = animation.id,
                        "shell: 上書きのコマの相手の面が宣言も画像も無い（描かずに続行）"
                    );
                } else if seen.insert((shell.clone(), n, animation.id, target)) {
                    tracing::warn!(
                        target: TARGET,
                        shell = shell.as_str(),
                        surface_id = n,
                        animation_id = animation.id,
                        target,
                        "shell: コマの相手の面が宣言も画像も無い（描かずに続行）"
                    );
                }
            }
        }
    }

    let mut seen = HashSet::new();
    let own = own_nests(load);
    for issue in load.nest.iter().filter(|issue| is_own_nest(&own, issue)) {
        let Some((shell, n)) = written(nest_surface(issue)) else {
            continue;
        };
        let mut issue = issue.clone();
        match &mut issue {
            NestIssue::MissingTarget { surface, .. } | NestIssue::Cycle { surface, .. } => {
                *surface = n;
            }
        }
        if seen.insert((shell.clone(), issue.clone())) {
            log_nest_issue(&issue, Some(&shell));
        }
    }

    let mut seen = HashSet::new();
    let mut by_shell: Vec<(String, Vec<ShapeIssue>)> = Vec::new();
    for issue in load.shapes.iter().filter(|issue| is_own_shape(load, issue)) {
        let Some((shell, n)) = shape_surface(issue).and_then(written) else {
            continue;
        };
        let mut issue = issue.clone();
        match &mut issue {
            ShapeIssue::Cycle { surface, .. } | ShapeIssue::UndrawnPattern { surface, .. } => {
                *surface = n;
            }
            ShapeIssue::UnknownAnimationSort { .. } => {}
        }
        if !seen.insert((shell.clone(), issue.clone())) {
            continue;
        }
        match by_shell.last_mut() {
            Some((last, issues)) if *last == shell => issues.push(issue),
            _ => by_shell.push((shell, vec![issue])),
        }
    }
    for (shell, issues) in &by_shell {
        log_shape_issues(issues, Some(shell));
    }
}

/// 箱の報告を記録する。箱は合成シェルに書かれたものだけなので、借りたサーフェスの分も `warn!` にし、
/// 相手の名前と相手での番号で、写しがいくつ在っても 1 行にする。
pub(crate) fn log_box_issues(issues: &[BoxIssue], traced: Option<&Traced>, lenders: &Lenders) {
    let to_written = |surface: &mut u32| {
        let (shell, n) = written_number(traced?, lenders, *surface)?;
        *surface = n;
        Some(shell)
    };
    let mut seen = HashSet::new();
    for issue in issues {
        let mut issue = issue.clone();
        let (shell, child) = match &mut issue {
            BoxIssue::ElementBadNumber { surface, .. }
            | BoxIssue::ElementUnknownBrace { surface, .. }
            | BoxIssue::ElementBadPosition { surface, .. }
            | BoxIssue::ElementDuplicateName { surface, .. }
            | BoxIssue::ElementBelowImage { surface, .. }
            | BoxIssue::AppendTargetMissing { surface, .. } => (to_written(surface), None),
            BoxIssue::InChildSurface { parent, child, .. } => {
                (to_written(parent), to_written(child))
            }
            _ => (None, None),
        };
        if shell.is_none() || seen.insert((shell.clone(), issue.clone())) {
            log_box_issue(&issue, shell.as_deref(), child.as_deref());
        }
    }
}
