//! `reactor::icon_image` の決定論テスト。検体は作業木の `target\` の下に作る。

use std::path::{Path, PathBuf};

use areka_emo_atlas::DecodedImage;
use temp_path_kit::TempPath;

use super::*;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use crate::file_tree_test_support::junction;

/// `tmp\ghost` をゴーストのフォルダに、その `ghost\master` を作って返す。
fn ghost(label: &str) -> (TempPath, PathBuf, PathBuf) {
    let tmp = TempPath::under_target(label);
    let root = tmp.child("ghost");
    let master = root.join("ghost").join("master");
    std::fs::create_dir_all(&master).unwrap();
    (tmp, root, master)
}

fn put(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"x").unwrap();
    path.to_path_buf()
}

#[test]
fn master_is_searched_before_the_ghost_folder() {
    let (_tmp, root, master) = ghost("icon-image-order");
    let in_master = put(&master.join("icon.png"));
    put(&root.join("icon.png"));
    assert_eq!(resolve(&root, "icon.png"), Ok(in_master));
}

#[test]
fn the_ghost_folder_is_searched_when_master_has_none() {
    let (_tmp, root, _master) = ghost("icon-image-root");
    let in_root = put(&root.join("shell").join("icon.png"));
    assert_eq!(resolve(&root, r"shell\icon.png"), Ok(in_root));
}

#[test]
fn absent_file_reports_the_last_place_looked() {
    let (_tmp, root, _master) = ghost("icon-image-absent");
    assert_eq!(
        resolve(&root, "icon.png"),
        Err(IconUnusable::NotFound {
            last_tried: root.join("icon.png")
        })
    );
}

#[test]
fn empty_name_is_not_found() {
    let (_tmp, root, _master) = ghost("icon-image-empty");
    assert!(matches!(
        resolve(&root, ""),
        Err(IconUnusable::NotFound { .. })
    ));
}

#[test]
fn dot_dot_leaving_the_ghost_is_refused() {
    let (tmp, root, master) = ghost("icon-image-dotdot");
    put(&tmp.child("outside.png"));
    assert_eq!(
        resolve(&root, r"..\..\..\outside.png"),
        Err(IconUnusable::OutsideGhost {
            path: master.join(r"..\..\..\outside.png")
        })
    );
}

#[test]
fn dot_dot_staying_inside_the_ghost_is_kept_as_written() {
    let (_tmp, root, master) = ghost("icon-image-dotdot-inside");
    put(&root.join("shell").join("icon.png"));
    let written = r"..\..\shell\icon.png";
    assert_eq!(resolve(&root, written), Ok(master.join(written)));
}

#[test]
fn absolute_path_outside_the_ghost_is_refused() {
    let (tmp, root, _master) = ghost("icon-image-absolute");
    let outside = put(&tmp.child("outside.png"));
    assert_eq!(
        resolve(&root, outside.to_str().unwrap()),
        Err(IconUnusable::OutsideGhost { path: outside })
    );
}

#[test]
fn link_pointing_outside_the_ghost_is_refused() {
    let (tmp, root, master) = ghost("icon-image-link");
    put(&tmp.child("outside").join("icon.png"));
    junction(&master.join("linked"), &tmp.child("outside"));
    assert_eq!(
        resolve(&root, r"linked\icon.png"),
        Err(IconUnusable::OutsideGhost {
            path: master.join(r"linked\icon.png")
        })
    );
}

#[test]
fn folder_is_unreadable() {
    let (_tmp, root, master) = ghost("icon-image-folder");
    std::fs::create_dir_all(master.join("icons")).unwrap();
    assert!(matches!(
        resolve(&root, "icons"),
        Err(IconUnusable::Unreadable { path, .. }) if path == master.join("icons")
    ));
}

#[test]
fn verbatim_path_in_descript_is_judged_by_the_fence() {
    let (tmp, root, _master) = ghost("icon-image-verbatim");
    put(&root.join("icon.png"));
    put(&tmp.child("outside.png"));
    let verbatim = root.canonicalize().unwrap();
    let inside = verbatim.join("icon.png");
    let outside = verbatim.parent().unwrap().join("outside.png");
    let absent = verbatim.join("absent.png");
    assert!(inside.to_str().unwrap().starts_with(r"\\"));
    assert_eq!(resolve(&root, inside.to_str().unwrap()), Ok(inside.clone()));
    assert_eq!(
        resolve(&root, outside.to_str().unwrap()),
        Err(IconUnusable::OutsideGhost {
            path: outside.clone()
        })
    );
    assert_eq!(
        resolve(&root, absent.to_str().unwrap()),
        Err(IconUnusable::NotFound {
            last_tried: absent.clone()
        })
    );
}

