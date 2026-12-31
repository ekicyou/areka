//! 読み込みの報告（キーフレーム・入れ子・形の誤り・箱）を記録の行にする（`shell_target` の子）。

use std::collections::BTreeSet;

use areka_emo_compose::keyframe::KeyframeIssue;
use areka_emo_compose::method::is_implemented_name;
use areka_emo_compose::{BoxIssue, Lenders, NestIssue, ShapeIssue};
use areka_parsers::shell::ElementLine;

use crate::shell_weave::Traced;
use crate::shell_weave::override_log::written_number;

const TARGET: &str = "areka_emo_present::shell_target";

/// 描かない element定義の行。読み手が描けないとした行の後に、画像の行のうち合成が描けない語のものを続ける。
pub(crate) fn undrawn_elements(
    mut undrawn: Vec<ElementLine>,
    images: Vec<ElementLine>,
) -> Vec<ElementLine> {
    let not_composed = |line: &ElementLine| !is_implemented_name(&line.method);
    undrawn.extend(images.into_iter().filter(not_composed));
    undrawn
}

/// キーフレームの間違いを 1 件 1 行にする。自前の行は `warn!`、借りた相手の行は相手の作者の問題なので `debug!`。
/// 借りたサーフェスは、相手の名前と相手での番号で書く。`names` は、自前の読んだファイルの名前（読んだ順）。
pub(crate) fn log_keyframe_issues(
    issues: &[KeyframeIssue],
    names: &[String],
    traced: Option<&Traced>,
    lenders: &Lenders,
) {
    let spelled = |surface| match traced.and_then(|t| written_number(t, lenders, surface)) {
        Some((shell, n)) => format!("{shell}:{n}"),
        None => surface.to_string(),
    };
    for issue in issues {
        // 絵の組の 0 は自前で、相手は `Traced.shells` の順に 1 から並ぶ。
        let lender = (issue.shell.0 as usize).checked_sub(1);
        match lender.zip(traced).map(|(at, traced)| &traced.shells[at]) {
            Some(read) => {
                let file = &read.files.names[issue.row.file];
                tracing::debug!(
                    target: TARGET,
                    folder = %read.dir.display(),
                    "{}",
                    issue.message_in(file, spelled)
                )
            }
            None => {
                let file = &names[issue.row.file];
                tracing::warn!(target: TARGET, "{}", issue.message_in(file, spelled))
            }
        }
    }
}

/// 入れ子の報告の 1 件を `warn!` 1 行にする（親・element・指した番号）。`shell` は、借りたサーフェスの上書きの中の誤りなら、
/// 番号を持つ相手の書かれた名前（欄の番号は相手での番号に直してある）。ほかの 2 つの関数も同じ。
pub(crate) fn log_nest_issue(issue: &NestIssue, shell: Option<&str>) {
    match issue {
        NestIssue::MissingTarget {
            surface,
            element,
            target,
        } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            element = *element,
            target = target.as_str(),
            "shell: element定義が指したサーフェスが無いので置かない"
        ),
        NestIssue::Cycle {
            surface,
            element,
            target,
        } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            element = *element,
            target = *target,
            "shell: element定義の参照が循環するので、先祖へ戻る参照を置かない"
        ),
    }
}

/// 形の誤り（pattern定義の辺の循環・描かないメソッドの pattern・知らない sort）を 1 件 1 行の
/// `warn!` にする。描かないメソッドの pattern と同じ pattern の循環は、描かない 1 行に寄せる。
pub(crate) fn log_shape_issues(issues: &[ShapeIssue], shell: Option<&str>) {
    let undrawn: BTreeSet<(u32, u32, u32)> = issues
        .iter()
        .filter_map(|i| match i {
            ShapeIssue::UndrawnPattern {
                surface,
                animation,
                pattern,
                ..
            } => Some((*surface, *animation, *pattern)),
            _ => None,
        })
        .collect();
    for issue in issues {
        match issue {
            ShapeIssue::UnknownAnimationSort { value } => tracing::warn!(
                target: TARGET,
                value = value.as_str(),
                "shell: animation-sort の値が ascend／descend でないので descend として組む"
            ),
            ShapeIssue::Cycle {
                surface,
                animation,
                pattern,
                target,
            } => {
                if !undrawn.contains(&(*surface, *animation, *pattern)) {
                    tracing::warn!(
                        target: TARGET,
                        shell,
                        surface_id = *surface,
                        animation_id = *animation,
                        pattern = *pattern,
                        target = *target,
                        "shell: pattern の参照が循環するので、先祖へ戻る参照を置かない"
                    );
                }
            }
            ShapeIssue::UndrawnPattern {
                surface,
                animation,
                pattern,
                method,
            } => tracing::warn!(
                target: TARGET,
                shell,
                surface_id = *surface,
                animation_id = *animation,
                pattern = *pattern,
                method = method.as_str(),
                "shell: areka が描けない描画メソッドの pattern を描かない"
            ),
        }
    }
}

