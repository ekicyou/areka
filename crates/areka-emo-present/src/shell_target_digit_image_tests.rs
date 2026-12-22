//! 数字だけの欄の読み分けの檻: 同じ名前の画像が在れば画像、無ければサーフェスの番号。

use areka_emo_atlas::SetId;
use areka_emo_compose::ElementKind;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::super::test_support::{decoder_with, warn_lines, write_descript};
use super::super::{ShellTarget, load_shell_target};

/// `body` の surfaces.txt と `images` の画像だけが在るシェルを読む。
fn load(label: &str, body: &str, images: &[&str]) -> (ShellTarget, Vec<CapturedEvent>) {
    let dir = TempPath::new(label);
    std::fs::write(dir.child("surfaces.txt"), format!("charset,UTF-8\n{body}")).expect("書ける");
    write_descript(dir.path());
    for name in images {
        std::fs::File::create(dir.child(name)).expect("画像の置き場所を作れる");
    }
    let dec = decoder_with(dir.path(), images);
    capture(|| load_shell_target(dir.path(), &dec).expect("シェルは読める"))
}

/// 面 0 の element の（番号・置くもの・欄）。
fn elements(target: &ShellTarget) -> Vec<(u32, ElementKind, String)> {
    let world = target.build_world();
    let surface = world.surface(0).expect("面 0");
    surface
        .elements
        .iter()
        .map(|e| (e.layer, e.kind, e.path.as_str().to_string()))
        .collect()
}

const CHILD: &str = "surface200\n{\nelement0,overlay,part.png,0,0\n}\n";
const SHADOWED: &str =
    "shell: 数字だけの element定義を、同じ番号のサーフェスでなく同じ名前の画像として読んだ";

/// 画像が無ければサーフェスの番号（今までどおり）。
#[test]
fn digits_without_an_image_stay_a_surface_number() {
    let body = format!("surface0\n{{\nelement0,overlay,200,0,0\n}}\n{CHILD}");
    let (target, events) = load("digit-image-none", &body, &["part.png"]);
    assert_eq!(
        elements(&target),
        [(0, ElementKind::Surface(200), "200".to_string())]
    );
    assert_eq!(warn_lines(&events), Vec::<String>::new());
}

/// 画像が在れば画像。`surface*`ブレスも `surface.append*`ブレスも同じで、番号の範囲も桁も問わない。
#[test]
fn digits_with_an_image_read_as_that_image_in_both_braces() {
    let body = concat!(
        "surface0\n{\nelement0,overlay,200,0,0\nelement1,overlay,4294967296,0,0\n}\n",
        "surface.append0\n{\nelement2,overlay,0300,5,6\n}\n",
    );
    let images = ["200.PNG", "4294967296.png", "0300.png"];
    let (target, events) = load("digit-image-found", body, &images);
    let want: Vec<_> = (0..)
        .zip(images)
        .map(|(i, f)| (i, ElementKind::Image, f.to_string()))
        .collect();
    assert_eq!(elements(&target), want);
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
    let (target, _) = load("digit-image-zeros", &body, &["part.png", "200.png"]);
    assert_eq!(
        elements(&target),
        [(0, ElementKind::Surface(200), "0200".to_string())]
    );
}

/// 画像とサーフェスの両方が在れば画像を使い、何行書かれていても 1 行だけ知らせる。
#[test]
fn image_wins_over_the_surface_and_is_reported_once() {
    let body =
        format!("surface0\n{{\nelement0,overlay,200,0,0\nelement1,overlay,200,9,9\n}}\n{CHILD}");
    let (target, events) = load("digit-image-both", &body, &["part.png", "200.png"]);
    assert!(elements(&target).iter().all(|e| e.1 == ElementKind::Image));
    assert_eq!(
        warn_lines(&events),
        [format!("{SHADOWED}|files={{\"200.png\"}}")]
    );
}

/// 画像として読んだ欄では切り抜きが効くので、「切り抜かずに置く」と知らせない。番号の欄では今までどおり知らせる。
#[test]
fn clipping_works_on_the_image_and_is_not_reported_as_ignored() {
    let body = "surface0\n{\nelement0,overlay,200,0,0,--clipping,0,0,1,1\n}\n";
    let (target, events) = load("digit-image-clip", body, &["200.png"]);
    assert!(
        target.build_world().surface(0).expect("面 0").elements[0]
            .clip
            .is_some()
    );
    assert_eq!(warn_lines(&events), Vec::<String>::new());

    let (_, events) = load(
        "digit-image-clip-number",
        &format!("{body}{CHILD}"),
        &["part.png"],
    );
    let lines = warn_lines(&events);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("切り抜かずに置く"), "{lines:?}");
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
            let (_, events) = load("digit-image-clip-braces", &body, &["200.png", "part.png"]);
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
            let (_, events) = load("digit-image-clip-empty", &body, &["200.png"]);
            warn_lines(&events)
        });
        assert_eq!(digits, full, "{clip}");
        assert_eq!(digits.len(), 1, "{digits:?}");
        assert!(digits[0].contains("描かない"), "{digits:?}");
    }
}
