//! 描く計画 `DrawPlan` と、語 → 重ね方 `Mix` の写し（どちらも純粋な値）。

use areka_emo_atlas::ElementId;

use crate::fit::Fit;
use crate::look::Crop;
use crate::method::{BlendKind, BlendMode, ComposeMethod, CompositeRule};
use crate::normalized::Transform;
use crate::origin::{Origin, OriginId};
use crate::plan::Extent;

/// 計画の重ね方（D2D の値への写しは emo-present の 1 か所）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mix {
    /// D2D の重ね方。
    Composite(CompositeRule),
    /// D2D のブレンド（`SOURCE_ATOP` で閉じる組も）。
    Blend(BlendMode),
}

impl Mix {
    /// 普通に重ねる（`d2d-source-over`）。
    pub const SOURCE_OVER: Mix = Mix::Composite(CompositeRule::SourceOver);
}

impl std::fmt::Display for Mix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Mix::Composite(c) => write!(f, "d2d-{}", c.name()),
            Mix::Blend(BlendMode {
                kind,
                source_atop: false,
            }) => write!(f, "d2d-{}", kind.name()),
            Mix::Blend(BlendMode {
                kind,
                source_atop: true,
            }) => write!(f, "d2d-{}-source-atop", kind.name()),
        }
    }
}

/// 整数の矩形（左上と大きさ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IRect {
    /// 左端。
    pub x: i64,
    /// 上端。
    pub y: i64,
    /// 幅。
    pub w: u32,
    /// 高さ。
    pub h: u32,
}

/// 計画の 1 項。
#[derive(Debug, Clone, PartialEq)]
pub enum PlanItem {
    /// 絵 1 枚（`range` は `replace` の範囲）。
    Image {
        /// 絵の ID（通常の絵か `asis` 用の絵）。
        element: ElementId,
        /// 描く大きさと反転。`None` は元の大きさ。
        fit: Option<Fit>,
        /// 置き方（変形は `fit` の後に掛かる）。
        transform: Transform,
        /// 不透明度（0〜1）。
        opacity: f32,
        /// 重ね方。
        mix: Mix,
        /// `replace` の置き換える範囲（変形する前の場所。`transform` の変形は絵と一緒に掛かる）。
        range: Option<IRect>,
    },
    /// 黒の不透明の塗り（入れ子の `asis` の下地）。
    Fill {
        /// 塗る範囲。
        rect: IRect,
    },
    /// 透明から始まる 1 枚のまとめを開く。中の項の位置と範囲はまとめの左上からの値。
    GroupBegin {
        /// まとめの 1 枚を描く大きさと反転。`None` は元の大きさ。
        fit: Option<Fit>,
        /// まとめの置き方（変形は `fit` の後に掛かる）。
        transform: Transform,
        /// まとめ全体の不透明度（0〜1）。
        opacity: f32,
        /// まとめ全体の重ね方。
        mix: Mix,
        /// `replace` の置き換える範囲（変形する前の場所）。入れ子の面の外形か、`crop` が在れば
        /// `crop` の写る先を外向きに丸めた矩形。
        range: Option<IRect>,
        /// 中の座標の切り抜き（合成の計画の段では `None`）。`fit` の元の大きさの外へも出る。
        crop: Option<Crop>,
    },
    /// まとめを閉じる。
    GroupEnd,
}

/// 面 1 つの「描く順の項の列」。
#[derive(Debug, Clone, PartialEq)]
pub struct DrawPlan {
    /// 描く面。
    pub surface_id: u32,
    /// 今の土台の面。
    pub base_surface: u32,
    /// 外形。
    pub extent: Extent,
    /// 描く順の項。
    pub items: Vec<PlanItem>,
    /// 出どころの表。
    pub origins: Vec<Origin>,
    /// 項ごとの出どころ（`items` と同じ長さ・`GroupEnd` は対の `GroupBegin` と同じ）。
    pub item_origins: Vec<OriginId>,
}

