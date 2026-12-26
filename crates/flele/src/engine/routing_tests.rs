use super::output_matrix;
use crate::effects::Placement;
use crate::output::OutputFormat;
use crate::reader::ChannelLayout;

const H: f32 = std::f32::consts::FRAC_1_SQRT_2;

fn matrix(count: u16, mask: Option<u32>, outputs: u16, balance: f32) -> Vec<f32> {
    build(count, mask, outputs, balance, None)
}

/// 定位（左右, 距離）を重ねた行列。
fn placed(count: u16, outputs: u16, balance: f32, side: f32, distance: f32) -> Vec<f32> {
    let placement = Placement { side, distance };
    build(count, None, outputs, balance, Some(placement))
}

fn build(
    count: u16,
    mask: Option<u32>,
    outputs: u16,
    balance: f32,
    placement: Option<Placement>,
) -> Vec<f32> {
    let output = OutputFormat {
        channels: ChannelLayout {
            count: outputs,
            mask: None,
        },
        quantum: 100_000,
    };
    output_matrix(&ChannelLayout { count, mask }, &output, balance, placement)
}

/// 出力が 2 チャンネルのときの、左の行と右の行。
fn folded(count: u16, mask: Option<u32>) -> (Vec<f32>, Vec<f32>) {
    let mut left = matrix(count, mask, 2, 0.0);
    let right = left.split_off(usize::from(count));
    (left, right)
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} != {expected:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() < 1e-6, "{actual:?} != {expected:?}");
    }
}

#[test]
fn folds_each_source_count_without_a_mask() {
    let cases: [(u16, &[f32], &[f32]); 8] = [
        (1, &[1.0], &[1.0]),
        (2, &[1.0, 0.0], &[0.0, 1.0]),
        (3, &[1.0, 0.0, H], &[0.0, 1.0, H]),
        (4, &[1.0, 0.0, H, 0.0], &[0.0, 1.0, 0.0, H]),
        (5, &[1.0, 0.0, H, H, 0.0], &[0.0, 1.0, H, 0.0, H]),
        (6, &[1.0, 0.0, H, 0.0, H, 0.0], &[0.0, 1.0, H, 0.0, 0.0, H]),
        (
            7,
            &[1.0, 0.0, H, 0.0, H, H, 0.0],
            &[0.0, 1.0, H, 0.0, H, 0.0, H],
        ),
        (
            8,
            &[1.0, 0.0, H, 0.0, H, 0.0, H, 0.0],
            &[0.0, 1.0, H, 0.0, 0.0, H, 0.0, H],
        ),
    ];
    for (count, left, right) in cases {
        let (l, r) = folded(count, None);
        assert_close(&l, left);
        assert_close(&r, right);
    }
}

#[test]
fn folds_by_the_positions_in_the_mask() {
    // 中央と低音（3・4 番目のビット）だけの 2 チャンネルは、そのまま左右にする。
    let (l, r) = folded(2, Some(0xC));
    assert_close(&l, &[1.0, 0.0]);
    assert_close(&r, &[0.0, 1.0]);
    // 前左・前右・中央・低音。4 チャンネルの決まりの並び（四隅）とは違う。
    let (l, r) = folded(4, Some(0xF));
    assert_close(&l, &[1.0, 0.0, H, 0.0]);
    assert_close(&r, &[0.0, 1.0, H, 0.0]);
    // 5.1（横）: 前左・前右・中央・低音・横左・横右。
    let (l, r) = folded(6, Some(0x60F));
    assert_close(&l, &[1.0, 0.0, H, 0.0, H, 0.0]);
    assert_close(&r, &[0.0, 1.0, H, 0.0, 0.0, H]);
    // 中央・後ろ中央・後ろ右。
    let (l, r) = folded(3, Some(0x4 | 0x20 | 0x100));
    assert_close(&l, &[H, 0.0, H]);
    assert_close(&r, &[H, H, H]);
    // 前の中央寄りの左右と、上の 6 か所。
    let (l, r) = folded(
        8,
        Some(0x40 | 0x80 | 0x1000 | 0x2000 | 0x4000 | 0x8000 | 0x10000 | 0x20000),
    );
    assert_close(&l, &[H, 0.0, H, H, 0.0, H, H, 0.0]);
    assert_close(&r, &[0.0, H, 0.0, H, H, 0.0, H, H]);
}

#[test]
fn ignores_a_mask_that_does_not_match_the_count() {
    for mask in [0, 0x4, 0xFF, u32::MAX, 0x8000_0000] {
        assert_eq!(folded(4, Some(mask)), folded(4, None), "mask {mask:#x}");
    }
}

