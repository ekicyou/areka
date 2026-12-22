//! 続いて並ぶ変形だけのまとまりを 1 枚の包みに掛け合わせた計画の檻。

use super::super::STEPS;
use super::run::{animation, assert_bare, drawn, reference, within, wrap};
use super::*;

/// アニメーション 1 が自分の絵の間に 2 を、2 が 3 を、3 が 4 と自分の絵を描き、4 は `reduce` を挟んで描く。
const BRANCHED: &str = "element0,overlay,a.png,0,0\n\
    animation1.interval,bind\nanimation1.pattern0,overlay,5,0,2,1\n\
    animation1.pattern1,insert,2\nanimation1.pattern2,overlay,5,0,7,3\n\
    animation2.interval,bind\nanimation2.pattern0,insert,3\n\
    animation3.interval,bind\nanimation3.pattern0,insert,4\n\
    animation3.pattern1,overlay,5,0,5,6\n\
    animation4.interval,bind\nanimation4.pattern0,overlay,5,0,1,9\n\
    animation4.pattern1,overlay,8,0,3,2\nanimation4.pattern2,reduce,5,0,4,4\n\
    animation4.pattern3,overlay,5,0,9,2\nanimation4.pattern4,reduce,5,0,6,1\n\
    animation4.pattern5,overlay,5,0,8,8\n";

fn bound(body: &str, count: u32) -> Scene {
    let binds: Vec<_> = (1..=count).collect();
    scene(body, &binds, &PatternState::default())
}

/// アニメーションごとに違う値（`skip` は値を持たない）。
fn uneven(count: u32, skip: Option<u32>) -> Looks {
    (1..=count)
        .filter(|&i| Some(i) != skip)
        .map(|i| {
            let k = i as f32;
            let look = Look {
                translate: (k, -2.0 * k),
                scale: (1.0 + 0.2 * k, 1.3 - 0.1 * k),
                rotate: 11.0 * k * k,
                ..Look::default()
            };
            (path(&animation(i)), look)
        })
        .collect()
}

/// 値を当てた項・返した事・親をたどった回数。
fn applied(s: &Scene, looks: &Looks) -> (Vec<PlanItem>, Vec<LookIssue>, usize) {
    let (mut out, mut issues) = (empty_plan(), Vec::new());
    STEPS.set(0);
    apply_looks(
        &s.plan,
        &s.atlas,
        looks,
        &mut out,
        &mut LookScratch::default(),
        &mut issues,
    );
    (out.items, issues, STEPS.get())
}

#[track_caller]
fn assert_lands(s: &Scene, looks: &Looks) {
    let (items, issues, _) = applied(s, looks);
    assert_eq!(issues, []);
    let (got, want) = (drawn(&items), reference(s, looks));
    assert_eq!(got.len(), want.len());
    for (i, ((got, _), (want, _))) in got.iter().zip(&want).enumerate() {
        let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-2);
        assert!(near, "{i}: {got:?} != {want:?}");
    }
}

/// 続きの全部が共にする親は 1 枚に掛け合わさり、続きの中で分かれる所だけが入れ子の包みになる。
#[test]
fn ancestors_shared_by_the_whole_run_become_one_sheet() {
    let s = bound(BRANCHED, 4);
    let plain = &s.plan.items;
    // 1 の絵・4 の絵 3 枚・`reduce`・4 の絵・`reduce`・4 の絵・3 の絵・1 の絵。
    assert_eq!(plain.len(), 1 + 1 + 3 + 3 + 1 + 3 + 1 + 1 + 1);
    let looks = uneven(4, None);
    let (items, issues, _) = applied(&s, &looks);
    assert_eq!(issues, []);

    // 4 の左上は (3, 4)、3 も (3, 4)、1 も (3, 4)。
    let open = |x, y| wrap(x, y, 1.0, None);
    let moved = |i: usize| within(&plain[i], (3, 4));
    let mut expected = vec![plain[0].clone()];
    // 1 の絵の隣は、2・3・4 を掛け合わせた 1 枚。
    expected.extend([open(3, 4), moved(1), open(0, 0)]);
    expected.extend([moved(2), moved(3), moved(4)]);
    expected.extend([PlanItem::GroupEnd, PlanItem::GroupEnd]);
    expected.extend_from_slice(&plain[5..8]);
    // `reduce` に挟まれた絵は、1〜4 の全部を掛け合わせた 1 枚。
    expected.extend([open(3, 4), moved(8), PlanItem::GroupEnd]);
    expected.extend_from_slice(&plain[9..12]);
    // 4 の絵・3 の絵・1 の絵が並ぶ所は、3 と 1 で分かれる。
    expected.extend([open(3, 4), open(0, 0), open(0, 0), moved(12)]);
    expected.extend([PlanItem::GroupEnd, moved(13), PlanItem::GroupEnd]);
    expected.extend([moved(14), PlanItem::GroupEnd]);
    assert_bare(&items, &expected);
}

