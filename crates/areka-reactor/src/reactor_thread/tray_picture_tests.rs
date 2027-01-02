use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

use temp_path_kit::TempPath;

use super::*;

// notify_icon の試験も同じ束縛を引く。そちらの非公開の mod を越えて借りないため、ここでも引く。
#[allow(
    clippy::duplicate_mod,
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    reason = "生成した束縛をそのまま読むため"
)]
#[path = "../../tests/support/bindings.rs"]
mod dev_bindings;

use dev_bindings::{DeleteObject, GetBitmapBits, GetIconInfo, ICONINFO};

const RED: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn picture(width: u32, height: u32, px: &[[u8; 4]]) -> IconPixels {
    IconPixels {
        width,
        height,
        bgra: px.concat(),
    }
}

fn at(out: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * size + x) * 4) as usize;
    out[i..i + 4].try_into().unwrap()
}

#[test]
fn tall_picture_is_centred_with_clear_columns() {
    let out = fit(&picture(1, 2, &[RED, RED]), 4).unwrap();
    for y in 0..4 {
        assert_eq!(at(&out, 4, 0, y), CLEAR);
        assert_eq!(at(&out, 4, 1, y), RED);
        assert_eq!(at(&out, 4, 2, y), RED);
        assert_eq!(at(&out, 4, 3, y), CLEAR);
    }
}

#[test]
fn wide_picture_is_centred_with_clear_rows() {
    let out = fit(&picture(2, 1, &[RED, RED]), 4).unwrap();
    for x in 0..4 {
        assert_eq!(at(&out, 4, x, 0), CLEAR);
        assert_eq!(at(&out, 4, x, 1), RED);
        assert_eq!(at(&out, 4, x, 2), RED);
        assert_eq!(at(&out, 4, x, 3), CLEAR);
    }
}

#[test]
fn one_pixel_fills_the_whole_square() {
    let out = fit(&picture(1, 1, &[RED]), 3).unwrap();
    assert_eq!(out, [RED; 9].concat());
}

#[test]
fn upscale_keeps_each_quadrant() {
    let (a, b, c, d) = (
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [10, 20, 30, 255],
    );
    let out = fit(&picture(2, 2, &[a, b, c, d]), 4).unwrap();
    for y in 0..4 {
        for x in 0..4 {
            let want = match (x < 2, y < 2) {
                (true, true) => a,
                (false, true) => b,
                (true, false) => c,
                (false, false) => d,
            };
            assert_eq!(at(&out, 4, x, y), want, "({x},{y})");
        }
    }
}

#[test]
fn downscale_averages_the_area() {
    let (k, w) = ([0, 0, 0, 255], [255, 255, 255, 255]);
    let out = fit(
        &picture(4, 4, &[k, w, k, w, w, k, w, k, k, w, k, w, w, k, w, k]),
        2,
    )
    .unwrap();
    assert_eq!(out, [[128, 128, 128, 255]; 4].concat());
}

#[test]
fn transparent_edge_does_not_darken_the_colour() {
    let out = fit(&picture(2, 1, &[RED, CLEAR]), 1).unwrap();
    assert_eq!(out, [0, 0, 255, 128]);
}

#[test]
fn picture_without_alpha_stays_opaque_including_its_corner_colour() {
    let k = [0, 0, 0, 255];
    let out = fit(&picture(2, 2, &[k, RED, RED, RED]), 2).unwrap();
    assert_eq!(out, [k, RED, RED, RED].concat());
}

#[test]
fn mismatched_buffer_is_refused_with_a_reason() {
    let bad = IconPixels {
        width: 2,
        height: 2,
        bgra: vec![0; 3],
    };
    assert!(fit(&bad, 4).is_err());
    assert!(fit(&picture(1, 1, &[RED]), 0).is_err());
}

#[test]
fn icon_handle_is_created_from_fitted_pixels() {
    let out = fit(&picture(1, 2, &[RED, RED]), 16).unwrap();
    let icon = create_icon(&out, 16).unwrap();
    assert!(!icon.handle().is_null());
}

