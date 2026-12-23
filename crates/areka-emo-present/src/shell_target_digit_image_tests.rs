//! 数字だけの欄の読み分けの檻: 番号のサーフェスが在ればサーフェス、無くて同じ名前の画像が在れば画像。
//! 自分だけを指す欄は、同じ名前の画像が在れば画像。

use areka_emo_atlas::SetId;
use areka_emo_compose::ElementKind;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::super::test_support::{decoder_with, describe, warn_lines, write_descript};
use super::super::{ShellTarget, load_shell_target};

/// `body` の surfaces.txt と、`images` と `broken`（復号できない）の画像だけが在るシェルを読む。
fn load(
    label: &str,
    body: &str,
    images: &[&str],
    broken: &[&str],
) -> (ShellTarget, Vec<CapturedEvent>) {
    let dir = TempPath::new(label);
    std::fs::write(dir.child("surfaces.txt"), format!("charset,UTF-8\n{body}")).expect("書ける");
    write_descript(dir.path());
    for name in images.iter().chain(broken) {
        std::fs::File::create(dir.child(name)).expect("画像の置き場所を作れる");
    }
    let dec = decoder_with(dir.path(), images);
    capture(|| load_shell_target(dir.path(), &dec).expect("シェルは読める"))
}

/// 面 `id` の element の（番号・置くもの・欄）。
fn elements(target: &ShellTarget, id: u32) -> Vec<(u32, ElementKind, String)> {
    let world = target.build_world();
    let surface = world.surface(id).expect("面が在る");
    surface
        .elements
        .iter()
        .map(|e| (e.layer, e.kind, e.path.as_str().to_string()))
        .collect()
}

const CHILD: &str = "surface200\n{\nelement0,overlay,part.png,0,0\n}\n";
const SURFACE_FIRST: &str =
    "shell: 数字だけの element定義を、同じ名前の画像が在ってもサーフェスとして読んだ";
const NO_SURFACE: &str = "shell: element定義が指したサーフェスが無いので置かない";
const CYCLE: &str = "shell: element定義の参照が循環するので、先祖へ戻る参照を置かない";

/// 画像が無ければサーフェスの番号（今までどおり）。
#[test]
fn digits_without_an_image_stay_a_surface_number() {
    let body = format!("surface0\n{{\nelement0,overlay,200,0,0\n}}\n{CHILD}");
    let (target, events) = load("digit-image-none", &body, &["part.png"], &[]);
    assert_eq!(
        elements(&target, 0),
        [(0, ElementKind::Surface(200), "200".to_string())]
    );
    assert_eq!(warn_lines(&events), Vec::<String>::new());
}

/// サーフェスが無く画像が在れば画像。`surface*`ブレスも `surface.append*`ブレスも同じで、番号の範囲も桁も問わない。
#[test]
fn digits_with_an_image_read_as_that_image_in_both_braces() {
    let body = concat!(
        "surface0\n{\nelement0,overlay,200,0,0\nelement1,overlay,4294967296,0,0\n}\n",
        "surface.append0\n{\nelement2,overlay,0300,5,6\n}\n",
    );
    let images = ["200.PNG", "4294967296.png", "0300.png"];
    let (target, events) = load("digit-image-found", body, &images, &[]);
    let want: Vec<_> = (0..)
        .zip(images)
        .map(|(i, f)| (i, ElementKind::Image, f.to_string()))
        .collect();
    assert_eq!(elements(&target, 0), want);
    for file in images {
        assert!(
            target.atlas().resolve(SetId(0), file).is_some(),
            "{file} を焼いていない"
        );
    }
    assert!(
        target.bake_errors().is_empty(),
        "{:?}",
        target.bake_errors()
    );
    assert_eq!(warn_lines(&events), Vec::<String>::new());
}

/// 画像の名前は綴りで比べる（`0200` は `200.png` に当たらず、サーフェス 200）。
#[test]
fn leading_zeros_are_part_of_the_image_name() {
    let body = format!("surface0\n{{\nelement0,overlay,0200,0,0\n}}\n{CHILD}");
    let (target, _) = load("digit-image-zeros", &body, &["part.png", "200.png"], &[]);
    assert_eq!(
        elements(&target, 0),
        [(0, ElementKind::Surface(200), "0200".to_string())]
    );
}