/// 掛け合わせた包みの中でも、絵は出どころを根へたどって 1 つずつ掛けた所に来る（値の無い親を挟んでも）。
#[test]
fn folded_sheets_put_pictures_where_their_ancestors_do() {
    let s = bound(BRANCHED, 4);
    for skip in [None, Some(1), Some(2), Some(3), Some(4)] {
        assert_lands(&s, &uneven(4, skip));
    }
    // 薄い親が間に在っても、その上と下が別々に掛け合わさる。
    for faded in 1..=4 {
        let mut looks = uneven(4, None);
        let look = looks.get_mut(&path(&animation(faded))).expect("値が在る");
        look.opacity = 0.5;
        assert_lands(&s, &looks);
    }
}

/// 薄い子の 1 枚は、`reduce` から始まっても親には普通の重ねで、親の包みに隣の絵と一緒に入る。親の行列は子の 1 枚に
/// 混ぜない。
#[test]
fn moving_hosts_stay_outside_the_sheet_of_a_faded_child() {
    let s = bound(
        "element0,overlay,a.png,0,0\n\
         animation1.interval,bind\nanimation1.pattern0,insert,2\n\
         animation1.pattern1,overlay,5,0,7,3\nanimation1.pattern2,reduce,5,0,6,1\n\
         animation1.pattern3,insert,4\n\
         animation2.interval,bind\nanimation2.pattern0,insert,3\n\
         animation3.interval,bind\nanimation3.pattern0,reduce,5,0,4,4\n\
         animation4.interval,bind\nanimation4.pattern0,insert,5\n\
         animation5.interval,bind\nanimation5.pattern0,overlay,5,0,1,1\n",
        5,
    );
    let plain = &s.plan.items;
    let mut looks = uneven(5, None);
    for i in 3..=4 {
        looks
            .get_mut(&path(&animation(i)))
            .expect("値が在る")
            .opacity = 0.5;
    }
    let (items, _, _) = applied(&s, &looks);
    // 1 の左上は (3, 4)、2 と 3 は (6, 7)、4 と 5 は (3, 4)。
    let mut expected = vec![
        plain[0].clone(),
        wrap(3, 4, 1.0, None),
        wrap(3, 3, 1.0, None),
    ];
    expected.extend([wrap(0, 0, 0.5, None), within(&plain[1], (6, 7))]);
    expected.extend_from_slice(&plain[2..4]);
    expected.extend([PlanItem::GroupEnd, PlanItem::GroupEnd]);
    expected.extend([within(&plain[4], (3, 4)), PlanItem::GroupEnd]);
    expected.extend_from_slice(&plain[5..8]);
    expected.extend([wrap(3, 4, 1.0, None), wrap(0, 0, 0.5, None)]);
    expected.extend([wrap(0, 0, 1.0, None), within(&plain[8], (3, 4))]);
    expected.extend([PlanItem::GroupEnd, PlanItem::GroupEnd, PlanItem::GroupEnd]);
    assert_bare(&items, &expected);
    assert_lands(&s, &looks);
}

