//! 出し直しの走りの、画面に触れない読みの決定論テスト。

use super::*;

const RETURNED: &str = r#"INFO event="tray_icon_shown" seat=1 ghost="emo2" uid=2 picture="ghost" size=32 why="shell_restarted" attempts=1"#;

#[test]
fn only_the_last_reapply_of_the_icon_decides_its_picture() {
    let returned = RETURNED.to_owned();
    let standard = RETURNED
        .replace("\"ghost\"", "\"standard\"")
        .replace("shell_restarted", "setting_change");
    let other = standard.replace("uid=2", "uid=3");
    assert!(reapplied_as(&[returned.clone(), other], 2, "ghost"));
    let lines = [returned, standard];
    assert!(reapplied_as(&lines, 2, "standard"));
    assert!(!reapplied_as(&lines, 2, "ghost"));
    let changed = RETURNED.replace("shell_restarted", "changed");
    assert!(!reapplied_as(&[changed], 2, "ghost"));
    assert!(!reapplied_as(&[], 2, "standard"));
}

/// 灰色の升の中央に、本体の標準のアイコンの絵を置いた写し。
fn standard_cell(side: u32) -> RgbImage {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("icon/tray-{side}.png"));
    let icon = image::open(&path).unwrap().to_rgba8();
    assert_eq!(icon.dimensions(), (side, side));
    let mut cell = RgbImage::from_pixel(side + 56, side + 56, image::Rgb([40; 3]));
    for (x, y, p) in icon.enumerate_pixels().filter(|(_, _, p)| p.0[3] == 255) {
        cell.put_pixel(x + 28, y + 28, image::Rgb([p.0[0], p.0[1], p.0[2]]));
    }
    cell
}

#[test]
fn the_standard_icon_is_told_from_the_replaced_and_the_ghosts_own_pictures() {
    for side in [16, 20, 24, 32, 40, 48] {
        assert_eq!(standard_fault(&standard_cell(side), side), None, "{side}");
    }
    for color in [GREEN, YELLOW] {
        let solid = RgbImage::from_pixel(32, 32, image::Rgb(color));
        assert!(standard_fault(&solid, 32).is_some());
        let mut mixed = standard_cell(32);
        mixed.put_pixel(0, 0, image::Rgb(color));
        assert!(standard_fault(&mixed, 32).is_some());
    }
    let empty = RgbImage::from_pixel(88, 88, image::Rgb([40; 3]));
    assert!(standard_fault(&empty, 32).is_some());
}
