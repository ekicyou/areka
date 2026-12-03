//! element定義のオプションの並びの読みの檻。

use super::element_options::{ElementClip, read_options};
use super::model::{ElementOptionFault, ElementOptions};

fn clip(left: i64, top: i64, right: i64, bottom: i64) -> ElementClip {
    ElementClip {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn text_is_kept_as_written() {
    let text = "--clipping,10,10,50,50,--alpha,128";
    let options = ElementOptions::new(text.to_string());
    assert_eq!(options.clipping(), Some(clip(10, 10, 50, 50)));
    assert_eq!(options.as_str(), text);
}

#[test]
fn empty_text_has_no_clip_and_no_faults() {
    let reading = read_options("");
    assert_eq!(reading.clip, None);
    assert!(reading.faults.is_empty());
    assert_eq!(ElementOptions::new(String::new()).clipping(), None);
}

#[test]
fn name_is_ascii_case_insensitive() {
    for text in [
        "--Clipping,1,2,3,4",
        "--CLIPPING,1,2,3,4",
        "--clipping,1,2,3,4",
    ] {
        let reading = read_options(text);
        assert_eq!(reading.clip, Some(clip(1, 2, 3, 4)), "{text}");
        assert!(reading.faults.is_empty(), "{text}");
    }
}

#[test]
fn following_option_is_not_taken_as_value() {
    let reading = read_options("--clipping,100,100,300,300,--alpha,128");
    assert_eq!(reading.clip, Some(clip(100, 100, 300, 300)));
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::NotDrawn, "--alpha,128".to_string())]
    );
}

#[test]
fn negative_values_are_values_not_names() {
    let reading = read_options("--clipping,-5,-6,7,8");
    assert_eq!(reading.clip, Some(clip(-5, -6, 7, 8)));
    assert!(reading.faults.is_empty());
}

#[test]
fn too_few_values_mean_not_written() {
    let text = "--clipping,100,100,300";
    let reading = read_options(text);
    assert_eq!(reading.clip, None);
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::ClipTooFew, text.to_string())]
    );

    let text = "--clipping,100,100,300,--alpha,128";
    let reading = read_options(text);
    assert_eq!(reading.clip, None);
    assert_eq!(
        reading.faults,
        vec![
            (ElementOptionFault::ClipTooFew, text.to_string()),
            (ElementOptionFault::NotDrawn, "--alpha,128".to_string()),
        ]
    );
}

#[test]
fn short_last_clipping_falls_back_to_previous_complete_one() {
    let text = "--clipping,1,2,3,4,--clipping,5,6";
    let reading = read_options(text);
    assert_eq!(reading.clip, Some(clip(1, 2, 3, 4)));
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::ClipTooFew, text.to_string())]
    );
}

#[test]
fn empty_rect_is_returned_with_fault() {
    let text = "--clipping,300,100,100,300";
    let reading = read_options(text);
    assert_eq!(reading.clip, Some(clip(300, 100, 100, 300)));
    assert!(reading.clip.unwrap().is_empty());
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::ClipEmpty, text.to_string())]
    );
    assert!(clip(0, 5, 10, 5).is_empty());
    assert!(!clip(0, 0, 1, 1).is_empty());
}

#[test]
fn repeated_clipping_uses_the_last() {
    let text = "--clipping,1,2,3,4,--clipping,10,20,30,40";
    let reading = read_options(text);
    assert_eq!(reading.clip, Some(clip(10, 20, 30, 40)));
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::ClipRepeated, text.to_string())]
    );
}

#[test]
fn unreadable_value_is_zero() {
    let text = "--clipping,100,a,300,300";
    let reading = read_options(text);
    assert_eq!(reading.clip, Some(clip(100, 0, 300, 300)));
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::ClipNotInteger, text.to_string())]
    );
}

#[test]
fn unused_fields_are_gathered_into_one_fault() {
    let reading = read_options("--source,x,--clipping,1,2,3,4,5,--foo");
    assert_eq!(reading.clip, Some(clip(1, 2, 3, 4)));
    assert_eq!(
        reading.faults,
        vec![(
            ElementOptionFault::NotDrawn,
            "--source,x,5,--foo".to_string()
        )]
    );
}

#[test]
fn fields_without_a_name_are_unused() {
    let reading = read_options("5,6");
    assert_eq!(reading.clip, None);
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::NotDrawn, "5,6".to_string())]
    );
}
