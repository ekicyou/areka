//! 数字だけの element定義の欄に同じ名前の画像が在るとき、欄をその画像のファイル名へ直す。
//!
//! SSP はファイル名の欄の拡張子を補うので、`200` は `200.png` が在ればその画像になる（2.9.44 の測り）。
//! 画像が無い欄は触らず、サーフェスの番号のまま残す（読み分けは `areka_emo_compose::element_kind`）。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use areka_emo_compose::{ElementKind, EmoWorld, element_kind};
use areka_parsers::shell::{
    DefRef, ElementClip, ElementOptionFault, ElementPath, Shell, ShellIssue,
};

use crate::image_name::{PNG_ONLY, face_digits_of};

/// 画像として読んだ数字だけの欄 1 つ。
pub(super) struct DigitImage {
    digits: String,
    file: String,
}

/// `names`（シェルのフォルダのファイル名）に `<数字>.png` が在る欄を、そのファイル名へ書き換える。
/// 綴りの数字列どうしを比べる（`0100` は `100.png` に当たらない）。
/// `issues` は `shell` を作った読み手の崩れ（登場順のまま）で、書き換えた欄の切り抜きの崩れを画像のものへ直す。
pub(super) fn resolve_digit_images(
    shell: &mut Shell,
    issues: &mut Vec<ShellIssue>,
    names: &[String],
) -> Vec<DigitImage> {
    let mut files: BTreeMap<String, &String> = BTreeMap::new();
    for name in names {
        if let Some((digits, _)) = face_digits_of("", name, PNG_ONLY) {
            let file = files.entry(digits).or_insert(name);
            *file = name.min(*file);
        }
    }
    let mut read = Vec::new();
    // 崩れはブレスを名指せない（同じ見出しのブレスが在りうる）ので、同じ番号・同じ綴りの行と登場順に突き合わせる。
    // 画像として読まない行も `None` で数えないと、後ろの崩れがずれる。
    let mut clips: BTreeMap<(u32, String), VecDeque<Option<ElementClip>>> = BTreeMap::new();
    for def in &shell.definitions {
        let elements = match *def {
            DefRef::Surface(i) => shell.surfaces.get_mut(i).map(|s| &mut s.elements),
            DefRef::Append(i) => shell.appends.get_mut(i).map(|a| &mut a.elements),
            _ => None,
        };
        for element in elements.into_iter().flatten() {
            if element_kind(&element.path) == ElementKind::Image {
                continue;
            }
            let file = files.get(element.path.as_str());
            if let Some(clip) = element.options.clipping() {
                clips
                    .entry((element.layer, element.options.as_str().to_string()))
                    .or_default()
                    .push_back(file.map(|_| clip));
            }
            if let Some(file) = file {
                read.push(DigitImage {
                    digits: element.path.as_str().to_string(),
                    file: file.to_string(),
                });
                element.path = ElementPath::new(file.to_string());
            }
        }
    }
    issues.retain_mut(|issue| {
        let ShellIssue::ElementOption {
            element,
            text,
            fault: fault @ ElementOptionFault::NestedSurface,
            ..
        } = issue
        else {
            return true;
        };
        let rows = clips.get_mut(&(*element, text.clone()));
        match rows.and_then(VecDeque::pop_front).flatten() {
            None => true,
            Some(clip) if clip.is_empty() => {
                *fault = ElementOptionFault::ClipEmpty;
                true
            }
            Some(_) => false,
        }
    });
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

#[cfg(test)]
#[path = "shell_target_digit_image_tests.rs"]
mod tests;
