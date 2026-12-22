//! 入れ子の面の行の大きさと不透明度が、まとめの項に 1 度ずつ載ること。

use super::tests::{Scene, image, rect};
use crate::bind::BindSet;
use crate::draw_plan::{IRect, Mix, PlanItem};
use crate::fit::Fit;
use crate::method::{BlendKind, BlendMode, ComposeMethod, CompositeRule};
use crate::normalized::Transform;
use crate::origin::OriginKind;
use crate::pattern::{PatternFrame, PatternState};
use crate::plan_test_support::frame;

const COPY: Mix = Mix::Composite(CompositeRule::BoundedSourceCopy);
const ERASE: Mix = Mix::Composite(CompositeRule::DestinationIn);
const END: PlanItem = PlanItem::GroupEnd;

fn group(
    (x, y): (i64, i64),
    fit: Option<Fit>,
    opacity: f32,
    mix: Mix,
    range: Option<IRect>,
) -> PlanItem {
    PlanItem::GroupBegin {
        fit,
        transform: Transform::translate(x, y),
        opacity,
        mix,
        range,
        crop: None,
    }
}

/// 中身を隔てるだけのまとめ（値を持たない）。
fn plain() -> PlanItem {
    group((0, 0), None, 1.0, Mix::SOURCE_OVER, None)
}

fn fit(from: (u32, u32), to: (u32, u32), flip: (bool, bool)) -> Option<Fit> {
    Some(Fit { from, to, flip })
}

/// 面 10 は `SOURCE_OVER` の 2 枚（外形 3×3）、面 11 は 2 枚目が `reduce`（外形 3×3）、面 12 は全透明の絵だけ、
/// 面 13 は面 10 を (1, 2) に置く行 `inner`。面 0 は `a.png` の上に行 `row` を置く。
fn scene(row: &str, inner: &str) -> Scene {
    Scene::new(&format!(
        "charset,UTF-8\n\
         surface0\n{{\nelement0,overlay,a.png,0,0\nelement1,{row}\n}}\n\
         surface10\n{{\nelement0,overlay,c.png,0,0\nelement1,overlay,d.png,1,1\n}}\n\
         surface11\n{{\nelement0,overlay,c.png,0,0\nelement1,reduce,d.png,1,1\n}}\n\
         surface12\n{{\nelement0,overlay,t.png,0,0\n}}\n\
         surface13\n{{\nelement0,overlay,b.png,0,0\nelement1,{inner}\n}}\n"
    ))
}

/// 面 0 に行 `row` を置いた計画の、`a.png` の後ろの項。
fn above(row: &str) -> (Scene, Vec<PlanItem>) {
    let s = scene(row, "overlay,10,1,2");
    let mut items = s.still(0);
    assert_eq!(items.remove(0), s.img("a.png", 0, 0, Mix::SOURCE_OVER));
    (s, items)
}

/// 面 10 か 11 の中身（2 枚目の重ね方は `second`）。
fn child(s: &Scene, second: Mix) -> [PlanItem; 2] {
    [
        s.img("c.png", 0, 0, Mix::SOURCE_OVER),
        s.img("d.png", 1, 1, second),
    ]
}

fn wrapped(groups: &[PlanItem], inside: &[PlanItem]) -> Vec<PlanItem> {
    let ends = vec![END; groups.len()];
    [groups, inside, &ends].concat()
}

/// 普通に重ねる入れ子でも、大きさ・反転・不透明度のどれか 1 つが在れば必ず 1 つのまとめにする。
#[test]
fn a_valued_nested_row_is_always_one_group() {
    let both = fit((3, 3), (6, 1), (true, false));
    for (options, fitted, opacity) in [
        ("--scaling,-200%,50%,--alpha,51", both, 0.2),
        ("--scaling,-200%,50%", both, 1.0),
        (
            "--scaling,100%,-100%",
            fit((3, 3), (3, 3), (false, true)),
            1.0,
        ),
        ("--alpha,51", None, 0.2),
        ("--alpha,0", None, 0.0),
    ] {
        let (s, items) = above(&format!("overlay,10,5,6,{options}"));
        let group = group((5, 6), fitted, opacity, Mix::SOURCE_OVER, None);
        let inside = child(&s, Mix::SOURCE_OVER);
        assert_eq!(items, wrapped(&[group], &inside), "{options}");
    }
}

/// 値の無い行と、何も変えない値の行は、今までどおり平らに並ぶ。
#[test]
fn a_nested_row_without_effective_values_stays_flat() {
    for options in ["", ",--alpha,255", ",--scaling,100%,3"] {
        let (s, items) = above(&format!("overlay,10,5,6{options}"));
        let flat = [("c.png", 5, 6), ("d.png", 6, 7)];
        let flat = flat.map(|(rel, x, y)| s.img(rel, x, y, Mix::SOURCE_OVER));
        assert_eq!(items, flat, "{options}");
    }
}

