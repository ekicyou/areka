//! shim のリンクと、`nicx_layout` が返す構造体の大きさと整列の照合。

use std::ptr;

use nicxlive_sys as _;

unsafe extern "C" {
    fn nicx_shim_abi_version() -> u32;
    fn nicx_layout(which: u32, out_values: *mut u32, capacity: usize, out_count: *mut usize)
    -> u32;
}

const OK: u32 = 0;
const INVALID_ARGUMENT: u32 = 1;

/// 並びは `NICX_LAYOUT_*` の値の順。値は大きさ・整列・欄の数。
const STRUCTS: [(&str, u32, u32, usize); 9] = [
    ("NicxTextureDesc", 28, 4, 7),
    ("NicxParamInfo", 32, 4, 5),
    ("NicxParamValue", 16, 4, 2),
    ("NicxPartPacket", 264, 8, 25),
    ("NicxMaskPacket", 176, 8, 12),
    ("NicxDynamicPass", 88, 8, 11),
    ("NicxCommand", 544, 8, 7),
    ("NicxRenderTargets", 32, 8, 5),
    ("NicxTextureStats", 24, 8, 3),
];

#[test]
fn shim_reports_abi_version_1() {
    // SAFETY: 引数を取らず、定数を返すだけの関数である。
    assert_eq!(unsafe { nicx_shim_abi_version() }, 1);
}

#[test]
fn struct_sizes_match_the_contract() {
    for (which, (name, size, align, fields)) in (0..).zip(STRUCTS) {
        let mut values = [0; 32];
        let mut count = 0;
        // SAFETY: `values` は渡した容量だけ書け、`count` は生きている変数を指す。
        let result = unsafe { nicx_layout(which, values.as_mut_ptr(), values.len(), &mut count) };
        assert_eq!(result, OK, "{name}");
        assert_eq!(values[..2], [size, align], "{name}");
        assert_eq!(count, 2 + fields, "{name}");
        let offsets = &values[2..count];
        assert_eq!(offsets[0], 0, "{name}");
        assert!(offsets.is_sorted_by(|a, b| a < b), "{name}: {offsets:?}");
        assert!(offsets[fields - 1] < size, "{name}: {offsets:?}");
    }
}

#[test]
fn layout_keeps_within_a_short_buffer() {
    let mut values = [u32::MAX; 3];
    let mut count = 0;
    // SAFETY: 容量 2 は `values` の長さより短く、`count` は生きている変数を指す。
    let result = unsafe { nicx_layout(0, values.as_mut_ptr(), 2, &mut count) };
    assert_eq!((result, count), (OK, 9));
    assert_eq!(values, [28, 4, u32::MAX]);

    // SAFETY: 容量 0 のとき、shim は `out_values` を読み書きしない。
    let result = unsafe { nicx_layout(0, ptr::null_mut(), 0, &mut count) };
    assert_eq!((result, count), (OK, 9));
}

#[test]
fn layout_rejects_bad_arguments() {
    let mut value = 0;
    let mut count = 0;
    let unknown = STRUCTS.len() as u32;
    // SAFETY: NULL でないポインタは、生きている変数を 1 要素ぶん指す。NULL は shim が断る。
    unsafe {
        assert_eq!(
            nicx_layout(unknown, &mut value, 1, &mut count),
            INVALID_ARGUMENT
        );
        assert_eq!(
            nicx_layout(0, ptr::null_mut(), 1, &mut count),
            INVALID_ARGUMENT
        );
        assert_eq!(
            nicx_layout(0, &mut value, 1, ptr::null_mut()),
            INVALID_ARGUMENT
        );
    }
}
