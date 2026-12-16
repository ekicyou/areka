//! descript の `icon` をファイルに解き、PNG などの絵を読む。

use std::path::{Path, PathBuf};

use areka_emo_atlas::{DecodedImage, ElementDecoder, WicDecoderArm};
use areka_reactor::IconPixels;
use areka_sakura::contract::GhostPlace;
use areka_sakura::talk_path::{self, SearchOrder, Unresolved};

/// `icon` を使えない理由（どれも最後に見た場所つき）。
#[cfg_attr(not(test), expect(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IconUnusable {
    NotFound { last_tried: PathBuf },
    OutsideGhost { path: PathBuf },
    Unreadable { path: PathBuf, error: String },
}

/// descript の `icon` を、ゴーストのフォルダの中の在るファイルに解く。
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) fn resolve(ghost_dir: &Path, written: &str) -> Result<PathBuf, IconUnusable> {
    let place = GhostPlace {
        master: ghost_dir.join("ghost").join("master"),
        root: ghost_dir.to_path_buf(),
    };
    let path = talk_path::resolve(Some(&place), written, SearchOrder::MasterThenRoot).map_err(
        |unresolved| IconUnusable::NotFound {
            last_tried: match unresolved {
                Unresolved::NotFound { last_tried } => last_tried,
                Unresolved::Empty | Unresolved::NoPlace => ghost_dir.to_path_buf(),
            },
        },
    )?;
    // The canonical form only judges the fence; `LoadImageW` gets the path as resolved, not a `\\?\` one.
    let real = path
        .canonicalize()
        .and_then(|real| Ok((real, ghost_dir.canonicalize()?)));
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

/// `TraySource.decode` に渡す読み手（呼ぶスレッドの COM は初期化済み）。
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