/// 重ね方・大きさ・不透明度を 1 つのまとめが持つ。消す中身はそのまとめの中に閉じ、`replace` の範囲は描く大きさ。
#[test]
fn the_word_and_the_values_share_one_group() {
    let multiply = Mix::Blend(BlendMode::new(BlendKind::Multiply));
    let fitted = fit((3, 3), (6, 1), (true, false));
    for (word, mix) in [
        ("overlay", Mix::SOURCE_OVER),
        ("base", Mix::SOURCE_OVER),
        ("replace", COPY),
        ("reduce", ERASE),
        ("blend-multiply", multiply),
    ] {
        for (alpha, opacity) in [(0, 0.0), (51, 0.2)] {
            let row = format!("{word},11,5,6,--scaling,-200%,50%,--alpha,{alpha}");
            let (s, items) = above(&row);
            let range = (mix == COPY).then_some(rect(5, 6, 6, 1));
            let group = group((5, 6), fitted, opacity, mix, range);
            assert_eq!(items, wrapped(&[group], &child(&s, ERASE)), "{row}");
        }
        let (s, items) = above(&format!("{word},11,5,6,--alpha,51"));
        let range = (mix == COPY).then_some(rect(5, 6, 3, 3));
        let group = group((5, 6), None, 0.2, mix, range);
        assert_eq!(items, wrapped(&[group], &child(&s, ERASE)), "{word}");
    }
}

/// 層の最初のまとめは普通に重ね、範囲も持たないが、値は残す。後ろの項は「最初」に数えない。
#[test]
fn the_first_group_of_a_layer_keeps_its_values() {
    let s = Scene::new(
        "charset,UTF-8\nsurface0\n{\nelement0,replace,10,5,6,--scaling,6,6,--alpha,0\n\
         element1,reduce,b.png,0,0\n}\nsurface10\n{\nelement0,reduce,c.png,0,0\n}\n",
    );
    let fitted = fit((2, 2), (6, 6), (false, false));
    assert_eq!(
        s.still(0),
        [
            group((5, 6), fitted, 0.0, Mix::SOURCE_OVER, None),
            s.img("c.png", 0, 0, Mix::SOURCE_OVER),
            END,
            s.img("b.png", 0, 0, ERASE),
        ]
    );
}

/// `asis` は、値のまとめの中に元の大きさの黒の塗りと中身のまとめを入れる。描く中身が無くても黒は塗る。
#[test]
fn asis_puts_the_fill_and_its_contents_inside_the_valued_group() {
    let row = |surface: u32| format!("asis,{surface},5,6,--scaling,-200%,50%,--alpha,51");
    let valued = |from, to| {
        let fitted = fit(from, to, (true, false));
        group((5, 6), fitted, 0.2, Mix::SOURCE_OVER, None)
    };
    let fill = |w, h| PlanItem::Fill {
        rect: rect(0, 0, w, h),
    };
    let (s, items) = above(&row(11));
    let mut expected = vec![valued((3, 3), (6, 1)), fill(3, 3)];
    expected.extend(wrapped(&[plain()], &child(&s, ERASE)));
    expected.push(END);
    assert_eq!(items, expected);

    let (_, items) = above(&row(12));
    let empty = [valued((2, 2), (4, 1)), fill(2, 2), plain(), END, END];
    assert_eq!(items, empty);
}

/// element定義を持たない面を `asis` で置くと、値のまとめの中に `asis` 用の絵 1 枚だけが入る。
#[test]
fn asis_of_a_picture_only_surface_wraps_the_asis_picture() {
    let (s, items) = above("asis,100,5,6,--scaling,4,6");
    let fitted = fit((2, 2), (4, 6), (false, false));
    let valued = group((5, 6), fitted, 1.0, Mix::SOURCE_OVER, None);
    let picture = image(s.asis("p100.png"), 0, 0, Mix::SOURCE_OVER, None);
    assert_eq!(items, wrapped(&[valued], &[picture]));
}

#[test]
fn a_nested_row_with_nothing_to_draw_makes_no_group() {
    for word in ["overlay", "replace", "reduce", "base"] {
        let (_, items) = above(&format!("{word},12,5,6,--scaling,4,4,--alpha,51"));
        assert_eq!(items, [], "{word}");
    }
}

/// 2 段の入れ子は外側のまとめが内側を包む。内側の位置と大きさは、外側の値を掛ける前の座標のまま。
#[test]
fn two_levels_nest_and_each_value_appears_once() {
    let s = scene(
        "overlay,13,5,6,--scaling,200%,-200%,--alpha,51",
        "overlay,10,1,2,--scaling,-6,3,--alpha,102",
    );
    let outer = fit((7, 5), (14, 10), (false, true));
    let inner = fit((3, 3), (6, 3), (true, false));
    let [c, d] = child(&s, Mix::SOURCE_OVER);
    assert_eq!(
        s.still(0)[1..],
        [
            group((5, 6), outer, 0.2, Mix::SOURCE_OVER, None),
            s.img("b.png", 0, 0, Mix::SOURCE_OVER),
            group((1, 2), inner, 0.4, Mix::SOURCE_OVER, None),
            c,
            d,
            END,
            END,
        ]
    );
}

