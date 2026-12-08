//! 描画メソッドの語の表: 書かれた語を D2D の合成の規則か今の重ね方の語の意味へ 1 か所で解く。
//!
//! 規則は D2D の重ね方 13 種（[`CompositeRule`]）とブレンド 26 種（[`BlendKind`]）で、
//! 正規の名は `d2d-<規則の名>`、ブレンドを D2D の `SOURCE_ATOP` で閉じる組は
//! `d2d-<ブレンドの名>-source-atop`（`d2d-dissolve` には組が無い）。ukadoc の `blend-*`
//! （`-fast` は `-source-atop` の組）と旧い別名 `overlaymultiply`・`overlayscreen` はその別名。
//! 今の重ね方の語（`overlay`・`add`・`bind`・`overlay-fast`・`interpolate`・`replace`・`asis`・
//! `base`・`reduce`）と `auto` は語の意味の腕のまま解く。表に無い綴りは [`ComposeMethod::Unknown`]。
//! 描けるかは [`ComposeMethod::is_implemented`] と [`is_implemented_name`] が同じ表と同じ規則で答える。
//!
//! ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html

use tracing::debug;

/// 書かれた描画メソッドの語の意味。
///
/// `#[non_exhaustive]` により下流クレートからの網羅 match を禁じ、語の意味の腕を足せる余地を保つ。
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ComposeMethod {
    /// 単に重ねる（`add`・`bind` もこの腕・ukadoc 同義明文）。
    Overlay,
    /// ベースの不透明度に応じて重ねる（`overlayfast` も同じ）。
    OverlayFast,
    /// ベースの透明度に応じて重ねる（`overlay-fast` の対）。
    Interpolate,
    /// 新規レイヤの範囲の中を α ごと置き換える・範囲の外は変えない。
    Replace,
    /// 新規レイヤの透過を無視して不透明として重ねる。
    Asis,
    /// ベース完全置換・XY 無視（先頭層以外は overlay 読替）。
    ///
    /// 「XY 無視」は pattern定義の話。element定義の `base` はこの値を通らず、読み込み時に
    /// [`ComposeMethod::Overlay`] で置かれて X,Y を位置として使う。
    Base,
    /// 不透明度の乗算（切り抜き・RGB 無視・範囲外は消去）。
    Reduce,
    /// ブレンドの正規の名（`d2d-multiply` ほか）と、その別名の ukadoc の `blend-*`・旧い別名。
    Blend(BlendMode),
    /// 重ね方の正規の名（`d2d-source-over` ほか 13）。
    Composite(CompositeRule),
    /// element source オプション併用時のみレイヤ情報から自動推定（SSP 2.8.41）。
    Auto,
    /// 表に無い語（原文を保つ）。
    Unknown(Box<str>),
}

/// ブレンド 1 つと、D2D の `SOURCE_ATOP` で閉じるか（正規の名 `d2d-<種類>-source-atop`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlendMode {
    /// D2D のブレンドの種類。
    pub kind: BlendKind,
    /// D2D の `SOURCE_ATOP` で閉じるか（ukadoc の `-fast` と旧い別名がこれ）。
    pub source_atop: bool,
}

impl BlendMode {
    /// `SOURCE_ATOP` で閉じないブレンドを作る。
    pub const fn new(kind: BlendKind) -> Self {
        Self {
            kind,
            source_atop: false,
        }
    }

    /// `SOURCE_ATOP` で閉じるブレンドを作る（`Dissolve` の組は表に無く描けない）。
    pub const fn atop(kind: BlendKind) -> Self {
        Self {
            kind,
            source_atop: true,
        }
    }
}