/// 台本の側の入り口を、本物のファイルで引く。
fn script(root: &Path, written: &str, numbered: bool) -> Result<PathBuf, IconUnusable> {
    resolve_script(Some(&place_of(root)), written, numbered, Path::exists)
}

#[test]
fn script_network_path_is_refused_without_asking_the_disk() {
    let (_tmp, root, _master) = ghost("icon-image-script-network");
    let place = place_of(&root);
    for written in [
        r"\\server\share\icon.ico",
        "//server/share/icon.ico",
        r"\/server/share/icon.ico",
        r"/\server\share\icon.ico",
        r"\\?\UNC\server\share\icon.ico",
        r"\\.\UNC\server\share\icon.ico",
    ] {
        for place in [Some(&place), None] {
            for numbered in [false, true] {
                let got = resolve_script(place, written, numbered, |path| {
                    panic!("asked about {}", path.display())
                });
                assert_eq!(
                    got,
                    Err(IconUnusable::NetworkPath {
                        written: written.to_owned()
                    })
                );
            }
        }
    }
}

#[test]
fn script_without_a_place_is_refused_without_asking_the_disk() {
    for written in ["icon.ico", r"C:\icon.ico"] {
        let got = resolve_script(None, written, true, |path| {
            panic!("asked about {}", path.display())
        });
        assert_eq!(
            got,
            Err(IconUnusable::NoPlace {
                written: written.to_owned()
            })
        );
    }
}

#[test]
fn script_searches_master_before_the_ghost_folder() {
    let (_tmp, root, master) = ghost("icon-image-script-order");
    let in_root = put(&root.join("icon.png"));
    assert_eq!(script(&root, "icon.png", false), Ok(in_root));
    let in_master = put(&master.join("icon.png"));
    assert_eq!(script(&root, "icon.png", false), Ok(in_master));
}

#[test]
fn script_absent_file_reports_the_last_place_looked() {
    let (_tmp, root, _master) = ghost("icon-image-script-absent");
    assert_eq!(
        script(&root, "icon.png", false),
        Err(IconUnusable::NotFound {
            last_tried: root.join("icon.png")
        })
    );
}

#[test]
fn script_file_outside_the_ghost_is_refused() {
    let (tmp, root, master) = ghost("icon-image-script-outside");
    let outside = put(&tmp.child("outside").join("icon.png"));
    junction(&master.join("linked"), &tmp.child("outside"));
    for written in [
        outside.to_str().unwrap(),
        r"..\..\..\outside\icon.png",
        r"linked\icon.png",
    ] {
        assert_eq!(
            script(&root, written, false),
            Err(IconUnusable::OutsideGhost {
                path: master.join(written)
            })
        );
    }
}

#[test]
fn numbered_script_icon_prefers_the_first_of_the_series() {
    let (_tmp, root, master) = ghost("icon-image-numbered-first");
    let written = put(&master.join("icon.ICO"));
    let first = put(&root.join("icon00.ICO"));
    assert_eq!(script(&root, "icon.ICO", true), Ok(first));
    assert_eq!(script(&root, "icon.ICO", false), Ok(written));
}

#[test]
fn numbered_script_icon_falls_back_to_the_written_name() {
    let (_tmp, root, master) = ghost("icon-image-numbered-written");
    let written = put(&master.join("icon.ico"));
    assert_eq!(script(&root, "icon.ico", true), Ok(written));
}

#[test]
fn numbered_script_icon_with_neither_file_reports_the_written_name() {
    let (_tmp, root, _master) = ghost("icon-image-numbered-neither");
    assert_eq!(
        script(&root, "icon.ico", true),
        Err(IconUnusable::NotFound {
            last_tried: root.join("icon.ico")
        })
    );
}

#[test]
fn numbered_script_icon_whose_first_is_unusable_does_not_fall_back() {
    let (tmp, root, master) = ghost("icon-image-numbered-unusable");
    put(&tmp.child("outside00.ico"));
    assert_eq!(
        script(&root, r"..\..\..\outside.ico", true),
        Err(IconUnusable::OutsideGhost {
            path: master.join(r"..\..\..\outside00.ico")
        })
    );
    put(&master.join("icon.ico"));
    std::fs::create_dir(master.join("icon00.ico")).unwrap();
    assert!(matches!(
        script(&root, "icon.ico", true),
        Err(IconUnusable::Unreadable { path, .. }) if path == master.join("icon00.ico")
    ));
}