/// 掛け合わせた親のどれかが範囲を失えば、1 枚は透明になり、潰れたことは対象につき 1 度だけ返る。
#[test]
fn a_vanished_ancestor_blanks_the_folded_sheet() {
    let s = bound(BRANCHED, 4);
    let flat = Look {
        skew: (90.0, 0.0),
        ..Look::default()
    };
    for (gone, collapsed) in [
        (
            Look {
                scale: (0.0, 1.0),
                ..Look::default()
            },
            false,
        ),
        (flat, true),
    ] {
        for id in 2..=3 {
            let mut looks = uneven(4, None);
            looks.insert(path(&animation(id)), gone);
            let (items, issues, _) = applied(&s, &looks);
            let path = path(&animation(id));
            let expected = collapsed.then_some(LookIssue::Collapsed { path });
            assert_eq!(issues, Vec::from_iter(expected));
            // `reduce` に挟まれた絵の包みは 1 枚だけで、透明。
            assert_eq!(items[9 + 3], wrap(3, 4, 0.0, None), "{items:#?}");
            assert_eq!(items[9 + 5], PlanItem::GroupEnd);
            let shown = drawn(&items)
                .iter()
                .filter(|(_, alpha)| *alpha > 0.0)
                .count();
            // 見えるのは、値の無い絵と 1 の絵 2 枚（3 が無事なら 3 の絵も親の 2 で消える）。
            assert_eq!(shown, 3);
        }
    }
}

/// 差し込みの深さと絵の数が増えても、項の数と親をたどる回数は、計画の項と対象の数の和に比例する。
#[test]
fn sheets_and_steps_grow_with_items_plus_targets() {
    const DEPTH: u32 = 300;
    const MANY: usize = 900;
    const FADED: u32 = 300;
    let leaf = |k: usize| {
        let method = if k.is_multiple_of(2) {
            "overlay"
        } else {
            "reduce"
        };
        format!("{method},5,0,-{},1\n", 100 + k % 7)
    };

    // 鎖の先だけが、普通の重ねと `reduce` を交互に描く。
    let mut tip = String::from("element0,overlay,a.png,0,0\n");
    // どの段も、差し込みの前と後に自分の絵を描く（続きが段の境をまたぐ）。
    let mut steps = tip.clone();
    // 同じ形で、前は普通の重ね、後は `reduce` と普通の重ねを交互に描く。
    let mut mixed = tip.clone();
    for i in 1..=DEPTH {
        let head = format!("animation{i}.interval,bind\n");
        for body in [&mut tip, &mut steps, &mut mixed] {
            *body += &head;
        }
        if i < DEPTH {
            tip += &format!("animation{i}.pattern0,insert,{}\n", i + 1);
        }
        for (body, after) in [(&mut steps, [0, 0]), (&mut mixed, [1, 0])] {
            *body += &format!("animation{i}.pattern0,{}", leaf(0));
            if i < DEPTH {
                *body += &format!("animation{i}.pattern1,insert,{}\n", i + 1);
            }
            for (n, k) in after.into_iter().enumerate() {
                *body += &format!("animation{i}.pattern{},{}", n + 2, leaf(k));
            }
        }
    }
    for k in 0..MANY {
        tip += &format!("animation{DEPTH}.pattern{k},{}", leaf(k));
    }
    // 鎖の先が、薄いまとまりと `reduce` を交互に描く。
    let mut sheets = String::from("element0,overlay,a.png,0,0\n");
    for i in 1..DEPTH {
        sheets += &format!(
            "animation{i}.interval,bind\nanimation{i}.pattern0,insert,{}\n",
            i + 1
        );
    }
    sheets += &format!("animation{DEPTH}.interval,bind\n");
    for k in 0..FADED {
        let (i, n) = (DEPTH + 1 + k, 2 * k);
        sheets += &format!("animation{DEPTH}.pattern{n},insert,{i}\n");
        sheets += &format!("animation{DEPTH}.pattern{},{}", n + 1, leaf(1));
        sheets += &format!(
            "animation{i}.interval,bind\nanimation{i}.pattern0,{}",
            leaf(0)
        );
    }
    for (body, count) in [
        (tip, DEPTH),
        (steps, DEPTH),
        (mixed, DEPTH),
        (sheets, DEPTH + FADED),
    ] {
        let s = bound(&body, count);
        let looks: Looks = (1..=count)
            .map(|i| {
                let look = Look {
                    translate: (1.0, 0.0),
                    opacity: if i > DEPTH { 0.5 } else { 1.0 },
                    ..Look::default()
                };
                (path(&animation(i)), look)
            })
            .collect();
        let (items, issues, steps) = applied(&s, &looks);
        assert_eq!(issues, []);
        let linear = s.plan.items.len() + looks.len();
        assert!(s.plan.items.len() >= MANY, "{}", s.plan.items.len());
        assert!(items.len() <= 3 * linear, "{} > 3 * {linear}", items.len());
        assert!(steps <= 4 * linear, "{steps} > 4 * {linear}");
        assert_lands(&s, &looks);
    }
}