#[test]
fn icon_handle_is_refused_for_a_wrong_length() {
    assert!(create_icon(&[0; 4], 16).is_err());
}

const BLUE: [u8; 4] = [255, 0, 0, 255];

fn square(size: u32, colour: [u8; 4]) -> Vec<u8> {
    colour.repeat((size * size) as usize)
}

/// 32 ビットの絵を並べたアイコンのファイルのバイト列。
fn ico_file(images: &[(u32, [u8; 4])]) -> Vec<u8> {
    let bodies: Vec<_> = images
        .iter()
        .map(|&(size, colour)| (size, icon_resource_bits(&square(size, colour), size)))
        .collect();
    ico_of(&bodies)
}

/// 一辺とアイコンのリソースの形の組を並べたアイコンのファイルのバイト列。
pub(crate) fn ico_of(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [0u16, 1, images.len() as u16] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, body) in images {
        out.extend_from_slice(&[*size as u8, *size as u8, 0, 0]);
        // Planes and bits per pixel, as the body's own header states them.
        out.extend_from_slice(&body[12..16]);
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += body.len() as u32;
    }
    for (_, body) in images {
        out.extend_from_slice(body);
    }
    out
}

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}

/// 渡したアイコンをコマの順に持つ ANI のバイト列。
pub(crate) fn ani_file(images: &[&[u8]]) -> Vec<u8> {
    let count = images.len() as u32;
    let header: Vec<u8> = [36u32, count, count, 0, 0, 0, 0, 10, 1]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut frames = b"fram".to_vec();
    for image in images {
        frames.extend(chunk(b"icon", image));
    }
    let mut body = b"ACON".to_vec();
    body.extend(chunk(b"anih", &header));
    body.extend(chunk(b"LIST", &frames));
    chunk(b"RIFF", &body)
}

pub(crate) fn write(dir: &TempPath, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, bytes).unwrap();
    path
}

/// 取っ手の色の面の一辺と、左上の画素。
fn colour_of(icon: &OwnedIcon) -> (usize, [u8; 4]) {
    let mut info = ICONINFO::default();
    // SAFETY: the handle is a live icon owned by `icon`; `info` is a writable ICONINFO.
    assert!(unsafe { GetIconInfo(icon.handle().cast(), &mut info) }.as_bool());
    let mut bits = vec![0u8; 256 * 256 * 4];
    // SAFETY: hbmColor is the colour bitmap GetIconInfo just created; `bits` holds the
    // largest icon the tests build and is writable for its whole length.
    let read = unsafe { GetBitmapBits(info.hbmColor, bits.len() as i32, bits.as_mut_ptr().cast()) };
    // SAFETY: both bitmaps were created for this caller by GetIconInfo and are deleted once.
    unsafe {
        assert!(DeleteObject(info.hbmColor.cast()).as_bool());
        assert!(DeleteObject(info.hbmMask.cast()).as_bool());
    }
    let side = ((read as usize / 4) as f64).sqrt() as usize;
    (side, bits[..4].try_into().unwrap())
}

