//! interval の `+` の組み合わせの、合成の決まり（静止の絵・コマの合流・外形・`base` の読み替え）。
//!
//! どの決まりも、着せ替えが有効なときと無効なときの両方で、一番上のサーフェスと部品の両方で見る。

use std::path::Path;

use areka_emo_atlas::AtlasTable;
use areka_parsers::shell::parse;

use crate::bind::BindSet;
use crate::pattern::PatternState;
use crate::plan::Extent;
use crate::plan_test_support::{
    bake_atlas, bound_world, frame, id_to_path, named_ops, ops_and_extent,
};
use crate::world::EmoWorld;

/// どれも 2×2 の不透明。
const PICTURES: &[&str] = &["body.png", "a.png", "b.png"];
/// `SHELL_TAIL` の、面 0 を部品に置く面。
const HOST: u32 = 30;
const SHELL_TAIL: &str = "surface5\n{\nelement0,overlay,a.png,0,0\n}\n\
                          surface6\n{\nelement0,overlay,b.png,0,0\n}\n\
                          surface30\n{\nelement0,overlay,0,0,0\n}\n";

/// 待ちの在る 2 枚のアニメーション（経過 0 の絵は a）。
const TWO_FRAMES: &[&str] = &["0,overlay,5,0,3,4", "1,overlay,6,100,0,0"];

/// 着せ替えが要り、再生していない間は何も描かない組み合わせ。
const GATED_WITHOUT_REST: &[&str] = &[
    "bind+random,2",
    "bind+sometimes",
    "bind+rarely",
    "bind+runonce",
    "bind+periodic,1",
    "bind+talk,3",
    "bind+runonce+random,5",
    "bind+runonce+sometimes",
    "bind+random,0",
];
/// 着せ替えの要らない組み合わせ。
const UNGATED: &[&str] = &["runonce+random,5", "runonce+sometimes", "talk+runonce,3"];
/// 動かさない組み合わせ（`bind+random,0` を除く）。
const REFUSED: &[&str] = &[
    "bind+never",
    "bind+always+random,5",
    "always+runonce",
    "bind+always+always",
    "bind+periodic",
    "random,5+bind",
];

