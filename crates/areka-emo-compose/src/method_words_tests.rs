use super::*;
use areka_parsers::shell::{BLEND_ELEMENT_WORDS, D2D_ELEMENT_WORDS, canonical_method_name};

fn spellings() -> impl Iterator<Item = (&'static str, &'static ComposeMethod)> {
    METHOD_WORDS
        .iter()
        .flat_map(|g| g.iter())
        .map(|(w, m)| (*w, m))
}

#[test]
fn table_holds_64_canonical_53_alias_and_10_current_words() {
    let canonical = spellings().filter(|(w, _)| w.starts_with("d2d-")).count();
    let alias = spellings()
        .filter(|(w, m)| !w.starts_with("d2d-") && matches!(m, ComposeMethod::Blend(_)))
        .count();
    let current = spellings()
        .filter(|(_, m)| !matches!(m, ComposeMethod::Blend(_) | ComposeMethod::Composite(_)))
        .count();
    assert_eq!((canonical, alias, current), (64, 53, 10));
}

#[test]
fn spellings_are_distinct_after_normalization() {
    let mut seen: Vec<String> = spellings()
        .map(|(w, _)| canonical_method_name(w).into_owned())
        .collect();
    let n = seen.len();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), n);
}

#[test]
fn canonical_names_follow_the_d2d_rule() {
    for c in CompositeRule::ALL {
        assert_eq!(
            ComposeMethod::from_name(&format!("d2d-{}", c.name())),
            ComposeMethod::Composite(c)
        );
    }
    for k in BlendKind::ALL {
        assert_eq!(
            ComposeMethod::from_name(&format!("d2d-{}", k.name())),
            ComposeMethod::Blend(BlendMode::new(k))
        );
        let atop = ComposeMethod::from_name(&format!("d2d-{}-source-atop", k.name()));
        if k == BlendKind::Dissolve {
            assert!(matches!(atop, ComposeMethod::Unknown(_)), "{atop:?}");
        } else {
            assert_eq!(atop, ComposeMethod::Blend(BlendMode::atop(k)));
        }
    }
    assert_eq!(CompositeRule::SourceOver.name(), "source-over");
    assert_eq!(
        CompositeRule::BoundedSourceCopy.name(),
        "bounded-source-copy"
    );
    assert_eq!(BlendKind::LinearDodge.name(), "linear-dodge");
    assert_eq!(BlendKind::Division.name(), "division");
}

#[test]
fn ukadoc_aliases_resolve_to_the_canonical_rule() {
    for (alias, canonical) in [
        ("blend-add", "d2d-linear-dodge"),
        ("blend-add-fast", "d2d-linear-dodge-source-atop"),
        ("blend-divide", "d2d-division"),
        ("blend-divide-fast", "d2d-division-source-atop"),
        ("blend-dither", "d2d-dissolve"),
        ("blend-multiply-fast", "d2d-multiply-source-atop"),
        ("overlaymultiply", "d2d-multiply-source-atop"),
        ("overlayscreen", "d2d-screen-source-atop"),
        ("blend-soft-light", "d2d-soft-light"),
        ("Blend_Vivid-Light-FAST", "d2d-vivid-light-source-atop"),
    ] {
        let m = ComposeMethod::from_name(alias);
        assert!(matches!(m, ComposeMethod::Blend(_)), "{alias}: {m:?}");
        assert_eq!(m, ComposeMethod::from_name(canonical), "{alias}");
    }
}

#[test]
fn every_reader_blend_word_but_glow_is_a_blend_rule() {
    for w in BLEND_ELEMENT_WORDS {
        let m = ComposeMethod::from_name(w);
        if w.contains("glow") {
            assert!(matches!(m, ComposeMethod::Unknown(_)), "{w}: {m:?}");
        } else {
            assert!(matches!(m, ComposeMethod::Blend(_)), "{w}: {m:?}");
        }
    }
}