/// 箱の報告の 1 件を `warn!` 1 行にする（欄は報告の対象の欄そのまま）。
pub(crate) fn log_box_issue(issue: &BoxIssue, shell: Option<&str>, child_shell: Option<&str>) {
    match issue {
        BoxIssue::BraceEmptyName { heading } => tracing::warn!(
            target: TARGET,
            heading = heading.as_str(),
            "shell: 名前が空の balloon.*ブレスを採らない"
        ),
        BoxIssue::BraceMissingSize { name } => tracing::warn!(
            target: TARGET,
            name = name.as_str(),
            "shell: size の無い balloon.*ブレスを採らない"
        ),
        BoxIssue::BraceBadSize { name, value } => tracing::warn!(
            target: TARGET,
            name = name.as_str(),
            value = value.as_str(),
            "shell: size が正の整数 2 つとして読めない balloon.*ブレスを採らない"
        ),
        BoxIssue::BraceNumericName { name } => tracing::warn!(
            target: TARGET,
            name = name.as_str(),
            "shell: 名前が整数として読める balloon.*ブレスを採らない"
        ),
        BoxIssue::BraceReplaced { name } => tracing::warn!(
            target: TARGET,
            name = name.as_str(),
            "shell: 同じ名前の balloon.*ブレスを後のもので置き換えた"
        ),
        BoxIssue::BraceKeyIgnored { name, key } => tracing::warn!(
            target: TARGET,
            name = name.as_str(),
            key = key.as_str(),
            "shell: 箱に当てはまらないキーを読み捨てた"
        ),
        BoxIssue::BraceBadFollow { name, value } => tracing::warn!(
            target: TARGET,
            name = name.as_str(),
            value = value.as_str(),
            "shell: font.follow の値が不正（scope として扱う）"
        ),
        BoxIssue::ElementBadNumber { surface, element } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            element = element.as_str(),
            "shell: element番号が読めない箱の element定義を読み捨てた"
        ),
        BoxIssue::ElementUnknownBrace {
            surface,
            element,
            name,
        } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            element = *element,
            name = name.as_str(),
            "shell: 名前の balloon.*ブレスが無い箱の element定義を読み捨てた"
        ),
        BoxIssue::ElementBadPosition {
            surface,
            element,
            name,
            x,
            y,
        } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            element = *element,
            name = name.as_str(),
            x = x.as_str(),
            y = y.as_str(),
            "shell: X・Y が整数として読めない箱の element定義を読み捨てた"
        ),
        BoxIssue::ElementDuplicateName {
            surface,
            element,
            name,
            kept,
        } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            element = *element,
            name = name.as_str(),
            kept = *kept,
            "shell: 同じ名前の箱の element定義のうち element番号が最小でないものを読み捨てた"
        ),
        BoxIssue::ElementBelowImage {
            surface,
            element,
            name,
            image_element,
        } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            element = *element,
            name = name.as_str(),
            image_element = *image_element,
            "shell: 箱の element番号が画像の element番号より小さい（箱は画像より手前に描く）"
        ),
        BoxIssue::AppendTargetMissing { surface, name } => tracing::warn!(
            target: TARGET,
            shell,
            surface = *surface,
            name = name.as_str(),
            "shell: surface.append*ブレスの追記先のサーフェスが無いので箱の element定義を読み捨てた"
        ),
        BoxIssue::InChildSurface {
            parent,
            child,
            name,
        } => tracing::warn!(
            target: TARGET,
            shell,
            child_shell,
            parent = *parent,
            child = *child,
            name = name.as_str(),
            "shell: 子として置かれたサーフェスの箱は親の中に置かない"
        ),
    }
}
