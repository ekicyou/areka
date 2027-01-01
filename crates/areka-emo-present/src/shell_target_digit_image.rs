//! 数字だけの element定義の欄のうち、画像として読むものを、その画像のファイル名へ直す。
//!
//! 欄の番号のサーフェスが在ればサーフェスとして読み、番号のまま残す。無くて同じ名前の画像
//! （`200` なら `200.png`）が在れば、その画像として読む。どちらも無い欄も番号のまま残す。
//! 自分だけを指す欄はサーフェスとして読むと必ず循環して描けないので、同じ名前の画像が在れば画像として読む。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use areka_emo_compose::{ElementKind, EmoWorld, element_kind};
use areka_parsers::shell::{
    AppendTarget, DefRef, Element, ElementClip, ElementOptionFault, ElementPath, FileIssue, Shell,
    ShellIssue, split_lent_picture,
};

use crate::image_name::{PNG_ONLY, face_digits_of};

/// 数字だけの欄のうち画像として読むものを、そのファイル名へ書き換える。
/// 戻り値は、サーフェスを先に読んだために使わなかった同じ名前の画像。
/// `names` はシェルのフォルダのファイル名で、綴りの数字列どうしを比べる（`0100` は `100.png` に当たらない）。
/// `images` は `surface<数字>.png` だけで建つサーフェスの表。
/// `issues` は `shell` を作った読み手の崩れ（登場順のまま）で、書き換えた欄の切り抜きの崩れを画像のものへ直す。
pub(crate) fn resolve_digit_images(
    shell: &mut Shell,
    issues: &mut Vec<FileIssue>,
    names: &[String],
    images: &BTreeMap<u32, String>,
) -> BTreeSet<String> {
    let files = digit_images(names);
    let mut unused = BTreeSet::new();
    let surfaces = shell.surfaces.iter().flat_map(|s| &s.elements);
    let appends = shell.appends.iter().flat_map(|a| &a.elements);
    if !surfaces
        .chain(appends)
        .any(|e| files.contains_key(e.path.as_str()))
    {
        return unused;
    }
    let world = EmoWorld::build_with_images_quiet(shell, images);
    // 崩れはブレスを名指せない（同じ見出しのブレスが在りうる）ので、同じ番号・同じ綴りの行と登場順に突き合わせる。
    // 画像として読まない行も `None` で数えないと、後ろの崩れがずれる。
    let mut clips = ClipRows::new();
    for def in &shell.definitions {
        let brace = match *def {
            DefRef::Surface(i) => shell
                .surfaces
                .get_mut(i)
                .map(|s| (&s.targets, &mut s.elements)),
            DefRef::Append(i) => shell
                .appends
                .get_mut(i)
                .map(|a| (&a.targets, &mut a.elements)),
            _ => None,
        };
        let Some((targets, elements)) = brace else {
            continue;
        };
        for element in elements {
            let kind = element_kind(&element.path);
            if kind == ElementKind::Image {
                if lent_number(element) {
                    push_clip(&mut clips, element, false);
                }
                continue;
            }
            let mut file = files.get(element.path.as_str());
            if let (ElementKind::Surface(id), Some(name)) = (kind, file)
                && world.surface(id).is_some()
                && !names_only(targets, id)
            {
                unused.insert(name.to_string());
                file = None;
            }
            push_clip(&mut clips, element, file.is_some());
            if let Some(file) = file {
                element.path = ElementPath::new(file.to_string());
            }
        }
    }
    settle_rows(issues, clips);
    unused
}

/// 数字だけの名前の画像（数字列 → ファイル名）。
pub(crate) fn digit_images(names: &[String]) -> BTreeMap<String, String> {
    let mut files: BTreeMap<String, &String> = BTreeMap::new();
    for name in names {
        if let Some((digits, _)) = face_digits_of("", name, PNG_ONLY) {
            let file = files.entry(digits).or_insert(name);
            *file = name.min(*file);
        }
    }
    let files = files.into_iter();
    files.map(|(digits, file)| (digits, file.clone())).collect()
}

