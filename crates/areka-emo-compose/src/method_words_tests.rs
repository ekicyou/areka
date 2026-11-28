use super::*;
use areka_parsers::shell::{BLEND_ELEMENT_WORDS, canonical_method_name};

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
fn only_the_current_nine_spellings_are_drawable() {
    let drawable: Vec<&str> = spellings()
        .filter(|(w, _)| is_implemented_name(w))
        .map(|(w, _)| w)
        .collect();
    assert_eq!(
        drawable,
        [
            "overlay",
            "add",
            "bind",
            "overlayfast",
            "interpolate",
            "replace",
            "asis",
            "base",
            "reduce"
        ]
    );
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