/// 規則の型と語の表を、規則の名と ukadoc の種類の綴りの並びから 1 回だけ書いて作る。
macro_rules! vocabulary {
    (
        composite: [$($c:ident $cn:literal),* $(,)?],
        blend: [$($b:ident $bn:literal $ba:literal $($no_atop:ident)?),* $(,)?],
        words: [$($w:literal => $m:expr),* $(,)?] $(,)?
    ) => {
        /// D2D の重ね方 13 種（`D2D1_COMPOSITE_MODE` の順）。正規の名は `d2d-<name()>`。
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum CompositeRule {
            $(#[doc = concat!("`d2d-", $cn, "`")] $c,)*
        }

        impl CompositeRule {
            /// D2D の列挙の順の全部。
            pub const ALL: [Self; 13] = [$(Self::$c,)*];

            /// 正規の名の `d2d-` の後ろ。
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$c => $cn,)*
                }
            }
        }

        /// D2D のブレンド 26 種（`D2D1_BLEND_MODE` の順）。正規の名は `d2d-<name()>`。
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum BlendKind {
            $(#[doc = concat!("`d2d-", $bn, "`（ukadoc の `blend-", $ba, "`）")] $b,)*
        }

        impl BlendKind {
            /// D2D の列挙の順の全部。
            pub const ALL: [Self; 26] = [$(Self::$b,)*];

            /// 正規の名の `d2d-` の後ろ。
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$b => $bn,)*
                }
            }
        }

        /// 語の表（綴りの組ごと・比べ方は [`same_word`]）。
        static METHOD_WORDS: &[&[(&str, ComposeMethod)]] = &[
            $(&[(concat!("d2d-", $cn), ComposeMethod::Composite(CompositeRule::$c))],)*
            $(vocabulary!(@blend $b $bn $ba $($no_atop)?),)*
            &[$(($w, $m),)*],
        ];
    };
    (@blend $b:ident $bn:literal $ba:literal) => {
        &[
            (concat!("d2d-", $bn), ComposeMethod::Blend(BlendMode::new(BlendKind::$b))),
            (concat!("blend-", $ba), ComposeMethod::Blend(BlendMode::new(BlendKind::$b))),
            (concat!("d2d-", $bn, "-source-atop"), ComposeMethod::Blend(BlendMode::atop(BlendKind::$b))),
            (concat!("blend-", $ba, "-fast"), ComposeMethod::Blend(BlendMode::atop(BlendKind::$b))),
        ]
    };
    (@blend $b:ident $bn:literal $ba:literal no_atop) => {
        &[
            (concat!("d2d-", $bn), ComposeMethod::Blend(BlendMode::new(BlendKind::$b))),
            (concat!("blend-", $ba), ComposeMethod::Blend(BlendMode::new(BlendKind::$b))),
        ]
    };
}

vocabulary! {
    composite: [
        SourceOver "source-over",
        DestinationOver "destination-over",
        SourceIn "source-in",
        DestinationIn "destination-in",
        SourceOut "source-out",
        DestinationOut "destination-out",
        SourceAtop "source-atop",
        DestinationAtop "destination-atop",
        Xor "xor",
        Plus "plus",
        SourceCopy "source-copy",
        BoundedSourceCopy "bounded-source-copy",
        MaskInvert "mask-invert",
    ],
    // ukadoc の `blend-dither` には `-fast` が無い。光る 2 種（`blend-add-glow`・
    // `blend-color-dodge-glow`）は D2D の規則に当たらないので載せない。
    blend: [
        Multiply "multiply" "multiply",
        Screen "screen" "screen",
        Darken "darken" "darken",
        Lighten "lighten" "lighten",
        Dissolve "dissolve" "dither" no_atop,
        ColorBurn "color-burn" "color-burn",
        LinearBurn "linear-burn" "linear-burn",
        DarkerColor "darker-color" "darker-color",
        LighterColor "lighter-color" "lighter-color",
        ColorDodge "color-dodge" "color-dodge",
        LinearDodge "linear-dodge" "add",
        Overlay "overlay" "overlay",
        SoftLight "soft-light" "soft-light",
        HardLight "hard-light" "hard-light",
        VividLight "vivid-light" "vivid-light",
        LinearLight "linear-light" "linear-light",
        PinLight "pin-light" "pin-light",
        HardMix "hard-mix" "hard-mix",
        Difference "difference" "difference",
        Exclusion "exclusion" "exclusion",
        Hue "hue" "hue",
        Saturation "saturation" "saturation",
        Color "color" "color",
        Luminosity "luminosity" "luminosity",
        Subtract "subtract" "subtract",
        Division "division" "divide",
    ],
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#overlay:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#add:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#overlay-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#interpolate:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#replace:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#asis:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#base:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#reduce:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-add-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-add:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-color-burn-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-color-burn:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-color-dodge-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-color-dodge:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-color-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-color:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-darken-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-darken:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-darker-color-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-darker-color:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-difference-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-difference:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-dither:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-divide-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-divide:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-exclusion-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-exclusion:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-hard-light-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-hard-light:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-hard-mix-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-hard-mix:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-hue-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-hue:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-lighten-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-lighten:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-lighter-color-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-lighter-color:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-linear-burn-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-linear-burn:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-linear-light-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-linear-light:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-luminosity-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-luminosity:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-multiply-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-multiply:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-overlay-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-overlay:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-pin-light-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-pin-light:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-saturation-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-saturation:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-screen-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-screen:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-soft-light-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-soft-light:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-subtract-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-subtract:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-vivid-light-fast:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#blend-vivid-light:1
    words: [
        "overlay" => ComposeMethod::Overlay,
        "add" => ComposeMethod::Overlay,
        "bind" => ComposeMethod::Overlay,
        "overlayfast" => ComposeMethod::OverlayFast,
        "interpolate" => ComposeMethod::Interpolate,
        "replace" => ComposeMethod::Replace,
        "asis" => ComposeMethod::Asis,
        "base" => ComposeMethod::Base,
        "reduce" => ComposeMethod::Reduce,
        "auto" => ComposeMethod::Auto,
        "overlaymultiply" => ComposeMethod::Blend(BlendMode::atop(BlendKind::Multiply)),
        "overlayscreen" => ComposeMethod::Blend(BlendMode::atop(BlendKind::Screen)),
    ],
}

