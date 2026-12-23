use temp_path_kit::TempPath;

use super::*;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use crate::reactor_thread::tray_picture::tests::{ani_file, ico_of, write};

const SIDE: u32 = 16;
const CLEAR: [u8; 4] = [0, 0, 0, 0];
const RED: [u8; 4] = [0, 0, 255, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];
const HALF_GREEN: [u8; 4] = [0, 128, 0, 128];

struct Com;

impl Com {
    fn start() -> Self {
        // SAFETY: the reserved pointer is null; Drop balances the call on this same test thread.
        unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) }
            .ok()
            .unwrap();
        Self
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances the successful CoInitializeEx of `start` on this thread.
        unsafe { CoUninitialize() };
    }
}

fn refuses(_: &Path) -> Result<IconPixels, String> {
    Err("reader refused".to_owned())
}

/// 1 画素 `bits` ビットの色の面（下の行から並び、行は 4 バイトの境に揃う）。
///
/// `at` は、8 ビットまでは色表の番号、24・32 ビットは BGRA の値を返す。
fn plane(bits: u16, at: impl Fn(u32, u32) -> u32) -> Vec<u8> {
    let mut out = Vec::new();
    for y in (0..SIDE).rev() {
        if bits <= 8 {
            let per_byte = u32::from(8 / bits);
            for first in (0..SIDE).step_by(per_byte as usize) {
                let byte = (first..first + per_byte).fold(0, |b, x| b << bits | at(x, y));
                out.push(byte as u8);
            }
        } else {
            for x in 0..SIDE {
                out.extend_from_slice(&at(x, y).to_le_bytes()[..usize::from(bits / 8)]);
            }
        }
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// 左半分を抜きの面で透明にし、右上に `upper`・右下に `lower` を置いたアイコンのファイル。
fn half_clear_ico(bits: u16, palette: &[[u8; 4]], upper: u32, lower: u32) -> Vec<u8> {
    let colour = plane(bits, |x, y| match (x < SIDE / 2, y < SIDE / 2) {
        (true, _) => 0,
        (false, true) => upper,
        (false, false) => lower,
    });
    let mask = plane(1, |x, _| u32::from(x < SIDE / 2));
    ico_of(&[(SIDE, body(bits, palette, &colour, &mask))])
}

fn body(bits: u16, palette: &[[u8; 4]], colour: &[u8], mask: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [40, SIDE, SIDE * 2] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    out.extend_from_slice(&palette.concat());
    out.extend_from_slice(colour);
    out.extend_from_slice(mask);
    out
}

fn expect_quarters(got: &[u8], upper_right: [u8; 4], lower_right: [u8; 4], what: &str) {
    assert_eq!(got.len(), (SIDE * SIDE * 4) as usize, "{what}");
    for (i, px) in got.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i as u32 % SIDE, i as u32 / SIDE);
        let want = match (x < SIDE / 2, y < SIDE / 2) {
            (true, _) => CLEAR,
            (false, true) => upper_right,
            (false, false) => lower_right,
        };
        assert_eq!(*px, want, "{what} ({x},{y})");
    }
}

fn read_ico(label: &str, bytes: &[u8], side: u32) -> Vec<u8> {
    let _com = Com::start();
    let dir = TempPath::under_target(label);
    let path = write(&dir, "ghost.ico", bytes);
    read_pixels(&path, refuses, side).unwrap()
}

#[test]
fn an_old_icon_is_clear_where_its_mask_says_so() {
    let (red, blue) = (0x00ff_0000, 0x0000_00ff);
    for bits in [24, 32] {
        let got = read_ico(
            "menu-picture-old-ico",
            &half_clear_ico(bits, &[], red, blue),
            SIDE,
        );
        expect_quarters(&got, RED, BLUE, &format!("{bits} bits"));
    }
    for bits in [4, 8] {
        let mut palette = vec![[0; 4]; 1 << bits];
        palette[1] = [0, 0, 255, 0];
        palette[2] = [255, 0, 0, 0];
        let got = read_ico(
            "menu-picture-old-ico",
            &half_clear_ico(bits, &palette, 1, 2),
            SIDE,
        );
        expect_quarters(&got, RED, BLUE, &format!("{bits} bits"));
    }
}