#[test]
fn spellings_off_the_table_are_unknown() {
    for w in [
        "blend-dither-fast",
        "blend_dither_fast",
        "blendditherfast",
        "blend-add-glow",
        "blend-add-glow-fast",
        "blend-color-dodge-glow",
        "blend-color-dodge-glow-fast",
        "blend-nonsense",
        "d2d-nonsense",
        "d2d-dissolve-source-atop",
        "d2d",
        "d2d-",
        "blend",
    ] {
        assert_eq!(
            ComposeMethod::from_name(w),
            ComposeMethod::Unknown(w.into()),
            "{w}"
        );
        assert!(!is_known_name(w), "{w}");
    }
}

#[test]
fn every_spelling_but_auto_is_drawable() {
    let undrawable: Vec<&str> = spellings()
        .filter(|(w, _)| !is_implemented_name(w))
        .map(|(w, _)| w)
        .collect();
    assert_eq!(undrawable, ["auto"]);
}

#[test]
fn drawable_answer_is_the_same_from_name_and_meaning() {
    for (w, _) in spellings() {
        for v in [
            w.to_owned(),
            w.to_ascii_uppercase(),
            w.replace('-', "_"),
            w.replace('-', ""),
            format!("  {w} "),
        ] {
            assert_eq!(
                is_implemented_name(&v),
                ComposeMethod::from_name(&v).is_implemented(),
                "{v:?}"
            );
        }
    }
}

#[test]
fn word_match_agrees_with_the_reader_normalization() {
    let words: Vec<&str> = spellings()
        .map(|(w, _)| w)
        .chain([
            "  Over-Lay ",
            "OVERLAY_FAST",
            "d2d_xor",
            "ＯＶＥＲＬＡＹ",
            "bïnd",
            "",
        ])
        .collect();
    for a in &words {
        for b in spellings().map(|(w, _)| w) {
            assert_eq!(
                same_word(a, b),
                canonical_method_name(a) == canonical_method_name(b),
                "{a:?} {b:?}"
            );
        }
    }
}

const COMPOSITES: [(&str, CompositeRule); 13] = [
    ("d2d-source-over", CompositeRule::SourceOver),
    ("d2d-destination-over", CompositeRule::DestinationOver),
    ("d2d-source-in", CompositeRule::SourceIn),
    ("d2d-destination-in", CompositeRule::DestinationIn),
    ("d2d-source-out", CompositeRule::SourceOut),
    ("d2d-destination-out", CompositeRule::DestinationOut),
    ("d2d-source-atop", CompositeRule::SourceAtop),
    ("d2d-destination-atop", CompositeRule::DestinationAtop),
    ("d2d-xor", CompositeRule::Xor),
    ("d2d-plus", CompositeRule::Plus),
    ("d2d-source-copy", CompositeRule::SourceCopy),
    ("d2d-bounded-source-copy", CompositeRule::BoundedSourceCopy),
    ("d2d-mask-invert", CompositeRule::MaskInvert),
];

const CURRENT_WORDS: [(&str, &str); 6] = [
    ("overlay", "d2d-source-over"),
    ("overlay-fast", "d2d-source-atop"),
    ("overlayfast", "d2d-source-atop"),
    ("interpolate", "d2d-destination-over"),
    ("reduce", "d2d-destination-in"),
    ("replace", "d2d-bounded-source-copy"),
];

// (正規の名の d2d- の後ろ, ukadoc の blend- の後ろ, 種類)
const BLENDS: [(&str, &str, BlendKind); 26] = [
    ("multiply", "multiply", BlendKind::Multiply),
    ("screen", "screen", BlendKind::Screen),
    ("darken", "darken", BlendKind::Darken),
    ("lighten", "lighten", BlendKind::Lighten),
    ("dissolve", "dither", BlendKind::Dissolve),
    ("color-burn", "color-burn", BlendKind::ColorBurn),
    ("linear-burn", "linear-burn", BlendKind::LinearBurn),
    ("darker-color", "darker-color", BlendKind::DarkerColor),
    ("lighter-color", "lighter-color", BlendKind::LighterColor),
    ("color-dodge", "color-dodge", BlendKind::ColorDodge),
    ("linear-dodge", "add", BlendKind::LinearDodge),
    ("color", "color", BlendKind::Color),
    ("subtract", "subtract", BlendKind::Subtract),
    ("overlay", "overlay", BlendKind::Overlay),
    ("soft-light", "soft-light", BlendKind::SoftLight),
    ("hard-light", "hard-light", BlendKind::HardLight),
    ("vivid-light", "vivid-light", BlendKind::VividLight),
    ("linear-light", "linear-light", BlendKind::LinearLight),
    ("pin-light", "pin-light", BlendKind::PinLight),
    ("hard-mix", "hard-mix", BlendKind::HardMix),
    ("difference", "difference", BlendKind::Difference),
    ("exclusion", "exclusion", BlendKind::Exclusion),
    ("hue", "hue", BlendKind::Hue),
    ("saturation", "saturation", BlendKind::Saturation),
    ("luminosity", "luminosity", BlendKind::Luminosity),
    ("division", "divide", BlendKind::Division),
];