impl ComposeMethod {
    /// この語の意味が描かれるか。
    pub fn is_implemented(&self) -> bool {
        crate::draw_plan::mix_of(self).is_some()
    }

    /// 描画メソッドの語を語の表で [`ComposeMethod`] へ解く（大文字小文字・`-`・`_`・前後の空白は無視）。
    ///
    /// 表に無い語は原文を保った [`Unknown`] にする。
    ///
    /// [`Unknown`]: ComposeMethod::Unknown
    pub fn from_name(name: &str) -> ComposeMethod {
        lookup(name).cloned().unwrap_or_else(|| {
            // 利用者向けの warn は読み込みの形の誤り（`ShapeIssue::UndrawnPattern`・未知の語は先が無くても数える）が
            // 1 件 1 行で出す。
            debug!(target: "areka_emo_compose", method = %name, "未知の合成メソッド名: Unknown シームへ吸収");
            ComposeMethod::Unknown(name.into())
        })
    }
}

fn lookup(name: &str) -> Option<&'static ComposeMethod> {
    METHOD_WORDS
        .iter()
        .flat_map(|group| group.iter())
        .find(|(word, _)| same_word(name, word))
        .map(|(_, method)| method)
}

/// 両側に parsers の `canonical_method_name` と同じ規則を当てて比べる（確保しない）。
fn same_word(a: &str, b: &str) -> bool {
    fn canon(s: &str) -> impl Iterator<Item = u8> + '_ {
        s.trim()
            .bytes()
            .filter(|&b| b != b'-' && b != b'_')
            .map(|b| b.to_ascii_lowercase())
    }
    canon(a).eq(canon(b))
}

/// 記録を出さずに「この描画メソッドの語が描かれるか」を答える
/// （`ComposeMethod::from_name(name).is_implemented()` と同じ答え・未知の語で `debug!` を出さない）。
/// 合成のたびに引かれるので確保しない（大文字や `-`・`_` の入った語でも）。
pub fn is_implemented_name(name: &str) -> bool {
    lookup(name).is_some_and(ComposeMethod::is_implemented)
}

/// 記録を出さずに「この描画メソッドの語が語の表に在るか」を答える（未知の語なら false）。
pub(crate) fn is_known_name(name: &str) -> bool {
    lookup(name).is_some()
}

