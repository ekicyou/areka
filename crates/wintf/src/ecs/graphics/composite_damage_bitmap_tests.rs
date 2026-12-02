//! 絵の件の変形と補間の答え（WARP）。変形・補間の組ごとに、範囲だけで合成した入れ物と、
//! 全部合成した入れ物がバイトで一致する。

use super::composite_damage_tests::{BOTH, Change, Want, check_frames};
use super::damage::FullReason;
use super::visual::emit_test_support::*;
use crate::numerics::Transform2D;
use std::f32::consts::FRAC_PI_2;
use windows::Win32::Graphics::Direct2D::*;

/// 絵を変形して描く件は描く範囲で D2D の答えが 1 段変わりうるので、描く矩形は交わる件を丸ごと含む。
/// 矩形が件の縁を切る（A を動かす）・件の中に在る（B の上の件を動かす）の両方を、変形と補間の組ごとに。
#[test]
fn bitmap_items_transformed_and_moved_match_full_bytes() {
    const MOVES: [(&str, Change); 2] = [
        ("絵 A を小数の位置へ動かす", |w, n| {
            w.entity_mut(n[1]).insert(at(7.75, 6.5, 8.0, 8.0));
        }),
        ("絵 B の上の小さい件を動かす", |w, n| {
            w.entity_mut(n[3]).insert(at(19.5, 17.25, 3.0, 3.0));
        }),
    ];
    let t = |sx: f32, sy: f32, rotation: f32| Transform2D {
        scale: windows_numerics::Vector2 { X: sx, Y: sy },
        rotation,
        anchor: windows_numerics::Vector2 { X: 4.0, Y: 4.0 },
        ..Transform2D::identity()
    };
    let hqc = D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC;
    let transforms = [
        t(1.25, 1.25, 0.0),
        t(1.0, 1.0, 0.5),
        t(1.0, 1.0, FRAC_PI_2),
        t(0.5, 1.6, 0.0),
    ];
    for (k, tr) in transforms.into_iter().enumerate() {
        for mode in [
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D1_INTERPOLATION_MODE_CUBIC,
            D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR,
            D2D1_INTERPOLATION_MODE_ANISOTROPIC,
            hqc,
        ] {
            // 縮める HIGH_QUALITY_CUBIC は WARP では全部の合成どうしも揃わない（下の 0.6 倍で全部へ倒す）
            if k == 3 && mode == hqc {
                continue;
            }
            let names = MOVES.map(|(m, _)| format!("{k} 番目の変形・{mode:?}・{m}"));
            let steps: Vec<_> = (0..2)
                .map(|i| (&*names[i], Want::Partial, MOVES[i].1))
                .collect();
            check_frames(BOTH, false, &|w, r| checker_pair(w, r, tr, mode, 8), &steps);
        }
    }
    // 縮める HIGH_QUALITY_CUBIC の件は全面まで広がる
    let shrink = t(0.6, 0.6, 0.0);
    let steps = MOVES.map(|(m, c)| (m, Want::Full(FullReason::CoversSurface), c));
    check_frames(
        BOTH,
        false,
        &|w, r| checker_pair(w, r, shrink, hqc, 8),
        &steps,
    );
    // 中身の中で縮める HIGH_QUALITY_CUBIC（16×16 の絵を 8×8 へ・外の変形は恒等）
    let one = t(1.0, 1.0, 0.0);
    let steps = MOVES.map(|(m, c)| (m, Want::Partial, c));
    check_frames(
        BOTH,
        false,
        &|w, r| checker_pair(w, r, one, hqc, 16),
        &steps,
    );
}
