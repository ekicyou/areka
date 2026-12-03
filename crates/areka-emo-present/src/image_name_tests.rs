use super::*;

fn digits(prefix: &str, name: &str, exts: &[&str]) -> Option<(String, usize)> {
    face_digits_of(prefix, name, exts)
}

#[test]
fn png_or_webp_ranks_by_extension_position() {
    let cases = [
        ("balloons0.png", Some(("0", 0))),
        ("balloons0.webp", Some(("0", 1))),
        ("BALLOONS0.WEBP", Some(("0", 1))),
        ("BalloonS12.Png", Some(("12", 0))),
        ("balloons007.webp", Some(("007", 1))),
    ];
    for (name, want) in cases {
        let want = want.map(|(d, i)| (d.to_string(), i));
        assert_eq!(digits("balloons", name, PNG_OR_WEBP), want, "{name}");
    }
}

#[test]
fn png_only_rejects_webp() {
    assert_eq!(digits("balloons", "balloons0.webp", PNG_ONLY), None);
    assert_eq!(
        digits("surface", "SURFACE3.PNG", PNG_ONLY),
        Some(("3".to_string(), 0))
    );
}

#[test]
fn names_outside_the_rule_are_not_faces() {
    for name in [
        "balloons0.apng",
        "balloons0.gif",
        "balloons0.avif",
        "balloons0.jxl",
        "balloons0.pna",
        "balloons+0.webp",
        "balloons0.png.webp",
        "balloons.webp",
        "balloons.png",
        "balloonc0.webp",
    ] {
        assert_eq!(digits("balloons", name, PNG_OR_WEBP), None, "{name}");
    }
}

#[test]
fn plain_rank_by_extension_position() {
    let cases = [
        ("arrow.png", Some(0)),
        ("ARROW.PNG", Some(0)),
        ("arrow.webp", Some(1)),
        ("Arrow.WebP", Some(1)),
    ];
    for (name, want) in cases {
        assert_eq!(plain_image_rank("arrow", name, PNG_OR_WEBP), want, "{name}");
    }
    assert_eq!(plain_image_rank("arrow", "arrow.webp", PNG_ONLY), None);
}

#[test]
fn plain_rank_rejects_other_names() {
    for name in [
        "arrow.apng",
        "arrow.gif",
        "arrow.avif",
        "arrow.jxl",
        "arrow.pna",
        "arrow0.webp",
        "arrow.png.webp",
        "arrows.webp",
        "arrow",
    ] {
        assert_eq!(plain_image_rank("arrow", name, PNG_OR_WEBP), None, "{name}");
    }
}
