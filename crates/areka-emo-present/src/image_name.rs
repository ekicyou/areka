//! 名前から絵のファイルを探す決まり（番号つきの面と番号の無い印の名前の判定・受け付ける拡張子の並び）。

/// バルーンの面と印の族が受け付ける拡張子（前ほど優先）。
pub(crate) const PNG_OR_WEBP: &[&str] = &[".png", ".webp"];
/// シェルの面が受け付ける拡張子。
pub(crate) const PNG_ONLY: &[&str] = &[".png"];

/// `{prefix}{数字列}{拡張子}`（大小無視・拡張子は `exts` のどれか）なら（数字列, `exts` の中の位置）。面でなければ `None`。
///
/// 判定は厳密 3 段——接頭辞の完全一致 strip（大小無視）・拡張子の strip（`exts` を前から順に照らし、
/// 最初に合ったものの位置を返す）・残余の全数字化（空でなく、すべて ASCII 数字）。接頭辞が完全一致なので、
/// `balloonc0.png`（入力ウィンドウ用）を `balloonk` の面と誤認しない。3 段目を `u32::parse` 任せにせず
/// 全数字を検査するのは、`parse` が符号（`balloons+0.png` の `+0`）を受理するため。
///
/// 数でなく数字列を返すのは、シェル側の面画像判定（[`crate::shell_target::select_surface_images`]・
/// 接頭辞 `surface`）と同じ 3 段を共有するため。シェル側は `u32` に収まらない数字列を「桁溢れ」として
/// 別に数える必要があり、数へ畳むとその区別が付かない。
pub(crate) fn face_digits_of(prefix: &str, name: &str, exts: &[&str]) -> Option<(String, usize)> {
    let lower = name.to_ascii_lowercase();
    let rest = lower.strip_prefix(prefix.to_ascii_lowercase().as_str())?;
    exts.iter().enumerate().find_map(|(rank, ext)| {
        let digits = rest.strip_suffix(ext)?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some((digits.to_string(), rank))
    })
}

/// `{stem}{拡張子}`（大小無視）なら `exts` の中の位置（番号の無い印の名前）。
pub(crate) fn plain_image_rank(stem: &str, name: &str, exts: &[&str]) -> Option<usize> {
    let lower = name.to_ascii_lowercase();
    let rest = lower.strip_prefix(stem.to_ascii_lowercase().as_str())?;
    exts.iter().position(|ext| rest == *ext)
}

#[cfg(test)]
#[path = "image_name_tests.rs"]
mod tests;
