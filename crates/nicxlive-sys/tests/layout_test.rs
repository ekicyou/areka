//! shim のリンクと、`nicx_layout` が返す構造体の大きさ・整列・欄の位置と生の束縛の照合。

use std::mem::{align_of, offset_of, size_of};
use std::ptr;

use nicxlive_sys::*;

/// 名前・`NICX_LAYOUT_*` の値・束縛の側の大きさと整列と欄ごとの位置。
type Layout = (&'static str, u32, Vec<usize>);

macro_rules! layout {
    ($which:ident, $ty:ident { $($field:ident),+ $(,)? }) => {
        (
            stringify!($ty),
            $which,
            vec![size_of::<$ty>(), align_of::<$ty>(), $(offset_of!($ty, $field)),+],
        )
    };
}

/// 欄の書き漏らしは、shim の返す数と合わないので見つかる。
fn binding_layouts() -> [Layout; 9] {
    [
        layout!(
            NICX_LAYOUT_TEXTURE_DESC,
            NicxTextureDesc {
                width,
                height,
                channels,
                mip_levels,
                format,
                render_target,
                stencil,
            }
        ),
        layout!(
            NICX_LAYOUT_PARAM_INFO,
            NicxParamInfo {
                uuid,
                is_vec2,
                min,
                max,
                defaults,
            }
        ),
        layout!(
            NICX_LAYOUT_PARAM_VALUE,
            NicxParamValue {
                value,
                latest_internal
            }
        ),
        layout!(
            NICX_LAYOUT_PART_PACKET,
            NicxPartPacket {
                model_matrix,
                render_matrix,
                render_rotation,
                tint,
                screen_tint,
                opacity,
                emission_strength,
                mask_threshold,
                blend_mode,
                flags,
                part_id,
                texture_count,
                texture_handles,
                origin,
                vertex_offset,
                vertex_stride,
                uv_offset,
                uv_stride,
                deform_offset,
                deform_stride,
                vertex_count,
                index_offset,
                index_count,
                reserved,
                index_handle,
            }
        ),
        layout!(
            NICX_LAYOUT_MASK_PACKET,
            NicxMaskPacket {
                model_matrix,
                mvp,
                origin,
                vertex_offset,
                vertex_stride,
                deform_offset,
                deform_stride,
                vertex_count,
                index_offset,
                index_count,
                reserved,
                index_handle,
            }
        ),
        layout!(
            NICX_LAYOUT_DYNAMIC_PASS,
            NicxDynamicPass {
                textures,
                stencil,
                orig_buffer,
                texture_count,
                auto_scaled,
                scale,
                rotation_z,
                orig_viewport,
                draw_buffer_count,
                has_stencil,
                reserved,
            }
        ),
        layout!(
            NICX_LAYOUT_COMMAND,
            NicxCommand {
                kind,
                uses_stencil,
                mask_source,
                mask_is_dodge,
                part,
                mask,
                dynamic_pass,
            }
        ),
        layout!(
            NICX_LAYOUT_RENDER_TARGETS,
            NicxRenderTargets {
                render,
                composite,
                blend,
                viewport_width,
                viewport_height,
            }
        ),
        layout!(
            NICX_LAYOUT_TEXTURE_STATS,
            NicxTextureStats {
                created,
                released,
                current
            }
        ),
    ]
}

#[test]
fn shim_reports_the_abi_version_of_the_bindings() {
    // SAFETY: 引数を取らず、定数を返すだけの関数である。
    assert_eq!(unsafe { nicx_shim_abi_version() }, NICX_SHIM_ABI_VERSION);
}

#[test]
fn binding_layouts_match_the_shim() {
    for (name, which, expected) in binding_layouts() {
        let mut values = [0; 32];
        let mut count = 0;
        // SAFETY: `values` は渡した容量だけ書け、`count` は生きている変数を指す。
        let result = unsafe { nicx_layout(which, values.as_mut_ptr(), values.len(), &mut count) };
        assert_eq!(result, NICX_OK, "{name}");
        let actual: Vec<_> = values[..count]
            .iter()
            .map(|&value| value as usize)
            .collect();
        assert_eq!(actual, expected, "{name}");
    }
}

#[test]
fn every_struct_of_the_shim_is_compared() {
    let mut which: Vec<_> = binding_layouts().iter().map(|layout| layout.1).collect();
    which.sort();
    let mut count = 0;
    let known: Vec<_> = (0..64)
        .filter(|&which| {
            // SAFETY: 容量 0 のとき、shim は `out_values` を読み書きしない。`count` は生きている変数を指す。
            unsafe { nicx_layout(which, ptr::null_mut(), 0, &mut count) == NICX_OK }
        })
        .collect();
    assert_eq!(which, known);
}

#[test]
fn layout_keeps_within_a_short_buffer() {
    let mut values = [u32::MAX; 3];
    let mut count = 0;
    // SAFETY: 容量 2 は `values` の長さより短く、`count` は生きている変数を指す。
    let result = unsafe { nicx_layout(0, values.as_mut_ptr(), 2, &mut count) };
    assert_eq!((result, count), (NICX_OK, 9));
    assert_eq!(values, [28, 4, u32::MAX]);

    // SAFETY: 容量 0 のとき、shim は `out_values` を読み書きしない。
    let result = unsafe { nicx_layout(0, ptr::null_mut(), 0, &mut count) };
    assert_eq!((result, count), (NICX_OK, 9));
}

#[test]
fn layout_rejects_bad_arguments() {
    let mut value = 0;
    let mut count = 0;
    let unknown = u32::MAX;
    // SAFETY: NULL でないポインタは、生きている変数を 1 要素ぶん指す。NULL は shim が断る。
    unsafe {
        assert_eq!(
            nicx_layout(unknown, &mut value, 1, &mut count),
            NICX_INVALID_ARGUMENT
        );
        assert_eq!(
            nicx_layout(0, ptr::null_mut(), 1, &mut count),
            NICX_INVALID_ARGUMENT
        );
        assert_eq!(
            nicx_layout(0, &mut value, 1, ptr::null_mut()),
            NICX_INVALID_ARGUMENT
        );
    }
}