#[cfg(test)]
#[path = "method_words_tests.rs"]
mod method_words_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// 網羅 match ガード: `ComposeMethod` の全 variant を名指しする。
    ///
    /// `#[non_exhaustive]` はクレート外の網羅 match のみを禁じるため、クレート内の本テストは
    /// 全 variant を列挙できる。variant を追加／削除するとこの match が壊れ、写像表の
    /// 全量列挙契約の逸脱を静的に検出する。
    #[test]
    fn compose_method_is_fully_enumerated() {
        fn name(m: &ComposeMethod) -> &'static str {
            match m {
                ComposeMethod::Overlay => "overlay",
                ComposeMethod::OverlayFast => "overlay-fast",
                ComposeMethod::Interpolate => "interpolate",
                ComposeMethod::Replace => "replace",
                ComposeMethod::Asis => "asis",
                ComposeMethod::Base => "base",
                ComposeMethod::Reduce => "reduce",
                ComposeMethod::Blend(_) => "blend",
                ComposeMethod::Composite(_) => "composite",
                ComposeMethod::Auto => "auto",
                ComposeMethod::Unknown(_) => "unknown",
            }
        }
        // 呼ばれなくても型検査で網羅が確かめられる。
        let _ = name;
    }

    /// 網羅 match ガード: `BlendKind` の全 26 種を名指しし、`ALL` が D2D の列挙の順で覆う。
    #[test]
    fn blend_kind_is_fully_enumerated() {
        fn index(k: BlendKind) -> usize {
            match k {
                BlendKind::Multiply => 0,
                BlendKind::Screen => 1,
                BlendKind::Darken => 2,
                BlendKind::Lighten => 3,
                BlendKind::Dissolve => 4,
                BlendKind::ColorBurn => 5,
                BlendKind::LinearBurn => 6,
                BlendKind::DarkerColor => 7,
                BlendKind::LighterColor => 8,
                BlendKind::ColorDodge => 9,
                BlendKind::LinearDodge => 10,
                BlendKind::Overlay => 11,
                BlendKind::SoftLight => 12,
                BlendKind::HardLight => 13,
                BlendKind::VividLight => 14,
                BlendKind::LinearLight => 15,
                BlendKind::PinLight => 16,
                BlendKind::HardMix => 17,
                BlendKind::Difference => 18,
                BlendKind::Exclusion => 19,
                BlendKind::Hue => 20,
                BlendKind::Saturation => 21,
                BlendKind::Color => 22,
                BlendKind::Luminosity => 23,
                BlendKind::Subtract => 24,
                BlendKind::Division => 25,
            }
        }
        for (i, k) in BlendKind::ALL.into_iter().enumerate() {
            assert_eq!(index(k), i, "{k:?}");
        }
    }

    /// 網羅 match ガード: `CompositeRule` の全 13 種と `ALL` の順。
    #[test]
    fn composite_rule_is_fully_enumerated() {
        fn index(c: CompositeRule) -> usize {
            match c {
                CompositeRule::SourceOver => 0,
                CompositeRule::DestinationOver => 1,
                CompositeRule::SourceIn => 2,
                CompositeRule::DestinationIn => 3,
                CompositeRule::SourceOut => 4,
                CompositeRule::DestinationOut => 5,
                CompositeRule::SourceAtop => 6,
                CompositeRule::DestinationAtop => 7,
                CompositeRule::Xor => 8,
                CompositeRule::Plus => 9,
                CompositeRule::SourceCopy => 10,
                CompositeRule::BoundedSourceCopy => 11,
                CompositeRule::MaskInvert => 12,
            }
        }
        for (i, c) in CompositeRule::ALL.into_iter().enumerate() {
            assert_eq!(index(c), i, "{c:?}");
        }
    }

    /// 今の重ね方の語の 7 つの意味・ブレンド 26 種と組 25・重ね方 13 が描ける。`d2d-dissolve` の組・`auto`・未知は描かない。
    #[test]
    fn meanings_and_rules_are_implemented() {
        assert!(ComposeMethod::Overlay.is_implemented());
        assert!(ComposeMethod::OverlayFast.is_implemented());
        assert!(ComposeMethod::Interpolate.is_implemented());
        assert!(ComposeMethod::Replace.is_implemented());
        assert!(ComposeMethod::Asis.is_implemented());
        assert!(ComposeMethod::Base.is_implemented());
        assert!(ComposeMethod::Reduce.is_implemented());

        for k in BlendKind::ALL {
            assert!(
                ComposeMethod::Blend(BlendMode::new(k)).is_implemented(),
                "{k:?}"
            );
            assert_eq!(
                ComposeMethod::Blend(BlendMode::atop(k)).is_implemented(),
                k != BlendKind::Dissolve,
                "{k:?}"
            );
        }
        for c in CompositeRule::ALL {
            assert!(ComposeMethod::Composite(c).is_implemented(), "{c:?}");
        }
        assert!(!ComposeMethod::Auto.is_implemented());
        assert!(!ComposeMethod::Unknown("future".into()).is_implemented());
    }

    /// 写像表準拠: `add`/`bind` は overlay 同義・大小文字無視。
    #[test]
    fn from_name_maps_overlay_synonyms() {
        assert_eq!(ComposeMethod::from_name("overlay"), ComposeMethod::Overlay);
        assert_eq!(ComposeMethod::from_name("add"), ComposeMethod::Overlay);
        assert_eq!(ComposeMethod::from_name("bind"), ComposeMethod::Overlay);
        assert_eq!(ComposeMethod::from_name("OVERLAY"), ComposeMethod::Overlay);
        assert_eq!(ComposeMethod::from_name("  Add  "), ComposeMethod::Overlay);
    }

    /// 写像表準拠: ハイフン／連結の両書式・単純メソッド群。
    #[test]
    fn from_name_maps_simple_methods() {
        assert_eq!(
            ComposeMethod::from_name("overlayfast"),
            ComposeMethod::OverlayFast
        );
        assert_eq!(
            ComposeMethod::from_name("overlay-fast"),
            ComposeMethod::OverlayFast
        );
        assert_eq!(
            ComposeMethod::from_name("interpolate"),
            ComposeMethod::Interpolate
        );
        assert_eq!(ComposeMethod::from_name("replace"), ComposeMethod::Replace);
        assert_eq!(ComposeMethod::from_name("asis"), ComposeMethod::Asis);
        assert_eq!(ComposeMethod::from_name("base"), ComposeMethod::Base);
        assert_eq!(ComposeMethod::from_name("reduce"), ComposeMethod::Reduce);
        assert_eq!(ComposeMethod::from_name("auto"), ComposeMethod::Auto);
    }

    /// ukadoc の blend-*（`-fast` は `SOURCE_ATOP` の組）と旧い別名。
    #[test]
    fn from_name_maps_blend_family() {
        assert_eq!(
            ComposeMethod::from_name("blend-multiply"),
            ComposeMethod::Blend(BlendMode::new(BlendKind::Multiply))
        );
        assert_eq!(
            ComposeMethod::from_name("blend-multiply-fast"),
            ComposeMethod::Blend(BlendMode::atop(BlendKind::Multiply))
        );
        assert_eq!(
            ComposeMethod::from_name("blend-darker-color"),
            ComposeMethod::Blend(BlendMode::new(BlendKind::DarkerColor))
        );
        assert_eq!(
            ComposeMethod::from_name("overlaymultiply"),
            ComposeMethod::Blend(BlendMode::atop(BlendKind::Multiply))
        );
        assert_eq!(
            ComposeMethod::from_name("overlayscreen"),
            ComposeMethod::Blend(BlendMode::atop(BlendKind::Screen))
        );
    }

    /// 確保しない [`is_implemented_name`] は `from_name(..).is_implemented()` と同じ答え（大文字・区切り・空白・
    /// 似た綴りの語も）。
    #[test]
    fn is_implemented_name_matches_from_name() {
        for name in [
            "overlay",
            "OVERLAY",
            " Over-Lay ",
            "o_v-e_rlay",
            "add",
            "ADD",
            "Bind",
            "b-i-n-d",
            "overlayfast",
            "overlay-fast",
            "Inter-Polate",
            "REPLACE",
            "asis",
            "base",
            "reduce",
            "overla",
            "overlayy",
            "addd",
            "",
            "  ",
            "blend-add",
            "ＯＶＥＲＬＡＹ",
            "bïnd",
        ] {
            assert_eq!(
                is_implemented_name(name),
                ComposeMethod::from_name(name).is_implemented(),
                "{name:?}"
            );
        }
    }

    /// 未知メソッドは原文保持の `Unknown` シームへ吸収する。
    #[test]
    fn from_name_absorbs_unknown() {
        assert_eq!(
            ComposeMethod::from_name("someFutureMethod"),
            ComposeMethod::Unknown("someFutureMethod".into())
        );
        // blend 接頭辞だが未知の種別も Unknown へ（誤った BlendMode 生成をしない）。
        assert_eq!(
            ComposeMethod::from_name("blend-nonsense"),
            ComposeMethod::Unknown("blend-nonsense".into())
        );
    }
}
