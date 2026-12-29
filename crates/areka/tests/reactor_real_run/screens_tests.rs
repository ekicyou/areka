//! 画面とカーソルの読みの純粋な関数の試験（常時のテストで走る）。

use super::*;

fn picture(kind: i32, size: (u32, u32), pitch: u32, bytes: Vec<u8>) -> CursorPicture {
    CursorPicture {
        kind,
        size,
        pitch,
        hot: (1, 2),
        bytes,
    }
}

#[test]
fn a_color_cursor_is_bounded_by_its_visible_pixels() {
    let mut bytes = vec![0u8; 4 * 4 * 4];
    let mut paint = |x: usize, y: usize| bytes[(y * 4 + x) * 4 + 3] = 1;
    paint(1, 1);
    paint(2, 3);
    let color = picture(DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, (4, 4), 16, bytes);
    assert_eq!(color.on_screen((-10, 100)), Some([-10, 99, -8, 102]));
    let empty = picture(DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, (1, 1), 4, vec![0; 4]);
    assert_eq!(empty.on_screen((0, 0)), None);
}

#[test]
fn a_masked_cursor_leaves_only_the_untouched_pixels_out() {
    let bytes = [[0, 0, 0, 0xFF], [0, 0, 0, 0], [9, 0, 0, 0xFF]].concat();
    let masked = picture(
        DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR,
        (3, 1),
        12,
        bytes,
    );
    assert_eq!(masked.on_screen((1, 2)), Some([1, 0, 3, 1]));
}

#[test]
fn a_monochrome_cursor_has_two_masks_one_above_the_other() {
    // The left pixel is black, the second keeps the screen, the third inverts it.
    let bytes = vec![0b0111_1111, 0b0010_0000];
    let mono = picture(DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME, (8, 2), 1, bytes);
    assert_eq!(mono.on_screen((1, 2)), Some([0, 0, 3, 1]));
}

#[test]
fn the_cursor_setting_is_read_from_the_registry_text() {
    let text = "\r\nHKEY_CURRENT_USER\\Control Panel\\Cursors\r\n    CursorBaseSize    REG_DWORD    0x30\r\n\r\n";
    assert_eq!(parse_dword(text), Some(48));
    assert_eq!(parse_dword("ERROR"), None);
}
