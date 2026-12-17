//! 動いている間に表示倍率を変えた席が、同じ値を覚えて起動した席と同じ窓の大きさとバルーンの相対の位置になる筋書き。

use std::fs;
use std::path::{Path, PathBuf};

use super::super::display_scaling_boot_test_support::{
    BootedSeat, Material, assert_same_looks, boot, write_png,
};

const ZOOM: u16 = 150;

/// 100% で起動して `ZOOM` へ変えた席と、`ZOOM` を覚えて起動した席を比べる。
fn check(case: &str, material: &Material, dpi: u16) {
    let mut changed = boot(material, 100, dpi);
    changed.change_zoom(ZOOM);
    let booted = boot(material, ZOOM, dpi);
    assert_same_looks(&changed, &booted, case);
}

#[test]
fn different_author_dpis_for_shell_and_balloon_match_booting() {
    for balloon_sync in [true, false] {
        let material = Material {
            shell_dpi: 96,
            balloon_dpi: 192,
            balloon_sync,
            ..Material::default()
        };
        check(&format!("sync={balloon_sync}"), &material, 96);
    }
}

#[test]
fn balloon_sync_off_matches_booting() {
    let material = Material {
        balloon_sync: false,
        ..Material::default()
    };
    check("sync=false", &material, 96);
}

#[test]
fn a_face_other_than_the_measured_one_matches_booting() {
    const FACE: (u32, u32) = (517, 733);
    for balloon_sync in [true, false] {
        let material = Material {
            balloon_sync,
            ..Material::default()
        };
        let mut changed = boot(&material, 100, 96);
        changed.show_char_face(0, FACE);
        changed.change_zoom(ZOOM);
        let mut booted = boot(&material, ZOOM, 96);
        booted.show_char_face(0, FACE);
        assert_same_looks(&changed, &booted, &format!("sync={balloon_sync}"));
    }
}

#[test]
fn a_keyword_position_matches_booting() {
    for balloon_sync in [true, false] {
        let material = Material {
            keyword: true,
            balloon_sync,
            ..Material::default()
        };
        check(&format!("sync={balloon_sync}"), &material, 96);
    }
}

#[test]
fn dpi_144_matches_booting() {
    for balloon_sync in [true, false] {
        let material = Material {
            balloon_sync,
            ..Material::default()
        };
        check(&format!("sync={balloon_sync}"), &material, 144);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("差し替え先のフォルダ");
    for entry in fs::read_dir(from).expect("差し替え元のフォルダ") {
        let path = entry.expect("フォルダの項目").path();
        if path.is_file() {
            fs::copy(&path, to.join(path.file_name().expect("名前"))).expect("写し");
        }
    }
}

const BIG_SHELL_FACE: (u32, u32) = (509, 761);
const BIG_BALLOON_FACE: (u32, u32) = (377, 251);

/// 起動した席のゴーストに、既定の面だけ大きさの違うシェル `big` を足す。
fn add_big_shell(seat: &BootedSeat) {
    let shell = seat.ghost_root.join("shell");
    let big = shell.join("big");
    copy_dir(&shell.join("master"), &big);
    write_png(&big.join("surface0.png"), BIG_SHELL_FACE);
}

/// 起動した席のバルーンの隣に、面 0 だけ大きさの違うバルーンを足す。
fn add_big_balloon(seat: &BootedSeat) -> PathBuf {
    let big = seat
        .balloon_root
        .parent()
        .expect("バルーンの親")
        .join("balloon-big");
    copy_dir(&seat.balloon_root, &big);
    write_png(&big.join("balloons0.png"), BIG_BALLOON_FACE);
    big
}

#[test]
fn after_swapping_to_a_shell_of_another_size_matches_booting_with_it() {
    for balloon_sync in [true, false] {
        let material = Material {
            keyword: true,
            balloon_sync,
            ..Material::default()
        };
        let mut changed = boot(&material, 100, 96);
        add_big_shell(&changed);
        changed.swap_shell("big");
        changed.change_zoom(ZOOM);
        let booted = boot(
            &Material {
                shell_face: Some(BIG_SHELL_FACE),
                ..material
            },
            ZOOM,
            96,
        );
        assert_same_looks(&changed, &booted, &format!("sync={balloon_sync}"));
    }
}

#[test]
fn after_swapping_to_a_balloon_of_another_size_matches_booting_with_it() {
    for balloon_sync in [true, false] {
        let material = Material {
            balloon_sync,
            ..Material::default()
        };
        let mut changed = boot(&material, 100, 96);
        let big = add_big_balloon(&changed);
        changed.swap_balloon(&big);
        changed.change_zoom(ZOOM);
        let booted = boot(
            &Material {
                balloon_face: Some(BIG_BALLOON_FACE),
                ..material
            },
            ZOOM,
            96,
        );
        assert_same_looks(&changed, &booted, &format!("sync={balloon_sync}"));
    }
}
