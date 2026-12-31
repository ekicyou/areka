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
    assert_eq!(options.alpha(), Some(128));
    assert_eq!(options.as_str(), text);
}

#[test]
fn empty_text_has_no_clip_and_no_faults() {
    let reading = read_options("");
    assert_eq!(reading.clip, None);
    assert!(reading.faults.is_empty());
    assert_eq!(ElementOptions::new(String::new()).clipping(), None);
    assert_eq!(ElementOptions::new(String::new()).alpha(), None);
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
    assert_eq!(reading.alpha, Some(128));
    assert!(reading.faults.is_empty());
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
    assert_eq!(reading.alpha, Some(128));
    assert_eq!(
        reading.faults,
        vec![(ElementOptionFault::ClipTooFew, text.to_string())]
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

/// 書き方ごとの、読めた不透明度と使わない欄の原文（`""` は記録なし）。
fn assert_alpha(cases: &[(&str, Option<u8>, &str)]) {
    for &(text, alpha, unused) in cases {
        let reading = read_options(text);
        assert_eq!(reading.alpha, alpha, "{text}");
        let expected: Vec<_> = (!unused.is_empty())
            .then(|| (ElementOptionFault::NotDrawn, unused.to_string()))
            .into_iter()
            .collect();
        assert_eq!(reading.faults, expected, "{text}");
    }
}

#[test]
fn alpha_reads_only_the_leading_integer_within_a_byte() {
    assert_alpha(&[
        ("--alpha,0", Some(0), ""),
        ("--alpha,255", Some(255), ""),
        ("--Alpha,128", Some(128), ""),
        ("--alpha,+7", Some(7), ""),
        ("--alpha,128.7", Some(128), ""),
        ("--alpha,50%", Some(50), ""),
        ("--alpha,12あ", Some(12), ""),
        ("--alpha,256", None, "--alpha,256"),
        ("--alpha,-1", None, "--alpha,-1"),
        ("--alpha,abc", None, "--alpha,abc"),
        ("--alpha,-", None, "--alpha,-"),
        ("--alpha,+-5", None, "--alpha,+-5"),
        ("--alpha,", None, "--alpha,"),
        ("--alpha", None, "--alpha"),
        (
            "--alpha,99999999999999999999",
            None,
            "--alpha,99999999999999999999",
        ),
    ]);
}

#[test]
fn last_readable_alpha_wins_and_the_rest_is_unused() {
    assert_alpha(&[
        ("--alpha,1,--alpha,2", Some(2), "--alpha,1"),
        (
            "--alpha,1,--alpha,2,--alpha,3",
            Some(3),
            "--alpha,1,--alpha,2",
        ),
        ("--alpha,1,--alpha,abc", Some(1), "--alpha,abc"),
        ("--alpha,1,--alpha", Some(1), "--alpha"),
        ("--alpha,--alpha,2", Some(2), "--alpha"),
    ]);
}

#[test]
fn unused_fields_around_alpha_keep_the_written_order() {
    assert_alpha(&[
        (
            "--source,x,--alpha,1,9,--foo,--alpha,2,8",
            Some(2),
            "--source,x,--alpha,1,9,--foo,8",
        ),
        ("--alpha,--foo,3", None, "--alpha,--foo,3"),
    ]);
}

#[test]
fn clipping_and_alpha_are_read_in_either_order() {
    for text in [
        "--clipping,1,2,3,4,--alpha,128",
        "--alpha,128,--clipping,1,2,3,4",
    ] {
        let reading = read_options(text);
        assert_eq!(reading.clip, Some(clip(1, 2, 3, 4)), "{text}");
        assert_eq!(reading.alpha, Some(128), "{text}");
        assert!(reading.faults.is_empty(), "{text}");
    }
}

#[test]
fn keyframe_options_are_used_and_canonical_ones_read_in_any_order() {
    for text in [
        "--keyframe,A,--alpha,128,--delay,1s,--clipping,1,2,3,4,--scaling,20,30",
        "--clipping,1,2,3,4,--name,a,--scaling,20,30,--transform-origin,0,0,--alpha,128",
    ] {
        let reading = read_options(text);
        assert_eq!(reading.clip, Some(clip(1, 2, 3, 4)), "{text}");
        assert_eq!(reading.alpha, Some(128), "{text}");
        assert_eq!(
            ElementOptions::new(text.to_string()).scaled_size((10, 10)),
            Some(((20, 30), (false, false))),
            "{text}"
        );
        assert_eq!(reading.faults, [], "{text}");
    }
}

#[test]
fn unused_fields_beside_keyframe_options_stay_reported() {
    for (text, unused) in [
        ("--alpha,50,--foo,--time,5", "--foo,--time,5"),
        (
            "7,--easing,linear,--keyframe,A,--foo,x,--alpha,300,--time,5",
            "7,--easing,linear,--foo,x,--alpha,300",
        ),
    ] {
        assert_eq!(
            read_options(text).faults,
            [(ElementOptionFault::NotDrawn, unused.to_string())],
            "{text}"
        );
    }
}

#[test]
fn only_the_line_with_unused_alpha_is_reported() {
    let read = parse_all(
        "surface0
{
element0,overlay,a.png,0,0,--alpha,128
element1,overlay,a.png,0,0,--alpha,abc,--alpha,64,--alpha,300
}
",
    );
    assert_eq!(
        read.issues,
        vec![issue(
            "surface0",
            1,
            "--alpha,abc,--alpha,300",
            ElementOptionFault::NotDrawn
        )]
    );
}

/// 描く大きさと、（左右, 上下）に裏返すか。
type Scaled = Option<((u32, u32), (bool, bool))>;

const KEPT: (bool, bool) = (false, false);

/// 元の大きさごとの、`--scaling` の後ろの書き方と答え。`None` は読めない＝全部が使わない欄に残る。
fn assert_scaling(original: (u32, u32), cases: &[(&str, Scaled)]) {
    for &(values, expected) in cases {
        let text = format!("--scaling{values}");
        let options = ElementOptions::new(text.clone());
        assert_eq!(options.scaled_size(original), expected, "{text}");
        let faults = if expected.is_some() {
            vec![]
        } else {
            vec![(ElementOptionFault::NotDrawn, text.clone())]
        };
        assert_eq!(read_options(&text).faults, faults, "{text}");
    }
}

#[test]
fn width_and_height_take_pixels_or_percent_per_axis() {
    assert_scaling(
        (300, 200),
        &[
            (",150,80", Some(((150, 80), KEPT))),
            (",150px,80PX", Some(((150, 80), KEPT))),
            (",+150,80", Some(((150, 80), KEPT))),
            (",50%,200%", Some(((150, 400), KEPT))),
            (",50%,80", Some(((150, 80), KEPT))),
            (",80,50%", Some(((80, 100), KEPT))),
            (",100%,100%", Some(((300, 200), KEPT))),
            (",150.5,100", Some(((150, 100), KEPT))),
            (",12abc,20", Some(((12, 20), KEPT))),
            (",1.9,1.9", Some(((1, 1), KEPT))),
            (",33.9%,33.9%", Some(((99, 66), KEPT))),
        ],
    );
    assert_scaling(
        (5, 5),
        &[
            (",50%,50%", Some(((2, 2), KEPT))),
            (",70%,70%", Some(((3, 3), KEPT))),
            (",90%,90%", Some(((4, 4), KEPT))),
            (",10%,10%", Some(((1, 1), KEPT))),
        ],
    );
}

#[test]
fn zero_axis_follows_the_other_in_proportion() {
    assert_scaling(
        (300, 200),
        &[
            (",150,0", Some(((150, 100), KEPT))),
            (",50%,0", Some(((150, 100), KEPT))),
            (",0,50%", Some(((150, 100), KEPT))),
            (",0%,100", Some(((150, 100), KEPT))),
            (",50.9%,0", Some(((150, 100), KEPT))),
            (",0.9,50", Some(((75, 50), KEPT))),
            (",100,0", Some(((100, 66), KEPT))),
            (",101,0", Some(((101, 67), KEPT))),
            (",1,0", Some(((1, 1), KEPT))),
        ],
    );
}

#[test]
fn negative_axis_is_flipped_and_keeps_the_size() {
    assert_scaling(
        (300, 200),
        &[
            (",-100%,100%", Some(((300, 200), (true, false)))),
            (",100%,-100%", Some(((300, 200), (false, true)))),
            (",-150,-80", Some(((150, 80), (true, true)))),
            (",-150,0", Some(((150, 100), (true, false)))),
            (",0,-100", Some(((150, 100), (false, true)))),
        ],
    );
}

#[test]
fn both_axes_stay_within_1_and_4096() {
    assert_scaling(
        (300, 200),
        &[
            (",5000,100", Some(((4096, 100), KEPT))),
            (",4096,4097", Some(((4096, 4096), KEPT))),
            (",5000,0", Some(((4096, 2730), KEPT))),
            (",2000%,2000%", Some(((4096, 4000), KEPT))),
            (",0,5000", Some(((4096, 4096), KEPT))),
            (
                ",99999999999999999999%,-99999999999999999999%",
                Some(((4096, 4096), (false, true))),
            ),
            (",5000,short", Some(((4096, 4096), KEPT))),
        ],
    );
    assert_scaling(
        (5000, 10),
        &[
            (",1,long", Some(((1, 1), KEPT))),
            (",300,longmin", Some(((4096, 10), KEPT))),
            (",5000,longmax", Some(((4096, 8), KEPT))),
        ],
    );
}

#[test]
fn base_side_sets_the_longer_or_shorter_side() {
    assert_scaling(
        (300, 200),
        &[
            (",200,long", Some(((200, 133), KEPT))),
            (",101,short", Some(((151, 101), KEPT))),
            (",200.9px,LONG", Some(((200, 133), KEPT))),
        ],
    );
    assert_scaling(
        (200, 300),
        &[
            (",150,long", Some(((100, 150), KEPT))),
            (",100,short", Some(((100, 150), KEPT))),
        ],
    );
    assert_scaling((400, 400), &[(",300,long", Some(((300, 300), KEPT)))]);
}

#[test]
fn max_only_shrinks_and_min_only_enlarges() {
    let same = Some(((400, 300), KEPT));
    assert_scaling(
        (400, 300),
        &[
            (",300,long", Some(((300, 225), KEPT))),
            (",300,longmax", Some(((300, 225), KEPT))),
            (",300,max", Some(((300, 225), KEPT))),
            (",150,ShortMax", Some(((200, 150), KEPT))),
            (",500,max", same),
            (",400,longmax", same),
            (",300,shortmax", same),
            (",800,longmin", Some(((800, 600), KEPT))),
            (",800,min", Some(((800, 600), KEPT))),
            (",600,shortmin", Some(((800, 600), KEPT))),
            (",300,longmin", same),
            (",300,min", same),
            (",300,shortmin", same),
        ],
    );
}

#[test]
fn negative_base_side_flips_both_axes_even_at_the_original_size() {
    let both = (true, true);
    assert_scaling(
        (400, 300),
        &[
            (",-300,long", Some(((300, 225), both))),
            (",-300,longmin", Some(((400, 300), both))),
            (",-500,longmax", Some(((400, 300), both))),
        ],
    );
}

#[test]
fn unreadable_scaling_means_not_written() {
    assert_scaling(
        (300, 200),
        &[
            ("", None),
            (",150", None),
            (",0,0", None),
            (",0%,0", None),
            (",abc,100", None),
            (",50%,abc", None),
            (",0,abc", None),
            (",%,100", None),
            (",,", None),
            (",0,long", None),
            (",0.9,long", None),
            (",300%,long", None),
            (",abc,long", None),
            (",long,300", None),
            (",300,foo", None),
        ],
    );
}

#[test]
fn image_without_an_area_has_no_scaled_size() {
    for values in ["200,0", "50%,50%", "200,long"] {
        let options = ElementOptions::new(format!("--scaling,{values}"));
        assert_eq!(options.scaled_size((0, 200)), None, "{values}");
        assert_eq!(options.scaled_size((300, 0)), None, "{values}");
    }
    let none = ElementOptions::new("--alpha,1".to_string());
    assert_eq!(none.scaled_size((300, 200)), None);
}

#[test]
fn last_readable_scaling_wins_and_the_rest_is_unused() {
    for (text, size, unused) in [
        (
            "--scaling,50%,50%,--scaling,200,200",
            (200, 200),
            "--scaling,50%,50%",
        ),
        (
            "--scaling,50%,50%,--scaling,200",
            (150, 100),
            "--scaling,200",
        ),
        (
            "--scaling,50%,50%,--scaling,abc,abc",
            (150, 100),
            "--scaling,abc,abc",
        ),
        (
            "--source,x,--scaling,9,9,7,--scaling,1,--Scaling,200,LONG,8",
            (200, 133),
            "--source,x,--scaling,9,9,7,--scaling,1,8",
        ),
    ] {
        let options = ElementOptions::new(text.to_string());
        assert_eq!(
            options.scaled_size((300, 200)),
            Some((size, KEPT)),
            "{text}"
        );
        assert_eq!(
            read_options(text).faults,
            vec![(ElementOptionFault::NotDrawn, unused.to_string())],
            "{text}"
        );
    }
}

#[test]
fn three_options_are_read_in_any_order() {
    let [c, s, a] = ["--clipping,1,2,3,4", "--scaling,-50%,0", "--alpha,128"];
    for parts in [
        [c, s, a],
        [c, a, s],
        [s, c, a],
        [s, a, c],
        [a, c, s],
        [a, s, c],
    ] {
        let text = parts.join(",");
        let options = ElementOptions::new(text.clone());
        assert_eq!(options.clipping(), Some(clip(1, 2, 3, 4)), "{text}");
        assert_eq!(options.alpha(), Some(128), "{text}");
        assert_eq!(
            options.scaled_size((300, 200)),
            Some(((150, 100), (true, false))),
            "{text}"
        );
        assert!(read_options(&text).faults.is_empty(), "{text}");
    }
}

#[test]
fn only_the_line_with_unused_scaling_is_reported() {
    let read = parse_all(
        "surface0
{
element0,overlay,a.png,0,0,--scaling,50%,0
element1,overlay,a.png,0,0,--scaling,abc,1,--alpha,64,--scaling,2
}
",
    );
    assert_eq!(
        read.issues,
        vec![issue(
            "surface0",
            1,
            "--scaling,abc,1,--scaling,2",
            ElementOptionFault::NotDrawn
        )]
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
element2,overlay,b.png,0,0,--alpha,256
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
                "--alpha,256",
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
    let text = "--clipping,300,100,100,300,--source,x";
    let read = parse_all(&format!(
        "surface0\n{{\nelement0,overlay,20,0,0,{text}\n}}\n"
    ));
    assert_eq!(
        read.issues,
        vec![
            issue("surface0", 0, "--source,x", ElementOptionFault::NotDrawn),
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
