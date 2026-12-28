//! 鍵 1 つの読み込みの段取りと、動く絵の 2 枚目以降のコマの扱い。
//!
//! 見出しが無ければ今までの 1 枚読み（`decode` 1 回）をそのまま通す。見出しがあれば上限を
//! 判定してから全コマを読み、超えたか読めなければ 1 枚へ縮める（動きの 1 枚目 → 今までの
//! 1 枚読み → 今までの失敗の 3 段）。0 番のコマは呼び手（`bake_core`＝入口 3 つの中身）
//! が静止画と同じ道に通し、2 枚目以降のコマはここで透過・切り詰めをして、全部の鍵を回った後に
//! 鍵のエントリの後ろへ番号を振る。

use std::path::Path;

use crate::decode::{
    AnimatedImage, AnimationFrame, AnimationInfo, DecodeError, DecodedImage, ElementDecoder,
    check_image, pixel_len,
};
use crate::limits::{AnimationLimits, Exceeded, judge};
use crate::pack::PackConfig;
use crate::table::{Animation, AtlasKey, ElementId, LoopCount, Size};
use crate::trim::{TrimResult, Trimmed};

/// 鍵 1 つの読み込みの結果。
pub(crate) enum Loaded {
    /// 1 枚の絵（静止画・1 枚へ縮めた動く絵）。今までの静止画の枝を通る。
    Still(DecodedImage),
    /// 全コマを読めた動く絵（コマは見出しどおりの枚数・寸法）と、その全コマの画素の数。
    /// 画素の数は呼び手が合計に足す。
    Frames(AnimatedImage, u64),
    /// 1 枚も読めなかった（今までの静止画の失敗と同じ扱い）。
    Failed(DecodeError),
}

/// 動く絵を 1 枚へ縮めた理由。
/// `Display` は記録に出す文。
#[derive(Debug)]
pub enum Shrunk {
    /// 上限を超えたので、全コマを読まなかった。
    OverLimit(Exceeded),
    /// 全コマを読めなかったか、読めたコマが見出しと合わなかった。
    Unreadable(DecodeError),
    /// 縮めるための 1 枚目も読めず、今までの 1 枚読みへ移った。
    FirstFrameUnreadable(DecodeError),
}

impl std::fmt::Display for Shrunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Shrunk::OverLimit(exceeded) => write!(
                f,
                "動く絵が上限（{}）を超えたので 1 枚だけ読みます",
                exceeded_name(*exceeded)
            ),
            Shrunk::Unreadable(reason) => {
                write!(f, "動く絵として読めなかったので 1 枚だけ読みます: {reason}")
            }
            Shrunk::FirstFrameUnreadable(reason) => write!(
                f,
                "動く絵の 1 枚目を読めなかったので、静止画の読み方で 1 枚だけ読みます: {reason}"
            ),
        }
    }
}

/// 絵 1 つを読んだ結果と、記録に要る値。
pub(crate) struct Reading {
    pub loaded: Loaded,
    /// 動く絵の見出し（静止画なら無し）。
    pub info: Option<AnimationInfo>,
    /// 1 枚へ縮めた理由（起きた順・縮めていなければ空）。
    pub shrunk: Vec<Shrunk>,
}

/// 鍵 1 つを読み、1 枚へ縮めた理由を `warn!` で出す。引数の意味は [`read`] と同じ。
pub(crate) fn load(
    decoder: &impl ElementDecoder,
    path: &Path,
    key: &AtlasKey,
    limits: AnimationLimits,
    cfg: PackConfig,
    used: u64,
    premultiplied: bool,
) -> Loaded {
    let reading = read(decoder, path, limits, cfg, used, premultiplied);
    for reason in &reading.shrunk {
        warn_shrunk(key, path, reading.info, reason);
    }
    reading.loaded
}

