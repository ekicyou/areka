//! element定義のオプションの並びの読みの檻。

use super::element_options::{ElementClip, read_options};
use super::model::{ElementOptionFault, ElementOptions};
use crate::shell::{ShellIssue, parse_all};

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

fn issue(heading: &str, element: u32, text: &str, fault: ElementOptionFault) -> ShellIssue {
    ShellIssue::ElementOption {
        heading: heading.into(),
        element,
        text: text.into(),
        fault,
    }
}

#[test]
fn faults_come_back_with_heading_element_and_text() {
    let read = parse_all(
        "surface0,1
{
element0,overlay,a.png,0,0
element3,overlay,a.png,0,0,--clipping,100,100,300
}
         surface.append5
{
element2,overlay,b.png,0,0,--alpha,128
}
",
    );
    assert_eq!(
        read.issues,
        vec![
            issue(
                "surface0,1",
                3,
                "--clipping,100,100,300",
                ElementOptionFault::ClipTooFew
            ),
            issue(
                "surface.append5",
                2,
                "--alpha,128",
                ElementOptionFault::NotDrawn
            ),
        ]
    );
    assert_eq!(read.shell.surfaces[0].elements.len(), 2);
    assert_eq!(read.shell.appends[0].elements.len(), 1);
}

#[test]
fn shell_without_options_has_no_issues() {
    let read = parse_all(
        "surface0
{
element0,overlay,a.png,0,0
element1,base,b.png,5,5
}
",
    );
    assert!(read.issues.is_empty(), "{:?}", read.issues);
}

#[test]
fn clipping_on_a_nested_surface_is_reported() {
    let read = parse_all(
        "surface0
{
element0,overlay,20,0,0,--clipping,1,2,3,4
element1,overlay,20.png,0,0,--clipping,1,2,3,4
element2,overlay,7,0,0
}
",
    );
    assert_eq!(
        read.issues,
        vec![issue(
            "surface0",
            0,
            "--clipping,1,2,3,4",
            ElementOptionFault::NestedSurface
        )]
    );
}

#[test]
fn empty_clipping_on_a_nested_surface_is_reported_only_as_nested() {
    let text = "--clipping,300,100,100,300,--alpha,128";
    let read = parse_all(&format!(
        "surface0\n{{\nelement0,overlay,20,0,0,{text}\n}}\n"
    ));
    assert_eq!(
        read.issues,
        vec![
            issue("surface0", 0, "--alpha,128", ElementOptionFault::NotDrawn),
            issue("surface0", 0, text, ElementOptionFault::NestedSurface),
        ]
    );
}

#[test]
fn element_option_issue_is_a_warning_naming_the_line() {
    let issue = issue(
        "surface0,1",
        3,
        "--clipping,100,100,300",
        ElementOptionFault::ClipTooFew,
    );
    assert_eq!(issue.severity(), tracing::Level::WARN);
    let message = issue.message_in("surfaces.txt");
    for part in [
        "surfaces.txt",
        "`surface0,1`",
        "element3",
        "`--clipping,100,100,300`",
    ] {
        assert!(message.contains(part), "{message}");
    }
}