/// 語 → 重ね方の 1 か所の写し。描けない語は `None`。
pub(crate) fn mix_of(method: &ComposeMethod) -> Option<Mix> {
    let rule = |c| Some(Mix::Composite(c));
    match method {
        ComposeMethod::Overlay | ComposeMethod::Asis | ComposeMethod::Base => {
            Some(Mix::SOURCE_OVER)
        }
        ComposeMethod::OverlayFast => rule(CompositeRule::SourceAtop),
        ComposeMethod::Interpolate => rule(CompositeRule::DestinationOver),
        ComposeMethod::Replace => rule(CompositeRule::BoundedSourceCopy),
        ComposeMethod::Reduce => rule(CompositeRule::DestinationIn),
        ComposeMethod::Composite(c) => rule(*c),
        ComposeMethod::Blend(BlendMode {
            kind: BlendKind::Dissolve,
            source_atop: true,
        }) => None,
        ComposeMethod::Blend(m) => Some(Mix::Blend(*m)),
        ComposeMethod::Auto | ComposeMethod::Unknown(_) => None,
    }
}

#[cfg(test)]
#[path = "draw_plan_tests.rs"]
mod plan_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use areka_parsers::shell::{BLEND_ELEMENT_WORDS, D2D_ELEMENT_WORDS};

    const GLOW: [&str; 4] = [
        "blend-add-glow",
        "blend-add-glow-fast",
        "blend-color-dodge-glow",
        "blend-color-dodge-glow-fast",
    ];

    #[test]
    fn mix_table_per_word() {
        let t = |w: &str| mix_of(&ComposeMethod::from_name(w));
        let rule = |c| Some(Mix::Composite(c));
        assert_eq!(t("overlay"), Some(Mix::SOURCE_OVER));
        assert_eq!(t("add"), Some(Mix::SOURCE_OVER));
        assert_eq!(t("bind"), Some(Mix::SOURCE_OVER));
        assert_eq!(t("overlay-fast"), rule(CompositeRule::SourceAtop));
        assert_eq!(t("overlayfast"), rule(CompositeRule::SourceAtop));
        assert_eq!(t("interpolate"), rule(CompositeRule::DestinationOver));
        assert_eq!(t("replace"), rule(CompositeRule::BoundedSourceCopy));
        assert_eq!(t("asis"), Some(Mix::SOURCE_OVER));
        assert_eq!(t("base"), Some(Mix::SOURCE_OVER));
        assert_eq!(t("reduce"), rule(CompositeRule::DestinationIn));
        assert_eq!(t("d2d-source-copy"), rule(CompositeRule::SourceCopy));
        assert_eq!(t("d2d-xor"), rule(CompositeRule::Xor));
        assert_eq!(
            t("blend-multiply"),
            Some(Mix::Blend(BlendMode::new(BlendKind::Multiply)))
        );
        assert_eq!(
            t("blend-screen-fast"),
            Some(Mix::Blend(BlendMode::atop(BlendKind::Screen)))
        );
        assert_eq!(
            t("d2d-dissolve"),
            Some(Mix::Blend(BlendMode::new(BlendKind::Dissolve)))
        );
        assert_eq!(
            mix_of(&ComposeMethod::Blend(BlendMode::atop(BlendKind::Dissolve))),
            None
        );
        assert_eq!(t("auto"), None);
        assert_eq!(t("nonsense"), None);
    }

    #[test]
    fn only_glow_spellings_stay_undrawable() {
        for w in BLEND_ELEMENT_WORDS.iter().chain(D2D_ELEMENT_WORDS) {
            let m = ComposeMethod::from_name(w);
            let drawable = !GLOW.contains(w);
            assert_eq!(mix_of(&m).is_some(), drawable, "{w}: {m:?}");
            assert_eq!(m.is_implemented(), drawable, "{w}");
            assert_eq!(crate::method::is_implemented_name(w), drawable, "{w}");
        }
    }

    #[test]
    fn canonical_names_round_trip_through_mix() {
        for w in D2D_ELEMENT_WORDS {
            let mix = mix_of(&ComposeMethod::from_name(w)).expect(w);
            assert_eq!(mix.to_string(), *w);
        }
    }

    #[test]
    fn mix_exists_exactly_when_drawable() {
        for w in [
            "overlay",
            "replace",
            "asis",
            "base",
            "reduce",
            "auto",
            "blend-add",
            "d2d-plus",
            "blend-add-glow",
            "blend-color-dodge-glow-fast",
            "x",
        ] {
            let m = ComposeMethod::from_name(w);
            assert_eq!(mix_of(&m).is_some(), m.is_implemented(), "{w}");
        }
    }
}