fn warn_shrunk(key: &AtlasKey, path: &Path, info: Option<AnimationInfo>, reason: &Shrunk) {
    match reason {
        Shrunk::OverLimit(exceeded) => tracing::warn!(
            target: "areka_emo_atlas",
            set = key.set.0,
            path = (key.set.0 != 0).then(|| tracing::field::display(path.display())),
            rel_path = key.rel_path.as_str(),
            kind = ?key.kind,
            frame_count = info.map(|i| i.frame_count),
            width = info.map(|i| i.width),
            height = info.map(|i| i.height),
            exceeded = exceeded_name(*exceeded),
            "bake: 動く絵が上限を超えたので 1 枚だけ読みます"
        ),
        Shrunk::Unreadable(reason) => log_broken_picture!(
            key,
            path,
            rel_path = key.rel_path.as_str(),
            kind = ?key.kind,
            reason = %reason,
            "bake: 動く絵として読めなかったので 1 枚だけ読みます"
        ),
        Shrunk::FirstFrameUnreadable(reason) => log_broken_picture!(
            key,
            path,
            rel_path = key.rel_path.as_str(),
            kind = ?key.kind,
            reason = %reason,
            "bake: 動く絵の 1 枚目を読めなかったので、今までの読み方で 1 枚だけ読みます"
        ),
    }
}

/// 絵 1 つを読み、1 枚へ縮めた理由を値で返す（記録は出さない）。`used` はこの `bake` で既に
/// 全コマを載せた動く絵の画素の合計（足すのは呼び手）。`premultiplied` が偽なら、どの段も色に
/// α を掛けない読みで読む。
pub(crate) fn read(
    decoder: &impl ElementDecoder,
    path: &Path,
    limits: AnimationLimits,
    cfg: PackConfig,
    used: u64,
    premultiplied: bool,
) -> Reading {
    let info = decoder.probe_animation(path);
    let mut shrunk = Vec::new();
    let loaded = match info {
        Some(info) => read_animation(
            decoder,
            path,
            info,
            limits,
            cfg,
            used,
            premultiplied,
            &mut shrunk,
        ),
        None => still(decoder, path, premultiplied),
    };
    Reading {
        loaded,
        info,
        shrunk,
    }
}

