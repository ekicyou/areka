//! descript の `icon` と台本が指す絵をファイルに解き、PNG などの絵を読む。

use std::path::{Path, PathBuf};

use areka_emo_atlas::{DecodedImage, ElementDecoder, WicDecoderArm};
use areka_reactor::{IconPixels, UnusablePicture};
use areka_sakura::talk_path::{self, SearchOrder, Unresolved};
use areka_talk::GhostPlace;

/// 絵のファイルを使えない理由（最後に見た場所か、書かれた字つき）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IconUnusable {
    NotFound {
        last_tried: PathBuf,
    },
    OutsideGhost {
        path: PathBuf,
    },
    Unreadable {
        path: PathBuf,
        error: String,
    },
    /// 台本の側だけが返す。
    NetworkPath {
        written: String,
    },
    /// 合図に置き場が付いていない（台本の側だけが返す）。
    NoPlace {
        written: String,
    },
}

/// 記録に載せる、場所と理由の文。通知領域と一覧で使う。
impl From<IconUnusable> for UnusablePicture {
    fn from(unusable: IconUnusable) -> Self {
        let (file, reason) = match unusable {
            IconUnusable::NotFound { last_tried } => (last_tried, "not_found".to_owned()),
            IconUnusable::OutsideGhost { path } => (path, "outside_ghost".to_owned()),
            IconUnusable::Unreadable { path, error } => (path, format!("unreadable: {error}")),
            IconUnusable::NetworkPath { written } => (written.into(), "network_path".to_owned()),
            IconUnusable::NoPlace { written } => (written.into(), "no_place".to_owned()),
        };
        Self { file, reason }
    }
}

/// descript の `icon` を、ゴーストのフォルダの中の在るファイルに解く。
pub(crate) fn resolve(ghost_dir: &Path, written: &str) -> Result<PathBuf, IconUnusable> {
    resolve_inside(&place_of(ghost_dir), written, Path::exists)
}

/// 台本が指す絵を、ゴーストのフォルダの中の在るファイルに解く（`exists` は在るかどうかの問い合わせ）。
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) fn resolve_script(
    place: Option<&GhostPlace>,
    written: &str,
    numbered: bool,
    exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf, IconUnusable> {
    // Scripts also arrive from other apps: even an existence query would connect to the named server.
    if matches!(written.as_bytes(), [b'\\' | b'/', b'\\' | b'/', ..]) {
        return Err(IconUnusable::NetworkPath {
            written: written.to_owned(),
        });
    }
    let place = place.ok_or_else(|| IconUnusable::NoPlace {
        written: written.to_owned(),
    })?;
    if numbered && let Some((stem, extension)) = written.rsplit_once('.') {
        match resolve_inside(place, &format!("{stem}00.{extension}"), &exists) {
            Err(IconUnusable::NotFound { .. }) => {}
            first => return first,
        }
    }
    resolve_inside(place, written, exists)
}

fn place_of(ghost_dir: &Path) -> GhostPlace {
    GhostPlace {
        master: ghost_dir.join("ghost").join("master"),
        root: ghost_dir.to_path_buf(),
    }
}

fn resolve_inside(
    place: &GhostPlace,
    written: &str,
    exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf, IconUnusable> {
    let path = talk_path::resolve_in(Some(place), written, SearchOrder::MasterThenRoot, exists)
        .map_err(|unresolved| IconUnusable::NotFound {
            last_tried: match unresolved {
                Unresolved::NotFound { last_tried } => last_tried,
                Unresolved::Empty | Unresolved::NoPlace => place.root.clone(),
            },
        })?;
    // The canonical form only judges the fence; `LoadImageW` gets the path as resolved, not a `\\?\` one.
    let real = path
        .canonicalize()
        .and_then(|real| Ok((real, place.root.canonicalize()?)));
    let (real, root) = match real {
        Ok(pair) => pair,
        Err(e) => {
            return Err(IconUnusable::Unreadable {
                path,
                error: e.to_string(),
            });
        }
    };
    if !real.starts_with(&root) {
        return Err(IconUnusable::OutsideGhost { path });
    }
    if !real.is_file() {
        return Err(IconUnusable::Unreadable {
            path,
            error: "not a file".to_owned(),
        });
    }
    Ok(path)
}

/// 通知領域と一覧の絵の読み手（呼ぶスレッドの COM は初期化済み）。
pub(crate) fn decode(path: &Path) -> Result<IconPixels, String> {
    let arm = WicDecoderArm::new().map_err(|e| e.to_string())?;
    let image = match arm.probe_animation(path) {
        Some(info) => arm
            .decode_first_frame(path, info)
            .or_else(|_| arm.decode(path)),
        None => arm.decode(path),
    };
    image.map(packed).map_err(|e| e.to_string())
}

fn packed(image: DecodedImage) -> IconPixels {
    let row = image.width as usize * 4;
    let bgra = if image.stride as usize == row {
        image.bgra
    } else {
        image
            .bgra
            .chunks(image.stride as usize)
            .flat_map(|line| &line[..row])
            .copied()
            .collect()
    };
    IconPixels {
        width: image.width,
        height: image.height,
        bgra,
    }
}

#[cfg(test)]
#[path = "icon_image_tests.rs"]
mod tests;
