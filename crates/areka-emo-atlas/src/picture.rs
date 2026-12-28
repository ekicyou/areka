//! サムネイルのような 1 枚の絵を、アトラスに焼かずに読む入口。
//!
//! 動く絵の上限・コマの検査・1 枚へ縮める段は、シェルの絵と同じ `animated::read` を通る。

use std::path::Path;

use crate::animated::{self, Loaded, Shrunk};
use crate::decode::image_arm::premultiply;
use crate::decode::{AnimationFrame, DecodeError, DecodedImage, ElementDecoder};
use crate::limits::AnimationLimits;
use crate::normalize::{
    AlphaParams, AlphaRule, NormalizedImage, Normalizer, UseSelfAlpha, apply_to, top_left,
};
use crate::pack::PackConfig;
use crate::table::LoopCount;

/// 読んだ絵の 1 コマ。
#[derive(Clone, Debug)]
pub struct PictureFrame {
    pub image: NormalizedImage,
    /// 待ち時間（ミリ秒）。1 枚の絵では 0。
    pub delay_ms: u32,
}

/// アトラスに焼かずに読んだ絵 1 つ。
#[derive(Debug)]
pub struct Picture {
    /// コマはファイルの順。1 枚以上で、1 枚の絵と 1 枚へ縮めた動く絵では 1 枚。
    pub frames: Vec<PictureFrame>,
    /// 繰り返し回数。コマが 1 枚なら意味を持たない（`Infinite`）。
    pub loop_count: LoopCount,
    /// 動く絵を 1 枚へ縮めた理由（起きた順・縮めていなければ空）。記録は呼び手が出す。
    pub shrunk: Vec<Shrunk>,
}

/// 絵 1 つを、形式を中身で見分けて読む。
///
/// `limits` を超えた動く絵、読めないコマの在る動く絵、動く GIF は 1 枚目だけになる。
///
/// `key_top_left` が偽なら、透明度を持つ絵はそのまま、持たない絵は不透明にする。真なら、
/// 1 枚目の左上の画素と 4 つの値が同じ画素を、全部のコマで透明にする。
pub fn load_picture(
    decoder: &impl ElementDecoder,
    path: &Path,
    limits: AnimationLimits,
    key_top_left: bool,
) -> Result<Picture, DecodeError> {
    // 乗算すると別の色が同じ値になりうるので、色を抜く絵は乗算しない値で読む。
    let reading = animated::read(
        decoder,
        path,
        limits,
        PackConfig::default(),
        0,
        !key_top_left,
    );
    let (frames, loop_count) = match reading.loaded {
        Loaded::Still(image) => (
            vec![AnimationFrame { image, delay_ms: 0 }],
            LoopCount::Infinite,
        ),
        Loaded::Frames(anim, _) => (anim.frames, anim.loop_count),
        Loaded::Failed(e) => return Err(e),
    };
    let rule = if key_top_left {
        AlphaRule {
            opaque: false,
            key: top_left(&frames[0].image),
        }
    } else {
        let full = AlphaParams {
            use_self_alpha: UseSelfAlpha::Full,
        };
        Normalizer::plan(&frames[0].image, full)
    };
    let frames = frames
        .into_iter()
        .map(|AnimationFrame { image, delay_ms }| PictureFrame {
            image: normalize(image, rule, key_top_left),
            delay_ms,
        })
        .collect();
    Ok(Picture {
        frames,
        loop_count,
        shrunk: reading.shrunk,
    })
}

/// 扱いを当て、`straight`（まだ乗算していない絵）なら乗算する。
fn normalize(image: DecodedImage, rule: AlphaRule, straight: bool) -> NormalizedImage {
    let mut image = apply_to(image, rule);
    if straight {
        let row_bytes = image.width as usize * 4;
        for row in image.pbgra.chunks_mut((image.stride as usize).max(1)) {
            for [b, g, r, a] in row[..row_bytes].as_chunks_mut::<4>().0 {
                for c in [b, g, r] {
                    *c = premultiply(*c, *a);
                }
            }
        }
    }
    image
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
