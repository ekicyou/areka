//! 入れ子の大きさを掛けた画素の数えが、深い鎖でも命令と段の数に比例する仕事で終わり、上限を保つこと。

use std::path::Path;

use areka_parsers::shell::parse;

use super::{Axis, WORK};
use crate::Composer;
use crate::bind::BindSet;
use crate::pattern::PatternState;
use crate::plan_test_support::{bake_atlas, bound_world};

/// 面 0 … `depth - 1` が次の面を位置と値 `placed` で置き、面 `depth` が 2×2 の絵を `at` の位置ごとに持つシェルを
/// 計画し、残った命令の数と、大きさを掛けた回数を返す。
fn chain(depth: usize, placed: &str, at: &[&str]) -> (usize, usize) {
    let mut text = String::from("charset,UTF-8\n");
    for i in 0..depth {
        text += &format!("surface{i}\n{{\nelement0,overlay,{},{placed}\n}}\n", i + 1);
    }
    text += &format!("surface{depth}\n{{\n");
    for (n, at) in at.iter().enumerate() {
        text += &format!("element{n},overlay,s.png,{at}\n");
    }
    text += "}\n";
    let atlas = bake_atlas(Path::new("shell/master"), &["s.png"]);
    let world = bound_world(&parse(&text), &[], &atlas);
    let mut composer = Composer::new();
    WORK.set(0);
    composer
        .plan(
            &world,
            &atlas,
            0,
            &BindSet::default(),
            &PatternState::default(),
        )
        .expect("計画できる");
    (composer.ops.len(), WORK.get())
}

/// 裏返す入れ子 3,000 段の先に、外形の外（上）の絵が 6,000 枚。外の絵は画素を使わないので上限では止まらない。
#[test]
fn deep_fitted_nesting_is_counted_in_linear_work() {
    const DEPTH: usize = 3_000;
    let mut at = vec!["0,-1000"; 6_000];
    at.push("0,0");
    let (kept, work) = chain(DEPTH, "0,0,--scaling,-100%,100%", &at);
    assert_eq!(kept, at.len(), "1 枚も捨てない");
    assert_eq!(work, DEPTH + at.len(), "段ごとに 1 回・絵ごとに 1 回");
}

/// 4,096 倍の入れ子を重ねると、絵の左上は遠くへ離れるが右下の 1 画素は外形 1×1 に残る。桁落ちしても、
/// 値が表せる範囲を越えても、画素を数え落とさずに 64 枚で切る。
#[test]
fn huge_magnification_still_counts_the_covered_canvas() {
    for depth in [1, 4, 5, 8, 40, 400] {
        let (kept, _) = chain(depth, "-4095,-4095,--scaling,4096,4096", &["-1,-1"; 100]);
        assert_eq!(kept, 64, "{depth} 段");
    }
}

/// 縦横 4,096 分の 1 に縮めて 1 画素に満たない絵も 1 画素に数え、外形 1×1 の上限の 64 枚で切る。
#[test]
fn a_shrunk_picture_counts_at_least_one_pixel() {
    let mut at = vec!["4094,4094"];
    at.extend(["0,0"; 400]);
    let (kept, _) = chain(1, "0,0,--scaling,1,1", &at);
    assert_eq!(kept, 64);
}

/// 広げすぎて写しが f64 の範囲を越えたら（無限大どうしの引き算や 0 倍も）端から端までとみなし、縮めすぎて幅が
/// 0 になっても区間を空にしない。
#[test]
fn chains_beyond_the_number_range_never_lose_a_picture() {
    let (grow, shrink) = ((1, 4096), (4096, 1));
    for at in [i64::MIN, -4095, 0, 7, i64::MAX] {
        let chain = |sizes: [(u32, u32); 2]| {
            let levels = sizes.into_iter().flat_map(|size| [size; 500]).enumerate();
            levels.fold(Axis::KEEP, |axis, (level, (from, to))| {
                axis.nested(at, from, to, at != 0 && level % 2 == 0)
            })
        };
        for sizes in [[grow, grow], [grow, shrink]] {
            assert_eq!(chain(sizes).span(0, 1), (i64::MIN, i64::MAX), "{at}");
        }
        for sizes in [[shrink, shrink], [shrink, grow]] {
            let (low, high) = chain(sizes).span(0, 1);
            assert!(low < high || low == i64::MAX || high == i64::MIN, "{at}");
        }
    }
}

/// 割り切れない大きさを掛けて整数に戻る端は、誤差で 1 画素広がらない。
#[test]
fn exact_results_are_not_rounded_up() {
    let mut axis = Axis::KEEP;
    for _ in 0..1_000 {
        axis = axis.nested(7, 3, 10, true).nested(-5, 10, 3, true);
    }
    let shift = axis.offset.round() as i64;
    assert_eq!(axis.span(0, 8), (shift, shift + 8));
}