#[test]
fn an_old_icon_stays_clear_when_windows_resizes_it() {
    let side = 24;
    let file = half_clear_ico(24, &[], 0x00ff_0000, 0x0000_00ff);
    let got = read_ico("menu-picture-resized-ico", &file, side);
    let at = |x, y| got.as_chunks::<4>().0[(y * side + x) as usize];
    assert_eq!([at(5, 5), at(5, 18)], [CLEAR; 2]);
    assert_eq!([at(18, 5), at(18, 18)], [RED, BLUE]);
}

#[test]
fn a_two_colour_icon_is_clear_where_its_mask_says_so() {
    let black = [0, 0, 0, 255];
    for last in [RED, [255; 4]] {
        let palette = [[0; 4], [last[0], last[1], last[2], 0]];
        let got = read_ico(
            "menu-picture-1bit-ico",
            &half_clear_ico(1, &palette, 1, 0),
            SIDE,
        );
        expect_quarters(&got, last, black, &format!("{palette:?}"));
    }
}

#[test]
fn an_icon_with_alpha_is_premultiplied_exactly_once() {
    let half_green = 0x8000_ff00;
    let red = 0xffff_0000;
    let got = read_ico(
        "menu-picture-alpha-ico",
        &half_clear_ico(32, &[], half_green, red),
        SIDE,
    );
    expect_quarters(&got, HALF_GREEN, RED, "alpha");
}

#[test]
fn an_animated_icon_gives_its_first_frame() {
    let frame = |bgra| ico_of(&[(SIDE, body(32, &[], &plane(32, |_, _| bgra), &[0; 64]))]);
    let got = read_ico(
        "menu-picture-ani",
        &ani_file(&[&frame(0xffff_0000), &frame(0xff00_00ff)]),
        SIDE,
    );
    assert_eq!(got, RED.repeat((SIDE * SIDE) as usize));
}

#[test]
fn a_picture_file_keeps_its_half_transparent_pixels_premultiplied() {
    // The picture reader hands over premultiplied pixels.
    fn decode(_: &Path) -> Result<IconPixels, String> {
        Ok(IconPixels {
            width: 2,
            height: 2,
            bgra: [HALF_GREEN, RED, CLEAR, BLUE].concat(),
        })
    }
    let dir = TempPath::under_target("menu-picture-png");
    let path = write(&dir, "ghost.png", b"\x89PNG");
    assert_eq!(
        read_pixels(&path, decode, 2).unwrap(),
        [HALF_GREEN, RED, CLEAR, BLUE].concat()
    );
}

#[test]
fn a_tall_picture_keeps_its_ratio_between_clear_columns() {
    fn decode(_: &Path) -> Result<IconPixels, String> {
        Ok(IconPixels {
            width: 1,
            height: 2,
            bgra: [RED, HALF_GREEN].concat(),
        })
    }
    let dir = TempPath::under_target("menu-picture-tall");
    let path = write(&dir, "ghost.png", b"\x89PNG");
    let row = |colour| [CLEAR, colour, colour, CLEAR].concat();
    assert_eq!(
        read_pixels(&path, decode, 4).unwrap(),
        [row(RED), row(RED), row(HALF_GREEN), row(HALF_GREEN)].concat()
    );
}

#[test]
fn a_file_neither_reader_takes_returns_a_reason() {
    let dir = TempPath::under_target("menu-picture-broken");
    let path = write(&dir, "ghost.ico", b"not a picture");
    let err = read_pixels(&path, refuses, SIDE).unwrap_err();
    assert!(err.contains("reader refused"), "{err}");
}