#[test]
fn balance_lowers_only_the_opposite_side_linearly() {
    for (balance, left, right) in [
        (-100.0, 1.0, 0.0),
        (-25.0, 1.0, 0.75),
        (0.0, 1.0, 1.0),
        (40.0, 0.6, 1.0),
        (100.0, 0.0, 1.0),
    ] {
        assert_close(&matrix(2, None, 2, balance), &[left, 0.0, 0.0, right]);
        assert_close(&matrix(1, None, 2, balance), &[left, right]);
    }
}

#[test]
fn a_mono_output_takes_the_mean_of_left_and_right() {
    assert_close(&matrix(1, None, 1, 0.0), &[1.0]);
    assert_close(&matrix(2, None, 1, 0.0), &[0.5, 0.5]);
    assert_close(&matrix(2, None, 1, 100.0), &[0.0, 0.5]);
    assert_close(
        &matrix(6, None, 1, -100.0),
        &[0.5, 0.0, H / 2.0, 0.0, H / 2.0, 0.0],
    );
}

#[test]
fn only_the_front_pair_of_a_wider_output_is_used() {
    // 行が出力で、列が音声。転置すると並びが崩れる。
    for outputs in [2, 3, 6, 8] {
        let mut expected = vec![0.5, 0.0, 0.5 * H, 0.0, 1.0, H];
        expected.resize(3 * usize::from(outputs), 0.0);
        assert_close(&matrix(3, None, outputs, 50.0), &expected);
    }
}

#[test]
fn a_placement_lowers_only_the_far_side_and_mirrors() {
    for (side, left, right) in [
        (-100.0, 1.0, 0.0),
        (-40.0, 1.0, 0.6),
        (0.0, 1.0, 1.0),
        (40.0, 0.6, 1.0),
        (100.0, 0.0, 1.0),
    ] {
        assert_close(&placed(1, 2, 0.0, side, 1.0), &[left, right]);
    }
    // ステレオは左右の行が入れ替わる。
    assert_close(&placed(2, 2, 0.0, 40.0, 1.0), &[0.3, 0.3, 0.5, 0.5]);
    assert_close(&placed(2, 2, 0.0, -40.0, 1.0), &[0.5, 0.5, 0.3, 0.3]);
}

#[test]
fn a_placement_attenuates_in_inverse_proportion_beyond_distance_one() {
    for (distance, gain) in [(0.0, 1.0), (0.5, 1.0), (1.0, 1.0), (2.0, 0.5), (4.0, 0.25)] {
        assert_close(&placed(1, 2, 0.0, 0.0, distance), &[gain, gain]);
    }
}

#[test]
fn a_mono_sound_placed_in_front_is_unchanged() {
    for outputs in [1, 2, 8] {
        for balance in [-60.0, 0.0, 30.0] {
            assert_eq!(
                placed(1, outputs, balance, 0.0, 1.0),
                matrix(1, None, outputs, balance),
            );
        }
    }
}

#[test]
fn a_placement_averages_every_source_channel_into_one_point() {
    assert_close(&placed(2, 2, 0.0, 0.0, 1.0), &[0.5, 0.5, 0.5, 0.5]);
    // 5.1: 前左・前右・中央・低音・後左・後右。
    let point = [0.5, 0.5, H, 0.0, H / 2.0, H / 2.0];
    assert_close(&placed(6, 2, 0.0, 0.0, 1.0), &[point, point].concat());
}

#[test]
fn a_placement_is_multiplied_by_the_balance() {
    // 点 0.5 × 距離 0.5 に、左は定位の 0.5、右はバランスの 0.75。
    assert_close(
        &placed(2, 2, -25.0, 50.0, 2.0),
        &[0.125, 0.125, 0.1875, 0.1875],
    );
}

#[test]
fn a_placement_uses_only_the_front_pair_of_a_wider_output() {
    let mut expected = vec![0.3, 0.3, 0.5, 0.5];
    expected.resize(16, 0.0);
    assert_close(&placed(2, 8, 0.0, 40.0, 1.0), &expected);
}

#[test]
fn a_mono_output_ignores_the_side_but_keeps_distance_and_balance() {
    assert_close(&placed(1, 1, 0.0, 100.0, 2.0), &[0.5]);
    assert_close(&placed(1, 1, 100.0, -100.0, 2.0), &[0.25]);
    assert_close(&placed(2, 1, 0.0, -100.0, 1.0), &[0.5, 0.5]);
    assert_close(&placed(2, 1, 100.0, 0.0, 1.0), &[0.25, 0.25]);
}

#[test]
fn never_panics_on_unusual_layouts() {
    for count in [0, 1, 9, 18, 40] {
        for mask in [None, Some(0), Some(0x3FFFF), Some(u32::MAX)] {
            for outputs in [0, 1, 2, 8] {
                let len = usize::from(count) * usize::from(outputs);
                assert_eq!(matrix(count, mask, outputs, 0.0).len(), len);
            }
        }
    }
}
