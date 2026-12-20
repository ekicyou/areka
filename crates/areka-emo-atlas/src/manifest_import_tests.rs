//! `import` の行が焼く一覧へ足す絵の検査。

use super::*;
use crate::test_support::{elem, set, surface};
use areka_parsers::shell::{Animation, DrawMethod, Interval, Pattern, PatternWait};
use std::path::Path;

fn import_anim(names: &[&str]) -> Animation {
    anim_with_method("import", names)
}

fn anim_with_method(method: &str, names: &[&str]) -> Animation {
    Animation {
        options: Default::default(),
        id: 0,
        interval: Interval::Other("always".into()),
        patterns: names
            .iter()
            .enumerate()
            .map(|(index, name)| Pattern {
                index: index as u32,
                method: DrawMethod::new(method.to_string()),
                surface_id: 0,
                target: (*name).to_string(),
                wait: PatternWait::fixed(0),
                x: 0,
                y: 0,
            })
            .collect(),
    }
}

fn keys_for(elements: Vec<areka_parsers::shell::Element>, names: &[&str]) -> Vec<(u32, String)> {
    keys_for_anim(elements, import_anim(names))
}

fn keys_for_anim(
    elements: Vec<areka_parsers::shell::Element>,
    anim: Animation,
) -> Vec<(u32, String)> {
    let mut s = surface(0, elements);
    s.animations = vec![anim];
    let surfaces = vec![s];
    let m = ManifestDeriver.derive(&[set(&surfaces, Path::new("shell/master"))]);
    m.keys
        .iter()
        .map(|k| (k.set.0, k.rel_path.clone()))
        .collect()
}

#[test]
fn import_only_image_is_baked() {
    let got = keys_for(vec![elem(0, "base.png")], &["anim.gif"]);
    assert_eq!(
        got,
        vec![(0, "anim.gif".to_string()), (0, "base.png".to_string())]
    );
}

#[test]
fn import_naming_an_element_file_is_one_key() {
    let got = keys_for(vec![elem(0, "base.png")], &["base.png", "base.png"]);
    assert_eq!(got, vec![(0, "base.png".to_string())]);
}

#[test]
fn import_with_empty_name_adds_no_key() {
    let got = keys_for(vec![elem(0, "base.png")], &[""]);
    assert_eq!(got, vec![(0, "base.png".to_string())]);
}

#[test]
fn non_import_row_with_a_name_adds_no_key() {
    let got = keys_for_anim(
        vec![elem(0, "base.png")],
        anim_with_method("overlay", &["anim.gif"]),
    );
    assert_eq!(got, vec![(0, "base.png".to_string())]);
}