/// 期待の表から (綴り, 解けるべき値) の正規の名 64 と別名 59（ukadoc 53 + 今の重ね方の語 6）を作る。
type Expected = Vec<(String, ComposeMethod)>;

fn expected() -> (Expected, Expected) {
    let mut canonical = Vec::new();
    let mut alias = Vec::new();
    for (w, c) in COMPOSITES {
        canonical.push((w.to_owned(), ComposeMethod::Composite(c)));
    }
    for (name, ukadoc, kind) in BLENDS {
        let plain = ComposeMethod::Blend(BlendMode::new(kind));
        canonical.push((format!("d2d-{name}"), plain.clone()));
        alias.push((format!("blend-{ukadoc}"), plain));
        if kind != BlendKind::Dissolve {
            let atop = ComposeMethod::Blend(BlendMode::atop(kind));
            canonical.push((format!("d2d-{name}-source-atop"), atop.clone()));
            alias.push((format!("blend-{ukadoc}-fast"), atop));
        }
    }
    let atop = |k| ComposeMethod::Blend(BlendMode::atop(k));
    alias.push(("overlaymultiply".into(), atop(BlendKind::Multiply)));
    alias.push(("overlayscreen".into(), atop(BlendKind::Screen)));
    (canonical, alias)
}

#[test]
fn every_canonical_spelling_resolves_to_its_expected_rule() {
    let (canonical, _) = expected();
    assert_eq!(canonical.len(), 64);
    for (w, want) in &canonical {
        assert_eq!(ComposeMethod::from_name(w), *want, "{w}");
        assert!(is_implemented_name(w), "{w}");
        let mix = crate::draw_plan::mix_of(want).expect(w);
        assert_eq!(mix.to_string(), *w, "{w}");
    }
}

#[test]
fn every_alias_spelling_gives_the_value_of_its_canonical_name() {
    let (_, alias) = expected();
    assert_eq!(alias.len(), 53);
    for (w, want) in &alias {
        assert_eq!(ComposeMethod::from_name(w), *want, "{w}");
        assert!(is_implemented_name(w), "{w}");
    }
    let mix = |w| crate::draw_plan::mix_of(&ComposeMethod::from_name(w));
    assert_eq!(CURRENT_WORDS.len(), 6);
    for (w, canonical) in CURRENT_WORDS {
        assert!(mix(w).is_some(), "{w}");
        assert_eq!(mix(w), mix(canonical), "{w}");
    }
}

#[test]
fn every_spelling_in_the_table_is_in_the_expectation() {
    let (canonical, alias) = expected();
    for (w, _) in spellings() {
        let known = canonical.iter().chain(&alias).any(|(e, _)| same_word(e, w))
            || CURRENT_WORDS.iter().any(|(e, _)| same_word(e, w))
            || ["add", "bind", "asis", "base", "auto"].contains(&w);
        assert!(known, "{w}");
    }
}

#[test]
fn every_reader_d2d_word_is_a_drawable_word() {
    for w in D2D_ELEMENT_WORDS {
        assert!(is_implemented_name(w), "{w}");
        assert!(ComposeMethod::from_name(w).is_implemented(), "{w}");
    }
    for w in BLEND_ELEMENT_WORDS.iter().filter(|w| !w.contains("glow")) {
        assert!(is_implemented_name(w), "{w}");
    }
}