thread_local! {
    static DECODED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

fn decode_blue(path: &Path) -> Result<IconPixels, String> {
    DECODED.with(|d| d.borrow_mut().push(path.to_path_buf()));
    Ok(picture(1, 1, &[BLUE]))
}

fn decode_refuses(path: &Path) -> Result<IconPixels, String> {
    DECODED.with(|d| d.borrow_mut().push(path.to_path_buf()));
    Err("reader refused".to_string())
}

fn decoded() -> Vec<PathBuf> {
    DECODED.with(|d| d.take())
}

#[test]
fn multi_size_icon_file_yields_the_image_of_the_requested_side() {
    let dir = TempPath::under_target("tray-picture-ico");
    // An extension that says PNG must not change how an icon file is read.
    let path = write(&dir, "ghost.png", &ico_file(&[(16, RED), (32, BLUE)]));
    decoded();

    let large = load_file(&path, decode_refuses, 32).unwrap();
    let small = load_file(&path, decode_refuses, 16).unwrap();

    assert_eq!(colour_of(&large), (32, BLUE));
    assert_eq!(colour_of(&small), (16, RED));
    assert!(decoded().is_empty());
}

#[test]
fn animated_cursor_file_loads_as_an_icon() {
    let dir = TempPath::under_target("tray-picture-ani");
    let path = write(&dir, "ghost.ani", &ani_file(&[&ico_file(&[(32, RED)])]));
    decoded();

    let icon = load_file(&path, decode_refuses, 32).unwrap();

    assert_eq!(colour_of(&icon), (32, RED));
    assert!(decoded().is_empty());
}

#[test]
fn png_file_goes_to_the_picture_reader_and_is_fitted() {
    let dir = TempPath::under_target("tray-picture-png");
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0";
    // An extension that says icon must not keep a picture from the reader.
    let path = write(&dir, "ghost.ico", png);
    decoded();

    let icon = load_file(&path, decode_blue, 24).unwrap();

    assert_eq!(decoded(), vec![path]);
    assert_eq!(colour_of(&icon), (24, BLUE));
}

#[test]
fn file_unreadable_by_both_returns_a_reason() {
    let dir = TempPath::under_target("tray-picture-broken");
    let path = write(&dir, "ghost.ico", b"not a picture");
    decoded();

    let err = load_file(&path, decode_refuses, 16).err().unwrap();

    assert_eq!(decoded(), vec![path]);
    assert!(err.contains("reader refused"), "{err}");
}

#[test]
fn reader_pixels_that_do_not_fit_return_a_reason() {
    fn decode_bad(_: &Path) -> Result<IconPixels, String> {
        Ok(IconPixels {
            width: 2,
            height: 2,
            bgra: vec![0; 3],
        })
    }
    let dir = TempPath::under_target("tray-picture-bad-pixels");
    let path = write(&dir, "ghost.png", b"not an icon");

    let err = load_file(&path, decode_bad, 16).err().unwrap();

    assert!(err.contains("expected 2x2x4"), "{err}");
}

#[test]
fn missing_standard_icon_group_returns_a_reason() {
    let err = load_standard(0xfff0, 16).err().unwrap();
    assert!(err.contains("65520"), "{err}");
}

#[test]
fn icon_side_follows_the_dpi_and_falls_back_to_the_default() {
    assert_eq!(icon_side_at(96), 16);
    assert_eq!(icon_side_at(144), 24);
    assert_eq!(icon_side_at(192), 32);
    // SAFETY: GetSystemMetrics only reads a system value.
    let default = unsafe { crate::bindings::GetSystemMetrics(SM_CXSMICON) } as u32;
    assert_eq!(icon_side_at(0), default);
    assert!(tray_icon_side() > 0);
}

#[test]
fn probe_accepts_icon_animated_cursor_and_png_files() {
    let dir = TempPath::under_target("tray-picture-probe-ok");
    let ico = write(&dir, "ghost.ico", &ico_file(&[(32, RED)]));
    let ani = write(&dir, "ghost.ani", &ani_file(&[&ico_file(&[(32, RED)])]));
    let png = write(&dir, "ghost.png", b"\x89PNG\r\n\x1a\n");
    decoded();

    assert_eq!(probe_icon(&ico, decode_refuses), Ok(()));
    assert_eq!(probe_icon(&ani, decode_refuses), Ok(()));
    assert_eq!(probe_icon(&png, decode_blue), Ok(()));
    assert_eq!(decoded(), vec![png]);
}

#[test]
fn probe_returns_a_reason_for_a_file_unreadable_by_both() {
    let dir = TempPath::under_target("tray-picture-probe-broken");
    let path = write(&dir, "ghost.ico", b"not a picture");

    let err = probe_icon(&path, decode_refuses).unwrap_err();

    assert!(err.contains("reader refused"), "{err}");
}
