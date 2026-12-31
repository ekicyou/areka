//! キーフレームの値 1 つを、前までの答えに重ねる計算。

use super::{Composition, KeyframeTarget};

/// 今の値 `under` に、キーフレーム 1 つの答え（値と当て具合）を重ねる。
///
/// `Replace` は `under` と `value` の間を `weight` で取る。`Add` は位置・回転・せん断なら足し、
/// 倍率・透過度なら掛ける。切り抜きと画像は置き換えだけなので、`Add` でも `Replace` と同じに答える。
/// 答えは範囲に収めない。
pub fn stack(
    target: &KeyframeTarget,
    composition: Composition,
    under: f64,
    value: f64,
    weight: f64,
) -> f64 {
    use KeyframeTarget::{Alpha, Clipping, Image, Rotate, Scaling, Skew, Translate};
    match (composition, target) {
        (Composition::Add, Translate(_) | Rotate | Skew(_)) => under + value * weight,
        (Composition::Add, Scaling(_) | Alpha) => under * (1.0 + (value - 1.0) * weight),
        (Composition::Add, Clipping | Image) | (Composition::Replace, _) => {
            under + (value - under) * weight
        }
    }
}

#[cfg(test)]
#[path = "stack_tests.rs"]
mod tests;