#[allow(clippy::too_many_arguments)]
fn read_animation(
    decoder: &impl ElementDecoder,
    path: &Path,
    info: AnimationInfo,
    limits: AnimationLimits,
    cfg: PackConfig,
    used: u64,
    premultiplied: bool,
    shrunk: &mut Vec<Shrunk>,
) -> Loaded {
    // 縮める道も同じ寸法で読むので、一辺の上限を越える見出しは縮めずに読めなかった絵にする。
    if let Err(source) = pixel_len(info.width, info.height) {
        return Loaded::Failed(DecodeError::Decode {
            path: path.to_path_buf(),
            source,
        });
    }
    let pixels = match judge(info, limits, used, cfg) {
        Ok(pixels) => pixels,
        Err(exceeded) => {
            shrunk.push(Shrunk::OverLimit(exceeded));
            return shrink(decoder, path, info, premultiplied, shrunk);
        }
    };
    let frames = if premultiplied {
        decoder.decode_frames(path, info)
    } else {
        decoder.decode_frames_unmultiplied(path, info)
    };
    let checked = frames.and_then(|anim| {
        let fits = anim.frames.len() >= 2
            && anim.frames.len() == info.frame_count as usize
            && anim
                .frames
                .iter()
                .all(|f| {
                    f.image.width == info.width
                        && f.image.height == info.height
                        && check_image(&f.image).is_ok()
                });
        if fits {
            Ok(anim)
        } else {
            Err(DecodeError::Decode {
                path: path.to_path_buf(),
                source: format!(
                    "frames do not match the header or break the contract: header {} frames {}x{}, got {} frames ({})",
                    info.frame_count,
                    info.width,
                    info.height,
                    anim.frames.len(),
                    anim.frames
                        .iter()
                        .map(|f| match check_image(&f.image) {
                            Ok(()) => format!("{}x{}", f.image.width, f.image.height),
                            Err(e) => e,
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            })
        }
    });
    match checked {
        Ok(anim) => Loaded::Frames(anim, pixels),
        Err(reason) => {
            shrunk.push(Shrunk::Unreadable(reason));
            shrink(decoder, path, info, premultiplied, shrunk)
        }
    }
}

/// 今までの 1 枚読み。
fn still(decoder: &impl ElementDecoder, path: &Path, premultiplied: bool) -> Loaded {
    let img = if premultiplied {
        decoder.decode(path)
    } else {
        decoder.decode_unmultiplied(path)
    };
    match img.and_then(|img| accept(img, path)) {
        Ok(img) => Loaded::Still(img),
        Err(e) => Loaded::Failed(e),
    }
}

/// 読めた絵が読み手の約束（一辺・stride・長さ）を守るときだけ通す。
fn accept(img: DecodedImage, path: &Path) -> Result<DecodedImage, DecodeError> {
    match check_image(&img) {
        Ok(()) => Ok(img),
        Err(source) => Err(DecodeError::Decode {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// 動く絵を 1 枚へ縮める。段 1 は動きの 1 枚目、段 2 はそれが読めない
/// ときだけ今までの 1 枚読み、段 3 はそれも読めないときの今までの失敗。段 1・段 2 の絵は
/// 静止画の枝を通る（透明度が無ければ左上の色が抜ける）。
fn shrink(
    decoder: &impl ElementDecoder,
    path: &Path,
    info: AnimationInfo,
    premultiplied: bool,
    shrunk: &mut Vec<Shrunk>,
) -> Loaded {
    let first = if premultiplied {
        decoder.decode_first_frame(path, info)
    } else {
        decoder.decode_first_frame_unmultiplied(path, info)
    };
    match first.and_then(|img| accept(img, path)) {
        Ok(img) => Loaded::Still(img),
        Err(reason) => {
            shrunk.push(Shrunk::FirstFrameUnreadable(reason));
            still(decoder, path, premultiplied)
        }
    }
}

fn exceeded_name(exceeded: Exceeded) -> &'static str {
    match exceeded {
        Exceeded::Frames => "frames",
        Exceeded::Pixels => "pixels",
        Exceeded::TotalPixels => "total_pixels",
        Exceeded::PageSide => "page_side",
    }
}

/// 2 枚目以降のコマを貯めたもの（親 1 つ分）。
pub(crate) struct PendingFrames {
    parent: ElementId,
    key: AtlasKey,
    /// 1 番のコマから順の切り詰めの結果。
    trims: Vec<TrimResult>,
    /// 0 番のコマから順の待ち時間（コマの枚数と同じ長さ）。
    delays_ms: Vec<u32>,
    loop_count: LoopCount,
}

impl PendingFrames {
    /// 0 番のコマを外した動く絵の残りの各コマを、0 番のコマと同じ `shape` で頁に載せる形にする。
    pub(crate) fn new(
        parent: ElementId,
        key: AtlasKey,
        first_delay_ms: u32,
        rest: Vec<AnimationFrame>,
        loop_count: LoopCount,
        shape: impl Fn(DecodedImage) -> TrimResult,
    ) -> Self {
        let mut delays_ms = vec![first_delay_ms];
        let trims = rest
            .into_iter()
            .map(|frame| {
                delays_ms.push(frame.delay_ms);
                shape(frame.image)
            })
            .collect();
        Self {
            parent,
            key,
            trims,
            delays_ms,
            loop_count,
        }
    }

    /// 2 枚目以降のコマがどれも全透明か（全コマが透明かを決める材料）。
    pub(crate) fn all_transparent(&self) -> bool {
        self.trims.iter().all(|t| t.placement.is_none())
    }
}

/// 全部の鍵を回り終えた後、貯めたコマに鍵のエントリの後ろから番号を振る
/// （親の番号の昇順・コマの番号の昇順）。
pub(crate) fn append_frames(
    pending: Vec<PendingFrames>,
    keys: &mut Vec<AtlasKey>,
    originals: &mut Vec<Size>,
    placed: &mut Vec<(ElementId, Trimmed)>,
) -> Vec<(ElementId, Animation)> {
    pending
        .into_iter()
        .map(|p| {
            let mut frames = vec![p.parent];
            for trim in p.trims {
                let id = ElementId(keys.len() as u32);
                keys.push(p.key.clone());
                originals.push(trim.original);
                if let Some(trimmed) = trim.placement {
                    placed.push((id, trimmed));
                }
                frames.push(id);
            }
            let animation = Animation {
                frames,
                delays_ms: p.delays_ms,
                loop_count: p.loop_count,
            };
            (p.parent, animation)
        })
        .collect()
}

#[cfg(test)]
#[path = "animated_tests.rs"]
mod tests;