/// サーフェスを先に読んだことの `debug!` だけ。
fn surface_first_lines(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::DEBUG && e.message() == SURFACE_FIRST)
        .map(describe)
        .collect()
}

/// サーフェスと画像の在る・無いの 4 通り。両方が在ればサーフェスを置き、壊れた画像も読まず、
/// 何行書かれていても `debug!` 1 行だけを残す。
#[test]
fn surface_wins_over_the_image_and_is_reported_once() {
    let fields = concat!(
        "surface0\n{\nelement0,overlay,200,0,0\nelement1,overlay,200,9,9\n}\n",
        "surface.append0\n{\nelement2,overlay,200,5,5\n}\n",
    );
    let number = (ElementKind::Surface(200), "200");
    let image = (ElementKind::Image, "200.png");
    let both_line = format!("{SURFACE_FIRST}|files={{\"200.png\"}}");
    for (child, images, broken, want, missing, debug) in [
        (
            CHILD,
            &["part.png"][..],
            &["200.png"][..],
            number,
            0,
            vec![both_line],
        ),
        (CHILD, &["part.png"], &[], number, 0, vec![]),
        ("", &["200.png"], &[], image, 0, vec![]),
        ("", &[], &[], number, 3, vec![]),
    ] {
        let case = format!("child={child:?} images={images:?} broken={broken:?}");
        let body = format!("{fields}{child}");
        let (target, events) = load("digit-image-both", &body, images, broken);
        let want: Vec<_> = (0..3).map(|i| (i, want.0, want.1.to_string())).collect();
        assert_eq!(elements(&target, 0), want, "{case}");
        let warns = warn_lines(&events);
        assert_eq!(warns.len(), missing, "{case}: {warns:?}");
        for (i, line) in warns.iter().enumerate() {
            for part in [
                NO_SURFACE,
                "|surface=0",
                &format!("|element={i}"),
                "|target=\"200\"",
            ] {
                assert!(line.contains(part), "{case}: {part}: {line}");
            }
        }
        assert_eq!(surface_first_lines(&events), debug, "{case}");
        assert_eq!(target.bake_errors().len(), 0, "{case}");
        assert_eq!(
            target.atlas().resolve(SetId(0), "200.png").is_some(),
            want[0].1 == ElementKind::Image,
            "{case}"
        );
    }
}

/// 自分だけを指す欄（見出しの番号が除外を引いて 1 つだけで、欄の番号と同じ）は、両方が在っても画像。
#[test]
fn a_field_naming_only_its_own_surface_reads_as_the_image() {
    for (heading, field, own) in [
        ("surface200", "200", true),
        ("surface.append200", "200", true),
        ("surface200", "0200", true),
        ("surface200-200", "200", true),
        ("surface200,200", "200", true),
        ("surface200,201,!201", "200", true),
        ("surface200,!201,201", "200", true),
        ("surface199-201,!199,!201", "200", true),
        ("surface201-199,!0-199,!4294967295-201", "200", true),
        ("surface200,201", "200", false),
        ("surface.append0-999", "200", false),
    ] {
        let case = format!("{heading} の {field}");
        let image = format!("{field}.png");
        let child = if heading.contains("append") {
            CHILD
        } else {
            ""
        };
        let body = format!("{child}{heading}\n{{\nelement5,overlay,{field},0,0\n}}\n");
        let (target, events) = load("digit-image-own", &body, &["part.png", &image], &[]);
        let want = if own {
            (5, ElementKind::Image, image.clone())
        } else {
            (5, ElementKind::Surface(200), field.to_string())
        };
        assert_eq!(elements(&target, 200).last(), Some(&want), "{case}");
        assert_eq!(
            surface_first_lines(&events).len(),
            usize::from(!own),
            "{case}"
        );
        if own {
            // `surface200,200` は同じ element を 2 度足すので、入れ子と関わりのない `warn!` が別に出る。
            let mut nest = warn_lines(&events);
            nest.retain(|line| line.starts_with("shell: element定義"));
            assert_eq!(nest, Vec::<String>::new(), "{case}");
        }
    }
}

