use super::*;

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