/// サーフェスを置く行として崩れを積んだ、切り抜きを持つ `element` の行（番号と綴りごと・登場順）。
/// 画像として読むと決めた行だけが矩形を持つ。
type ClipRows = BTreeMap<(u32, String), VecDeque<Option<ElementClip>>>;

fn push_clip(rows: &mut ClipRows, element: &Element, reads_as_image: bool) {
    if let Some(clip) = element.options.clipping() {
        rows.entry((element.layer, element.options.as_str().to_string()))
            .or_default()
            .push_back(reads_as_image.then_some(clip));
    }
}

/// `シェル:番号` の欄か。
fn lent_number(element: &Element) -> bool {
    let split = split_lent_picture(element.path.as_str());
    split.is_some_and(|(lender, name)| lender.is_ok() && name.bytes().all(|b| b.is_ascii_digit()))
}

/// サーフェスを置く行として読んだ、切り抜きを持つ `element` の行（登場順）。
pub(crate) fn nested_clips(shell: &Shell) -> Vec<Element> {
    let braces = shell.definitions.iter().map(|def| match *def {
        DefRef::Surface(at) => shell.surfaces[at].elements.as_slice(),
        DefRef::Append(at) => &shell.appends[at].elements,
        _ => &[],
    });
    let nested = |e: &&Element| lent_number(e) || element_kind(&e.path) != ElementKind::Image;
    braces
        .flatten()
        .filter(|e| e.options.clipping().is_some())
        .filter(nested)
        .cloned()
        .collect()
}

/// `シェル:番号` の欄が決まった後に、画像として読む欄（`is_image`）の切り抜きの崩れを画像のものへ直す。
pub(crate) fn settle_clips(
    issues: &mut Vec<FileIssue>,
    nested: Vec<Element>,
    is_image: impl Fn(&str) -> bool,
) {
    let mut rows = ClipRows::new();
    for element in &nested {
        let image = lent_number(element) && is_image(element.path.as_str());
        push_clip(&mut rows, element, image);
    }
    settle_rows(issues, rows);
}

fn settle_rows(issues: &mut Vec<FileIssue>, mut clips: ClipRows) {
    issues.retain_mut(|found| {
        let ShellIssue::ElementOption {
            element,
            text,
            fault: fault @ ElementOptionFault::NestedSurface,
            ..
        } = &mut found.issue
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
}

/// 見出しの番号（除外を引いた残り）が `id` 1 つだけか。
fn names_only(targets: &[AppendTarget], id: u32) -> bool {
    let excluded = |n: u32| {
        targets.iter().any(|t| match *t {
            AppendTarget::Exclude(x) => x == n,
            AppendTarget::ExcludeRange { start, end } => {
                (start.min(end)..=start.max(end)).contains(&n)
            }
            _ => false,
        })
    };
    let mut left = targets
        .iter()
        .filter_map(|t| match *t {
            AppendTarget::Single(n) => Some(n..=n),
            AppendTarget::Range { start, end } => Some(start.min(end)..=start.max(end)),
            _ => None,
        })
        .flatten()
        .filter(|&n| !excluded(n))
        .peekable();
    left.peek().is_some() && left.all(|n| n == id)
}

/// 同じ名前の画像よりサーフェスを先に読んだことを、読み込み 1 回に 1 行の `debug!` で残す。
pub(super) fn log_surfaces_over_images(files: &BTreeSet<String>) {
    if !files.is_empty() {
        tracing::debug!(
            target: "areka_emo_present::shell_target",
            files = ?files,
            "shell: 数字だけの element定義を、同じ名前の画像が在ってもサーフェスとして読んだ"
        );
    }
}

#[cfg(test)]
#[path = "shell_target_digit_image_tests.rs"]
mod tests;