/// 番号が 1 つも残らない見出しの欄は、自分だけを指す欄ではない。
#[test]
fn a_heading_with_no_number_left_does_not_name_its_own_surface() {
    let body = format!("surface200,!200\n{{\nelement5,overlay,200,0,0\n}}\n{CHILD}");
    let (_, events) = load("digit-image-own-none", &body, &["part.png", "200.png"], &[]);
    assert_eq!(surface_first_lines(&events).len(), 1);
}

/// 画像として読んだ欄では切り抜きが効くので、「切り抜かずに置く」と知らせない。番号の欄では今までどおり知らせる。
#[test]
fn clipping_works_on_the_image_and_is_not_reported_as_ignored() {
    let body = "surface0\n{\nelement0,overlay,200,0,0,--clipping,0,0,1,1\n}\n";
    let (target, events) = load("digit-image-clip", body, &["200.png"], &[]);
    assert!(
        target.build_world().surface(0).expect("面 0").elements[0]
            .clip
            .is_some()
    );
    assert_eq!(warn_lines(&events), Vec::<String>::new());

    for images in [&["part.png"][..], &["part.png", "200.png"]] {
        let (_, events) = load(
            "digit-image-clip-number",
            &format!("{body}{CHILD}"),
            images,
            &[],
        );
        let lines = warn_lines(&events);
        assert_eq!(lines.len(), 1, "{images:?}: {lines:?}");
        assert!(
            lines[0].contains("切り抜かずに置く"),
            "{images:?}: {lines:?}"
        );
    }
}

/// 切り抜きの `warn!` だけ（追記の相手が無いシェルでは畳み込みも別の `warn!` を出す）。
fn clip_lines(events: &[CapturedEvent]) -> Vec<String> {
    let mut lines = warn_lines(events);
    lines.retain(|line| line.contains("のオプション"));
    lines
}

/// 画像の欄と子の欄が同じ番号・同じ綴りの切り抜きを別々のブレスに持てば、子の側だけを知らせる。
#[test]
fn only_the_child_brace_is_reported_when_two_braces_share_the_clipping() {
    for (image, child) in [
        ("surface0", "surface1"),
        ("surface0", "surface.append1"),
        ("surface.append0", "surface1"),
    ] {
        let image_brace = format!("{image}\n{{\nelement0,overlay,200,0,0,--clipping,0,0,1,1\n}}\n");
        let child_brace = format!("{child}\n{{\nelement0,overlay,300,0,0,--clipping,0,0,1,1\n}}\n");
        let rest = "surface300\n{\nelement0,overlay,part.png,0,0\n}\n";
        for body in [
            format!("{image_brace}{child_brace}{rest}"),
            format!("{child_brace}{image_brace}{rest}"),
        ] {
            let (_, events) = load(
                "digit-image-clip-braces",
                &body,
                &["200.png", "part.png"],
                &[],
            );
            let lines = clip_lines(&events);
            assert_eq!(lines.len(), 1, "{body}: {lines:?}");
            assert!(
                lines[0].contains(&format!("`{child}`")) && lines[0].contains("切り抜かずに置く"),
                "{body}: {lines:?}"
            );
        }
    }
}

/// 空の切り抜きは、拡張子まで書いた欄と同じく描かず、同じ文言で知らせる。
#[test]
fn empty_clipping_on_the_image_is_reported_like_the_full_file_name() {
    for clip in ["0,0,0,1", "0,0,1,0", "2,2,1,1"] {
        let [digits, full] = ["200", "200.png"].map(|path| {
            let body = format!("surface0\n{{\nelement0,overlay,{path},0,0,--clipping,{clip}\n}}\n");
            let (_, events) = load("digit-image-clip-empty", &body, &["200.png"], &[]);
            warn_lines(&events)
        });
        assert_eq!(digits, full, "{clip}");
        assert_eq!(digits.len(), 1, "{digits:?}");
        assert!(digits[0].contains("描かない"), "{digits:?}");
    }
}