type Named = Vec<(&'static str, i64, i64)>;

/// 面 0 に interval `interval` と `patterns`（番号から後ろの欄）の animation1 を持つシェル。
fn build(interval: &str, patterns: &[&str]) -> (EmoWorld, AtlasTable) {
    let rows: String = patterns
        .iter()
        .map(|p| format!("animation1.pattern{p}\n"))
        .collect();
    let text = format!(
        "surface0\n{{\nelement0,overlay,body.png,0,0\nanimation1.interval,{interval}\n{rows}}}\n{SHELL_TAIL}"
    );
    let atlas = bake_atlas(Path::new("shell/master"), PICTURES);
    let world = bound_world(&parse(&text), &[], &atlas);
    (world, atlas)
}

/// 有効・無効それぞれで、何も再生していないときの命令列（部品に置いても同じであることを確かめる）。
fn at_rest(interval: &str, patterns: &[&str]) -> (Named, Named) {
    let (world, atlas) = build(interval, patterns);
    let map = id_to_path(&atlas, PICTURES);
    let draw = |binds: BindSet| {
        let [top, part] = [0, HOST].map(|surface| {
            let (ops, _) =
                ops_and_extent(&world, &atlas, surface, &binds, &PatternState::default());
            named_ops(&ops, &map)
        });
        assert_eq!(top, part, "{interval}: 部品でも同じ絵");
        top
    };
    (draw(BindSet::from_ids([1])), draw(BindSet::default()))
}

fn extent(interval: &str, patterns: &[&str]) -> (u32, u32) {
    let Extent { w, h } = build(interval, patterns).0.extent(0);
    (w, h)
}

const BODY: (&str, i64, i64) = ("body.png", 0, 0);

/// `bind+always` は有効な間だけ経過 0 の絵を描き、無効の間は最初のコマも描かない。
#[test]
fn bound_always_draws_its_rest_picture_only_while_dressed() {
    for interval in ["bind+always", "always+bind"] {
        assert_eq!(
            at_rest(interval, TWO_FRAMES),
            (vec![BODY, ("a.png", 3, 4)], vec![BODY]),
            "{interval}"
        );
    }
    assert_eq!(
        at_rest("bind+always", &["0,overlay,5,100,3,4"]),
        (vec![BODY], vec![BODY]),
        "先頭から待つ"
    );
}

/// 待ちの合計が 0 の `bind+always` は、有効な間だけ 1 周分を評価した絵を描く。
#[test]
fn bound_always_without_wait_draws_the_lap_only_while_dressed() {
    assert_eq!(
        at_rest("bind+always", &["0,overlay,5,0,3,4", "1,overlay,6,0,5,6"]),
        (vec![BODY, ("b.png", 5, 6)], vec![BODY])
    );
}

/// 取り込んだ絵を持つ `bind+always` の経過 0 も、有効な間だけ描く。
#[test]
fn bound_always_draws_imported_rest_picture_only_while_dressed() {
    assert_eq!(
        at_rest(
            "bind+always",
            &["0,import,a.png,0,3,4", "1,import,b.png,100,0,0"]
        ),
        (vec![BODY, ("a.png", 3, 4)], vec![BODY])
    );
    assert_eq!(
        at_rest("bind+always", &["0,import,a.png,100,3,4"]),
        (vec![BODY], vec![BODY]),
        "先頭から待つ"
    );
}

/// `always` を含まない組み合わせと動かさない組み合わせは、再生していない間は有効でも描かない。
#[test]
fn other_combinations_draw_nothing_at_rest() {
    for interval in [GATED_WITHOUT_REST, UNGATED, REFUSED].concat() {
        assert_eq!(
            at_rest(interval, TWO_FRAMES),
            (vec![BODY], vec![BODY]),
            "{interval}"
        );
    }
}

/// 着せ替えが要る組み合わせのコマは、有効な間だけ絵に入る。要らない組み合わせと純 `bind` のコマは
/// 着せ替えに関係なく入る。
#[test]
fn frames_of_bound_combinations_need_the_dressing() {
    let gated = [GATED_WITHOUT_REST, &["bind+always"]].concat();
    let free = [UNGATED, &["bind"]].concat();
    for (interval, undressed) in gated
        .into_iter()
        .map(|i| (i, vec![BODY]))
        .chain(free.into_iter().map(|i| (i, vec![BODY, ("b.png", 7, 8)])))
    {
        let (world, atlas) = build(interval, TWO_FRAMES);
        let map = id_to_path(&atlas, PICTURES);
        let mut top = PatternState::default();
        top.set(1, frame(6, 7, 8));
        let mut part = PatternState::default();
        part.set_part(0, 1, frame(6, 7, 8));
        for (surface, pattern) in [(0, &top), (HOST, &part)] {
            let draw = |binds: BindSet| {
                named_ops(
                    &ops_and_extent(&world, &atlas, surface, &binds, pattern).0,
                    &map,
                )
            };
            assert_eq!(
                draw(BindSet::from_ids([1])),
                vec![BODY, ("b.png", 7, 8)],
                "{interval}（有効・面 {surface}）"
            );
            assert_eq!(
                draw(BindSet::default()),
                undressed,
                "{interval}（無効・面 {surface}）"
            );
        }
    }
}

/// 着せ替えが要る組み合わせの 2 つ目からの `base` は `overlay` と読み替えて X,Y を位置に使う。
/// 最初の `base` と、着せ替えの要らない組み合わせの `base` は、語を残して X,Y を 0 にする。
#[test]
fn later_base_is_overlay_only_in_bound_combinations() {
    let rows = |interval: &str| -> Vec<(String, i64, i64)> {
        let (world, _) = build(interval, &["0,base,5,0,3,4", "1,base,6,0,5,6"]);
        world.surface(0).expect("面 0 は在る").animations[0]
            .patterns
            .iter()
            .map(|p| (p.method.as_str().to_string(), p.x, p.y))
            .collect()
    };
    let base = || ("base".to_string(), 0, 0);
    for interval in [GATED_WITHOUT_REST, &["bind+always"]].concat() {
        assert_eq!(
            rows(interval),
            [base(), ("overlay".to_string(), 5, 6)],
            "{interval}"
        );
    }
    for interval in UNGATED {
        assert_eq!(rows(interval), [base(), base()], "{interval}");
    }
    assert_eq!(
        at_rest("bind+always", &["0,base,5,0,3,4", "1,base,6,0,5,6"]),
        (vec![BODY, ("b.png", 5, 6)], vec![BODY])
    );
}

/// 外形に数える pattern: 着せ替えと抽選だけなら番号の最も小さい 1 つ、着せ替えを含むほかの組み合わせは
/// 全部、着せ替えの要らない組み合わせと動かさない組み合わせは 0。
#[test]
fn extent_counts_patterns_by_the_kind_of_combination() {
    // 書いた順と番号の順を変える: 番号の小さい方は右へ 10、大きい方は下へ 20。
    let patterns = &["1,overlay,6,100,0,20", "0,overlay,5,100,10,0"];
    let (all, lowest, none) = ((12, 22), (12, 2), (2, 2));
    for (interval, want) in [
        ("bind+random,2", lowest),
        ("random+bind,2", lowest),
        ("bind+sometimes", lowest),
        ("bind+rarely", lowest),
        ("bind+random,0", lowest),
        ("bind+always", all),
        ("bind+runonce", all),
        ("bind+periodic,10", all),
        ("bind+talk,3", all),
        ("bind+runonce+random,5", all),
        ("bind+runonce+sometimes", all),
    ]
    .into_iter()
    .chain(UNGATED.iter().chain(REFUSED).map(|&i| (i, none)))
    {
        assert_eq!(extent(interval, patterns), want, "{interval}");
    }
}

/// 合成の外形は、着せ替えの有効・無効でもコマの進みでも変わらない。
#[test]
fn extent_ignores_the_dressing_and_the_frames() {
    let patterns = &["0,overlay,5,0,10,0", "1,overlay,6,100,0,20"];
    for interval in [GATED_WITHOUT_REST, UNGATED, REFUSED, &["bind+always"]].concat() {
        let (world, atlas) = build(interval, patterns);
        let want = world.extent(0);
        let mut second = PatternState::default();
        second.set(1, frame(6, 0, 20));
        for binds in [BindSet::default(), BindSet::from_ids([1])] {
            for pattern in [&PatternState::default(), &second] {
                let got = ops_and_extent(&world, &atlas, 0, &binds, pattern).1;
                assert_eq!(got.expect("合成できる"), want, "{interval}");
            }
        }
    }
}
