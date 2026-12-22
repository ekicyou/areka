//! お座り位置（`point.osuwaripos`）の番号への配り・追記・後勝ち。

use areka_parsers::shell::{OsuwariPoint, parse};

use crate::log_capture::capture_logs;
use crate::world::EmoWorld;

fn build(text: &str) -> (EmoWorld, String) {
    let mut built = None;
    let logs = capture_logs(|| built = Some(EmoWorld::build(&parse(text))));
    (built.expect("build"), logs)
}

fn at(x: Option<i32>, y: Option<i32>) -> Option<OsuwariPoint> {
    Some(OsuwariPoint { x, y })
}

/// 範囲と除外の見出しは番号ごとに配り、書いていない面には点が無い。
#[test]
fn range_header_distributes_to_each_number() {
    let (world, logs) = build(
        "surface1-3,!2\n{\npoint.osuwaripos.x,10\npoint.osuwaripos.y,20\n}\n\
         surface2\n{\nelement0,overlay,a.png,0,0\n}\n",
    );
    assert_eq!(world.osuwari_point(1), at(Some(10), Some(20)));
    assert_eq!(world.osuwari_point(2), None);
    assert_eq!(world.osuwari_point(3), at(Some(10), Some(20)));
    assert!(!logs.contains("未知の DefRef"), "{logs}");
}

/// 別のブレス（追記を含む）は軸ごとに重なり、同じ軸は後の値が勝つ。
#[test]
fn later_braces_override_per_axis() {
    let (world, logs) = build(
        "surface5\n{\npoint.osuwaripos.x,1\n}\n\
         surface5,6\n{\npoint.osuwaripos.y,2\n}\n\
         surface.append5\n{\npoint.osuwaripos.x,3\n}\n",
    );
    assert_eq!(world.osuwari_point(5), at(Some(3), Some(2)));
    assert_eq!(world.osuwari_point(6), at(None, Some(2)));
    assert!(!logs.contains("未知の DefRef"), "{logs}");
}

/// 追記の時点で無い番号には配らず、後で定義されても遡らない。記録は追記の 1 行だけ。
#[test]
fn append_skips_numbers_that_do_not_exist_yet() {
    let (world, logs) = build(
        "surface1\n{\n}\n\
         surface.append1,9\n{\npoint.osuwaripos.x,7\n}\n\
         surface9\n{\n}\n",
    );
    assert_eq!(world.osuwari_point(1), at(Some(7), None));
    assert_eq!(world.osuwari_point(9), None);
    let warns: Vec<&str> = logs.lines().filter(|l| l.contains("level=WARN")).collect();
    assert_eq!(warns.len(), 1, "{logs}");
    assert!(warns[0].contains("id=9"), "{logs}");
}

/// ファイル名だけで置かれた絵の番号も、追記の時点で在る番号に数える。
#[test]
fn append_reaches_image_only_surface() {
    let images = [(4, "surface4.png".to_string())].into();
    let shell = parse("surface.append4\n{\npoint.osuwaripos.y,8\n}\n");
    let world = EmoWorld::build_with_images(&shell, &images);
    assert_eq!(world.osuwari_point(4), at(None, Some(8)));
}
