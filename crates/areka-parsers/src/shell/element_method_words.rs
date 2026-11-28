//! element定義の描画メソッドの語の表 — 画像の element定義にする重ね方・`blend-*`・`d2d-*` の綴りを完全一致で 1 か所で答える。

/// `blend-<種類>` と `blend-<種類>-fast` の 27 種から綴りの並びを作る（種類の並びを 1 回だけ書く）。
macro_rules! blend_element_words {
    ($($kind:literal),* $(,)?) => {
        &[
            $(concat!("blend-", $kind), concat!("blend-", $kind, "-fast"),)*
            "blend-dither",
            "overlaymultiply",
            "overlayscreen",
        ]
    };
}

/// 画像の element定義にする `blend-*` と旧い別名の綴り（完全一致）。
///
/// 種類は ukadoc の 27 種。`blend-dither` には `-fast` が無い。
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html
pub const BLEND_ELEMENT_WORDS: &[&str] = blend_element_words!(
    "add",
    "add-glow",
    "color",
    "color-burn",
    "color-dodge",
    "color-dodge-glow",
    "darken",
    "darker-color",
    "difference",
    "divide",
    "exclusion",
    "hard-light",
    "hard-mix",
    "hue",
    "lighten",
    "lighter-color",
    "linear-burn",
    "linear-light",
    "luminosity",
    "multiply",
    "overlay",
    "pin-light",
    "saturation",
    "screen",
    "soft-light",
    "subtract",
    "vivid-light",
);

/// 正規の名 `d2d-*` の綴りの並びを作る（重ね方 13・ブレンド 26・`-source-atop` 付き 25）。
macro_rules! d2d_element_words {
    (
        composite: [$($rule:literal),* $(,)?],
        blend: [$($kind:literal),* $(,)?],
        blend_without_atop: [$($plain:literal),* $(,)?] $(,)?
    ) => {
        &[
            $(concat!("d2d-", $rule),)*
            $(concat!("d2d-", $kind), concat!("d2d-", $kind, "-source-atop"),)*
            $(concat!("d2d-", $plain),)*
        ]
    };
}

/// 画像の element定義にする正規の名 `d2d-*` の綴り（完全一致・64 種）。
///
/// 重ね方 13 と、ブレンド 26 のうち `dissolve` 以外の 25 に `-source-atop` 付きを足した並び。
pub const D2D_ELEMENT_WORDS: &[&str] = d2d_element_words!(
    composite: [
        "source-over",
        "destination-over",
        "source-in",
        "destination-in",
        "source-out",
        "destination-out",
        "source-atop",
        "destination-atop",
        "xor",
        "plus",
        "source-copy",
        "bounded-source-copy",
        "mask-invert",
    ],
    blend: [
        "multiply",
        "screen",
        "darken",
        "lighten",
        "color-burn",
        "linear-burn",
        "darker-color",
        "lighter-color",
        "color-dodge",
        "linear-dodge",
        "overlay",
        "soft-light",
        "hard-light",
        "vivid-light",
        "linear-light",
        "pin-light",
        "hard-mix",
        "difference",
        "exclusion",
        "hue",
        "saturation",
        "color",
        "luminosity",
        "subtract",
        "division",
    ],
    blend_without_atop: ["dissolve"],
);

/// 画像の element定義として値にする描画メソッドの語か（綴りの完全一致）。
///
/// 重ね方の語 7 つ・`base`・[`BLEND_ELEMENT_WORDS`]・[`D2D_ELEMENT_WORDS`] が真。大文字の綴り・空の欄・未知の語・
/// `add`・`bind`・`auto`・`balloon` は偽。描けない行の転記もこの答えで行を外す。
pub(super) fn is_image_element_method(word: &str) -> bool {
    matches!(
        word,
        "overlay"
            | "overlay-fast"
            | "overlayfast"
            | "interpolate"
            | "replace"
            | "asis"
            | "reduce"
            | "base"
    ) || BLEND_ELEMENT_WORDS.contains(&word)
        || D2D_ELEMENT_WORDS.contains(&word)
}