/// u32 を超える数は、同じ名前の画像が無ければ指した先の無い欄。
#[test]
fn digits_beyond_u32_without_an_image_are_a_missing_surface() {
    let body = "surface0\n{\nelement0,overlay,4294967296,0,0\n}\n";
    let (_, events) = load("digit-image-beyond", body, &[], &[]);
    let lines = warn_lines(&events);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains(NO_SURFACE) && lines[0].contains("|target=\"4294967296\""),
        "{lines:?}"
    );
}

/// `200.png` と書いた欄は、サーフェス 200 が在っても画像。
#[test]
fn a_field_with_the_extension_is_always_the_image() {
    let body = format!("surface0\n{{\nelement0,overlay,200.png,0,0\n}}\n{CHILD}");
    let (target, events) = load("digit-image-ext", &body, &["part.png", "200.png"], &[]);
    assert_eq!(
        elements(&target, 0),
        [(0, ElementKind::Image, "200.png".to_string())]
    );
    assert_eq!(warn_lines(&events), Vec::<String>::new());
    assert_eq!(surface_first_lines(&events), Vec::<String>::new());
}

/// サーフェスが在ると数える形（列挙・範囲・後ろのブレス・`surface200.png` だけ・先頭の 0）と、
/// 数えない形（除外した番号・`surface.append*` だけの番号）。
#[test]
fn which_numbers_count_as_an_existing_surface() {
    const PART: &str = "{\nelement0,overlay,part.png,0,0\n}\n";
    for (field, definition, extra, surface) in [
        ("200", format!("surface100,200\n{PART}"), None, true),
        ("200", format!("surface199-201\n{PART}"), None, true),
        ("200", CHILD.to_string(), None, true),
        ("200", String::new(), Some("surface200.png"), true),
        ("0200", CHILD.to_string(), None, true),
        ("200", format!("surface199-201,!200\n{PART}"), None, false),
        ("200", format!("surface.append200\n{PART}"), None, false),
    ] {
        let case = format!("{field} {definition:?} {extra:?}");
        let image = format!("{field}.png");
        let mut images = vec!["part.png", image.as_str()];
        images.extend(extra);
        let body = format!("surface0\n{{\nelement0,overlay,{field},0,0\n}}\n{definition}");
        let (target, events) = load("digit-image-count", &body, &images, &[]);
        let want = if surface {
            (0, ElementKind::Surface(200), field.to_string())
        } else {
            (0, ElementKind::Image, image.clone())
        };
        assert_eq!(elements(&target, 0), [want], "{case}");
        let mut missing = warn_lines(&events);
        missing.retain(|line| line.starts_with(NO_SURFACE));
        assert_eq!(missing, Vec::<String>::new(), "{case}");
        assert_eq!(
            surface_first_lines(&events).len(),
            usize::from(surface),
            "{case}"
        );
    }
}

/// サーフェスを先に読んで参照が循環しても、同じ名前の画像へは逃げず、循環を知らせる。
#[test]
fn a_cycle_is_reported_and_the_images_are_not_used() {
    for body in [
        "surface200\n{\nelement0,overlay,201,0,0\n}\nsurface201\n{\nelement0,overlay,200,0,0\n}\n",
        "surface200,201\n{\nelement0,overlay,200,0,0\n}\n",
    ] {
        let images = ["200.png", "201.png"];
        let (target, events) = load("digit-image-cycle", body, &images, &[]);
        for id in [200, 201] {
            let kinds: Vec<_> = elements(&target, id).into_iter().map(|e| e.1).collect();
            assert!(
                matches!(kinds[..], [ElementKind::Surface(_)]),
                "{body}: {kinds:?}"
            );
        }
        let lines = warn_lines(&events);
        assert!(!lines.is_empty(), "{body}");
        assert!(
            lines.iter().all(|line| line.starts_with(CYCLE)),
            "{body}: {lines:?}"
        );
        for image in images {
            assert!(
                target.atlas().resolve(SetId(0), image).is_none(),
                "{body}: {image} を焼いた"
            );
        }
    }
}
