use areka_parsers::shell::{AppendTarget, Element, ElementClip, ElementOptions};

use crate::fold::fold_shell_with;
use crate::normalized::SurfaceMaster;
use crate::plan_test_support::{component_of, elem, fresh_world, shell_of, surface_def};
use crate::world::Records;

fn clipped(path: &str, x: i64, y: i64, options: &str) -> Element {
    Element {
        options: ElementOptions::new(options.to_string()),
        ..elem(0, path, x, y)
    }
}

fn fold_one(element: Element) -> crate::normalized::NormalizedElement {
    let mut world = fresh_world();
    let surf = surface_def(vec![AppendTarget::Single(0)], vec![element]);
    fold_shell_with(&mut world, &shell_of(vec![surf]), Records::Emit);
    let master = component_of::<SurfaceMaster>(&world, 0).expect("id=0 が常駐する");
    master.elements[0].clone()
}

#[test]
fn negative_left_top_shift_the_position() {
    let e = fold_one(clipped("a.png", 10, 20, "--clipping,-5,-7,30,40"));
    assert_eq!(e.transform.offset(), (15, 27));
    assert_eq!(
        e.clip,
        Some(ElementClip {
            left: -5,
            top: -7,
            right: 30,
            bottom: 40
        })
    );
}

#[test]
fn positive_rect_keeps_the_position() {
    let e = fold_one(clipped("a.png", 10, 20, "--clipping,5,7,30,40"));
    assert_eq!(e.transform.offset(), (10, 20));
    assert!(e.clip.is_some());
}

#[test]
fn row_without_rect_keeps_the_position() {
    let e = fold_one(elem(0, "a.png", 10, 20));
    assert_eq!(e.transform.offset(), (10, 20));
    assert_eq!(e.clip, None);
}

#[test]
fn nested_surface_row_has_no_clip() {
    let e = fold_one(clipped("3", 10, 20, "--clipping,-5,-7,30,40"));
    assert_eq!(e.transform.offset(), (10, 20));
    assert_eq!(e.clip, None);
}

#[test]
fn shift_saturates_instead_of_overflowing() {
    let e = fold_one(clipped("a.png", i64::MAX, 0, "--clipping,-5,0,30,40"));
    assert_eq!(e.transform.offset().0, i64::MAX);
    let e = fold_one(clipped(
        "a.png",
        0,
        0,
        &format!("--clipping,{},0,30,40", i64::MIN),
    ));
    assert_eq!(e.transform.offset().0, i64::MAX);
}

#[test]
fn row_carries_alpha_and_raw_options() {
    let text = "--alpha,128,--scaling,50%,50%";
    let e = fold_one(clipped("a.png", 0, 0, text));
    assert_eq!(e.alpha, Some(128));
    assert_eq!(e.options.as_str(), text);
    let nested = fold_one(clipped("3", 0, 0, text));
    assert_eq!((nested.alpha, nested.options.as_str()), (Some(128), text));
}
