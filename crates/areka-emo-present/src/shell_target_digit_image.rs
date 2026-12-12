//! 数字だけの element定義の欄に同じ名前の画像が在るとき、欄をその画像のファイル名へ直す。
//!
//! SSP はファイル名の欄の拡張子を補うので、`200` は `200.png` が在ればその画像になる（2.9.44 の測り）。
//! 画像が無い欄は触らず、サーフェスの番号のまま残す（読み分けは `areka_emo_compose::element_kind`）。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::EmoWorld;
use areka_parsers::shell::{ElementOptionFault, ElementPath, Shell, ShellIssue};

use crate::image_name::{PNG_ONLY, face_digits_of};

/// 画像として読んだ数字だけの欄 1 つ。
pub(super) struct DigitImage {
    digits: String,
    file: String,
    element: u32,
    options: String,
}

/// `names`（シェルのフォルダのファイル名）に `<数字>.png` が在る欄を、そのファイル名へ書き換える。
/// 綴りの数字列どうしを比べる（`0100` は `100.png` に当たらない）。
pub(super) fn resolve_digit_images(shell: &mut Shell, names: &[String]) -> Vec<DigitImage> {
    let mut files: BTreeMap<String, &String> = BTreeMap::new();
    for name in names {
        if let Some((digits, _)) = face_digits_of("", name, PNG_ONLY) {
            let file = files.entry(digits).or_insert(name);
            *file = name.min(*file);
        }
    }
    let elements = shell
        .surfaces
        .iter_mut()
        .flat_map(|s| &mut s.elements)
        .chain(shell.appends.iter_mut().flat_map(|a| &mut a.elements));
    let mut read = Vec::new();
    for element in elements {
        let Some(file) = files.get(element.path.as_str()) else {
            continue;
        };
        read.push(DigitImage {
            digits: element.path.as_str().to_string(),
            file: file.to_string(),
            element: element.layer,
            options: element.options.as_str().to_string(),
        });
        element.path = ElementPath::new(file.to_string());
    }
    read
}

/// 同じ番号のサーフェスも在る画像を 1 行の `warn!` にする（画像を足しただけで部品が替わったことに気づけるように）。
pub(super) fn log_shadowed_surfaces(read: &[DigitImage], world: &EmoWorld) {
    let files: BTreeSet<&str> = read
        .iter()
        .filter(|d| {
            let id = d.digits.parse::<u32>();
            id.is_ok_and(|id| world.surface(id).is_some())
        })
        .map(|d| d.file.as_str())
        .collect();
    if !files.is_empty() {
        tracing::warn!(
            target: "areka_emo_present::shell_target",
            files = ?files,
            "shell: 数字だけの element定義を、同じ番号のサーフェスでなく同じ名前の画像として読んだ"
        );
    }
}

/// 読み手は画像の在る無しを知らずに「切り抜かずに置く」と報告するが、画像として読んだ欄では切り抜きが効く。
pub(super) fn is_stale_issue(read: &[DigitImage], issue: &ShellIssue) -> bool {
    matches!(
        issue,
        ShellIssue::ElementOption { element, text, fault: ElementOptionFault::NestedSurface, .. }
            if read.iter().any(|d| d.element == *element && d.options == *text)
    )
}

#[cfg(test)]
#[path = "shell_target_digit_image_tests.rs"]
mod tests;