/// 値の在る段の中の値の無い段は、値のまとめの座標で平らに並ぶ。値の無い段の中の値の在る段は、そこだけまとめになる。
#[test]
fn levels_without_values_stay_flat_around_and_inside_a_valued_one() {
    let s = scene("overlay,13,5,6,--alpha,51", "overlay,10,1,2");
    let valued = group((5, 6), None, 0.2, Mix::SOURCE_OVER, None);
    let inside = [("b.png", 0, 0), ("c.png", 1, 2), ("d.png", 2, 3)];
    let inside = inside.map(|(rel, x, y)| s.img(rel, x, y, Mix::SOURCE_OVER));
    assert_eq!(s.still(0)[1..], wrapped(&[valued], &inside));

    let s = scene("overlay,13,5,6", "overlay,10,1,2,--alpha,51");
    let valued = group((6, 8), None, 0.2, Mix::SOURCE_OVER, None);
    let mut expected = vec![s.img("b.png", 5, 6, Mix::SOURCE_OVER)];
    expected.extend(wrapped(&[valued], &child(&s, Mix::SOURCE_OVER)));
    assert_eq!(s.still(0)[1..], expected);
}

/// 値を運ぶまとめの出どころは置いた行、中身を隔てるまとめと黒の塗りの出どころは置かれた面。
#[test]
fn the_valued_group_belongs_to_the_placing_row() {
    let s = scene("asis,11,5,6,--alpha,51", "overlay,10,1,2");
    let plan = s.plan(0, &BindSet::default(), &PatternState::default());
    let kinds: Vec<&str> = plan.item_origins[1..]
        .iter()
        .map(|id| match plan.origins[id.0 as usize].kind {
            OriginKind::Element { number: 1, .. } => "行",
            OriginKind::Surface { id: 11, .. } => "面",
            _ => "ほか",
        })
        .collect();
    // 値のまとめ・塗り・中身のまとめ・絵 2 枚・閉じ 2 つ。
    let expected = ["行", "面", "面", "ほか", "行", "面", "行"];
    assert_eq!(kinds, expected);
}

/// コマ・`base` の置き換えとして使っても、値の在る入れ子の行は単独の表示と同じ項の列になる。
#[test]
fn a_surface_with_a_valued_nested_row_draws_the_same_elsewhere() {
    let s = scene("overlay,b.png,0,0", "asis,11,1,2,--scaling,6,6,--alpha,51");
    let alone = s.still(13);
    assert_eq!(alone.len(), 8);
    for (method, below) in [(ComposeMethod::Overlay, 2), (ComposeMethod::Base, 0)] {
        let mut pattern = PatternState::default();
        let placed = PatternFrame {
            method,
            ..frame(13, 0, 0)
        };
        pattern.set(7, placed);
        let items = s.plan(0, &BindSet::default(), &pattern).items;
        assert_eq!(items[below..], alone);
    }
}

/// 入れ子の面の行の `--clipping` は、値と一緒に書いても計画を変えない。
#[test]
fn clipping_on_a_nested_row_changes_nothing() {
    let (_, without) = above("overlay,10,5,6,--scaling,6,6");
    let (_, with) = above("overlay,10,5,6,--clipping,0,0,1,1,--scaling,6,6");
    assert_eq!(with, without);
}

/// 値の在る入れ子の面の中のコマと着せ替えの部品は、その面のまとめの中に、まとめの左上からの位置で入る。
#[test]
fn a_frame_and_a_dress_up_part_land_inside_the_valued_group() {
    let s = Scene::new(
        "charset,UTF-8\nsurface0\n{\nelement0,overlay,a.png,0,0\n\
         element1,overlay,20,5,6,--scaling,200%,200%,--alpha,51\nelement2,overlay,e.png,0,0\n}\n\
         surface20\n{\nelement0,overlay,b.png,0,0\n\
         animation1.interval,bind\nanimation1.pattern0,overlay,21,0,1,0\n\
         animation2.interval,never\nanimation2.pattern0,overlay,22,0,0,1\n}\n\
         surface21\n{\nelement0,overlay,c.png,0,0\n}\nsurface22\n{\nelement0,overlay,d.png,0,0\n}\n",
    );
    let mut pattern = PatternState::default();
    pattern.set_part(20, 2, frame(22, 0, 1));
    let from = s.world.extent(20);
    let from = (from.w, from.h);
    let fitted = fit(from, (from.0 * 2, from.1 * 2), (false, false));
    let over = |rel, x, y| s.img(rel, x, y, Mix::SOURCE_OVER);
    assert_eq!(
        s.plan(0, &BindSet::from_ids([1]), &pattern).items,
        [
            over("a.png", 0, 0),
            group((5, 6), fitted, 0.2, Mix::SOURCE_OVER, None),
            over("b.png", 0, 0),
            over("c.png", 1, 0),
            over("d.png", 0, 1),
            END,
            over("e.png", 0, 0),
        ]
    );
}