#[test]
fn an_unusable_icon_becomes_the_place_and_the_reason_text() {
    let path = PathBuf::from("ghost/icon.png");
    for (unusable, reason) in [
        (
            IconUnusable::NotFound {
                last_tried: path.clone(),
            },
            "not_found",
        ),
        (
            IconUnusable::OutsideGhost { path: path.clone() },
            "outside_ghost",
        ),
        (
            IconUnusable::Unreadable {
                path: path.clone(),
                error: "denied".to_owned(),
            },
            "unreadable: denied",
        ),
        (
            IconUnusable::NetworkPath {
                written: "ghost/icon.png".to_owned(),
            },
            "network_path",
        ),
        (
            IconUnusable::NoPlace {
                written: "ghost/icon.png".to_owned(),
            },
            "no_place",
        ),
    ] {
        assert_eq!(
            UnusablePicture::from(unusable),
            UnusablePicture {
                file: path.clone(),
                reason: reason.to_owned(),
            }
        );
    }
}

fn com_init() {
    // SAFETY: テストスレッドごとの COM 初期化。結果は既初期化でも続けてよいので捨てる。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
}

fn animated_sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(r"..\areka-emo-atlas\src\testdata\animated")
        .join(name)
}

/// 検体を `target\` の下へ写して読む。
fn decode_copy(label: &str, name: &str) -> Result<IconPixels, String> {
    com_init();
    let tmp = TempPath::under_target(label);
    let path = tmp.child(name);
    std::fs::copy(animated_sample(name), &path).unwrap();
    decode(&path)
}

fn pixel(image: &IconPixels, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * image.width + x) * 4) as usize;
    image.bgra[at..at + 4].try_into().unwrap()
}

const RED: [u8; 4] = [0, 0, 255, 255];

#[test]
fn png_is_read_as_premultiplied_bgra() {
    com_init();
    let tmp = TempPath::under_target("icon-image-png");
    let path = tmp.child("icon.png");
    let rgba = [255, 0, 0, 255, 0, 255, 0, 128];
    image::save_buffer(&path, &rgba, 2, 1, image::ExtendedColorType::Rgba8).unwrap();
    let got = decode(&path).unwrap();
    assert_eq!((got.width, got.height), (2, 1));
    assert_eq!(got.bgra, [0, 0, 255, 255, 0, 128, 0, 128]);
}

#[test]
fn gif_gives_its_first_frame() {
    let got = decode_copy("icon-image-gif", "two_frames.gif").unwrap();
    assert_eq!((got.width, got.height), (2, 2));
    assert_eq!(got.bgra, RED.repeat(4));
}

#[test]
fn apng_gives_its_first_frame() {
    let got = decode_copy("icon-image-apng", "rgb.apng").unwrap();
    assert_eq!((got.width, got.height), (8, 8));
    assert_eq!(pixel(&got, 7, 7), RED);
}

#[test]
fn animated_webp_gives_its_first_frame() {
    let got = decode_copy("icon-image-webp", "rgb.webp").unwrap();
    assert_eq!((got.width, got.height), (8, 8));
    assert_eq!(pixel(&got, 7, 7), RED);
}

#[test]
fn unreadable_first_frame_falls_back_to_the_ordinary_read() {
    let got = decode_copy("icon-image-deep16", "deep16.apng").unwrap();
    assert_eq!((got.width, got.height), (8, 8));
    assert_eq!(got.bgra.len(), 8 * 8 * 4);
}

#[test]
fn non_image_file_is_refused_with_a_reason() {
    com_init();
    let tmp = TempPath::under_target("icon-image-text");
    let path = tmp.child("icon.png");
    std::fs::write(&path, "not a picture").unwrap();
    let error = decode(&path).unwrap_err();
    assert!(!error.is_empty());
}

#[test]
fn row_padding_is_removed() {
    let got = packed(DecodedImage {
        width: 1,
        height: 2,
        stride: 8,
        bgra: vec![1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0],
        has_alpha: true,
    });
    assert_eq!((got.width, got.height), (1, 2));
    assert_eq!(got.bgra, [1, 2, 3, 4, 5, 6, 7, 8]);
}
