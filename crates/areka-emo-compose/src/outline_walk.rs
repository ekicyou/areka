//! 外形の 2 つの走査（面ごとの外形 `plan_extent.rs`・シェルの外形 `plan_bounds.rs`）が共有するたどり方。
//! 明示のスタックで深さ優先に回し、経路の集合で循環を避け、入る面とその行を予算で数え、きれいに
//! 終わった面の答えを覚える。面ごとの寄与（自分の層の外形と、子へ入る積み荷）は呼び手が渡す。

use std::collections::{HashMap, HashSet};

use crate::budget::{Budget, surface_rows};
use crate::fit::Fit;
use crate::world::{EmoWorld, Records};

/// 走査の答え（[左, 上, 右, 下]・その面の原点からの相対）。
pub(crate) type Sides = [i64; 4];

/// 走査の積み荷: 面へ親の原点から `(x, y)` ずらして入る（`quiet` なら循環を黙って飛ばす）か、面から出る。
/// `row` は親の element の並びの何番目の行から入ったか（根と pattern の先は `None`）。
pub(crate) enum Step {
    Enter {
        surface: u32,
        row: Option<usize>,
        x: i64,
        y: i64,
        quiet: bool,
    },
    Exit,
}

/// 走査の段: 面と、親のどの行から入ったかと、親の原点からの位置と、段の下で重ねた答え（その面の原点からの
/// 相対・何も数えていなければ `None`）と、きれいに終わるかと、段の下で予算に断られたか（循環は含めない）と、
/// この面に入る分（入る 1 ＋面の行）と段の下で予算に数えた数。
struct Level {
    surface: u32,
    row: Option<usize>,
    x: i64,
    y: i64,
    acc: Option<Sides>,
    clean: bool,
    cut: bool,
    spent: usize,
}

/// きれいに終わった面（その下で先祖へ戻る辺を捨てず、予算にも断られなかった面）の、入る分と下で予算に数えた数と
/// 答え（その面の原点からの相対）。きれいに終わった面の下に循環は無いので、どの経路から入っても答えは同じ。
pub(crate) type Memo = HashMap<u32, (usize, Option<Sides>)>;

/// 答えの右下（原点より左・上なら 0・`u32` へは飽和＝大きすぎる外形を小さな値に化けさせない）。
pub(crate) fn lower_right([_, _, right, bottom]: Sides) -> (u32, u32) {
    let to_u32 = |v: i64| u32::try_from(v.max(0)).unwrap_or(u32::MAX);
    (to_u32(right), to_u32(bottom))
}

/// `r` を `(x, y)` ずらして `acc` に飽和で重ねる（`r` が `None` なら何もしない）。
pub(crate) fn merge(acc: &mut Option<Sides>, r: Option<Sides>, x: i64, y: i64) {
    let Some(r) = r else {
        return;
    };
    let r = [
        r[0].saturating_add(x),
        r[1].saturating_add(y),
        r[2].saturating_add(x),
        r[3].saturating_add(y),
    ];
    *acc = Some(acc.map_or(r, |a| {
        [
            a[0].min(r[0]),
            a[1].min(r[1]),
            a[2].max(r[2]),
            a[3].max(r[3]),
        ]
    }));
}

/// 走査の作業場（経路にある面の集合・積み荷の列・段の列）。どれも走査が終わると空に戻る。
/// `reported` だけは根をまたいで持ち越す: 同じ作業場で表 1 つを作るあいだ、予算が尽きた `error!` は
/// 最初の根の 1 度だけ（2 つ目からは記録を出さない予算で回す）。`fits` も持ち越す: 循環の中では根によって子の
/// 答えが違うので、（親の面, 行）の大きさと反転は最初に求めた答え（`None` も）に決める。ただし、予算に断られて
/// 途中で切れた子から求めた答え（組の 2 つ目が true）は仮のもので、切れていない最初の答えが来れば置き換える
/// （予算が尽きた根が、ほかの根の行の値を決めない）。
#[derive(Default)]
pub(crate) struct Scratch {
    on_path: HashSet<u32>,
    stack: Vec<Step>,
    levels: Vec<Level>,
    reported: bool,
    fits: HashMap<(u32, usize), (Option<Fit>, bool)>,
}

impl Scratch {
    /// 持ち越した大きさと反転のうち、効くもの。
    pub(crate) fn into_fits(self) -> impl Iterator<Item = ((u32, usize), Fit)> {
        self.fits
            .into_iter()
            .filter_map(|(row, (fit, _))| fit.map(|fit| (row, fit)))
    }
}

/// 子の答え `child` を、面 `parent` の行 `row` の大きさと反転へ写す（行から入っていなければそのまま）。`cut` は、子の
/// 答えが予算に断られて途中で切れているか。
fn fitted(
    fits: &mut HashMap<(u32, usize), (Option<Fit>, bool)>,
    fit: &impl Fn(u32, usize, Sides) -> Option<Fit>,
    parent: u32,
    row: Option<usize>,
    child: Option<Sides>,
    cut: bool,
) -> Option<Sides> {
    let (Some(row), Some(sides)) = (row, child) else {
        return child;
    };
    let fit = match fits.get(&(parent, row)) {
        Some(&(known, known_cut)) if cut || !known_cut => known,
        _ => {
            let new = fit(parent, row, sides);
            fits.insert((parent, row), (new, cut));
            new
        }
    };
    Some(fit.map_or(sides, |fit| fit.map_rect(sides)))
}

/// 根の面 `root` からたどり、根の原点からの答えを返す（根の段が何も数えなければ `None`）。
///
/// `own(surface, children)` は面の自分の寄与（その面の原点からの相対）を返し、子を `children` へ
/// 取り出したい順に積む（逆にして上から取り出す＝深さ優先）。面の表に無ければ何も積まず `None` を返す。
/// 段の答えは、入った行の大きさと反転（`fit(親の面, 行, 子の答え)`・作業場 `s` が持ち越す答えが無いときと、
/// 仮の答えを切れていない答えで置き換えるときだけ問う）へ写してから [`merge`] で親に重ねる。覚えるのは
/// 写す前の答え。根の面は予算に数えない。根でない面は
/// 入るときに「入る 1 ＋面の行の全部（[`surface_rows`]）」を引き、足りなければ入らない。
///
/// `memo` が在れば、きれいに終わった面の答えを覚え、後で同じ面に入るとき予算の残りが「入る分＋下で数えた
/// 数」以上ならそれだけ一度に引いて覚えた答えを使う（足りなければ今どおり入る＝答えと記録は覚えが無いときと
/// 同じ）。予算が尽きたら `name`（走査の名前）と根の面で `error!` を 1 行出す（作業場 `s` で既に出していれば
/// 出さない）。
#[expect(
    clippy::too_many_arguments,
    reason = "呼び手は 2 つだけで、束ねる型は同じ並びを書く場所を移すだけ"
)]
pub(crate) fn walk(
    s: &mut Scratch,
    world: &EmoWorld,
    mut memo: Option<&mut Memo>,
    root: u32,
    limit: usize,
    name: &'static str,
    fit: impl Fn(u32, usize, Sides) -> Option<Fit>,
    mut own: impl FnMut(u32, &mut Vec<Step>) -> Option<Sides>,
) -> Option<Sides> {
    s.on_path.clear();
    s.stack.clear();
    s.levels.clear();
    // 借りた面の記録は `debug!` なので、自前の面の「初めの 1 度」に数えない。
    let lent = world.lenders.lent(root).is_some();
    let records = if s.reported && !lent {
        Records::Quiet
    } else {
        Records::Emit
    };
    let mut budget = Budget::with_records(limit, records).naming(&world.lenders);
    let mut answer = None;
    s.stack.push(Step::Enter {
        surface: root,
        row: None,
        x: 0,
        y: 0,
        quiet: false,
    });
    while let Some(step) = s.stack.pop() {
        let Step::Enter {
            surface,
            row,
            x,
            y,
            quiet,
        } = step
        else {
            // 段が尽きた: 経路から外し（非循環の重複参照は別経路で再走査可能）、きれいなら覚え、
            // 答えを親の原点へずらして重ねる（根なら答え）。
            let Some(done) = s.levels.pop() else {
                break;
            };
            let removed = s.on_path.remove(&done.surface);
            debug_assert!(removed, "外形の走査: 経路の集合は段と揃う");
            if done.clean
                && let Some(m) = memo.as_deref_mut()
            {
                m.insert(done.surface, (done.spent, done.acc));
            }
            match s.levels.last_mut() {
                Some(up) => {
                    up.spent = up.spent.saturating_add(done.spent);
                    up.clean &= done.clean;
                    up.cut |= done.cut;
                    let r = fitted(&mut s.fits, &fit, up.surface, done.row, done.acc, done.cut);
                    merge(&mut up.acc, r, done.x, done.y);
                }
                None => answer = done.acc,
            }
            continue;
        };
        // 循環検出（ops 経路と同一規律）: 現在の祖先経路に既出なら打ち切り。`quiet` でない
        // 積み荷（面ごとの外形の pattern の先）の知らせは ops 経路と同じく debug。
        if s.on_path.contains(&surface) {
            if !quiet {
                tracing::debug!(
                    target: "areka_emo_compose",
                    surface_id = surface,
                    "外形算出: 入れ子参照の循環を検出・枝を打ち切り"
                );
            }
            if let Some(up) = s.levels.last_mut() {
                up.clean = false;
            }
            continue;
        }
        // 根の面（段が無い）は予算に数えない。根も入る分は数えておく（覚えた答えを別の根の子として使うとき
        // 覚えの無いときと同じだけ引くため）。
        let rows = world.surface(surface).map_or(0, surface_rows);
        if let Some(up) = s.levels.last_mut() {
            if let Some(&(n, r)) = memo.as_deref().and_then(|m| m.get(&surface))
                && budget.take(n)
            {
                up.spent = up.spent.saturating_add(n);
                let r = fitted(&mut s.fits, &fit, up.surface, row, r, false);
                merge(&mut up.acc, r, x, y);
                continue;
            }
            if !budget.enter(rows, name, root) {
                up.clean = false;
                up.cut = true;
                continue;
            }
        }
        s.on_path.insert(surface);
        s.stack.push(Step::Exit);
        // 子の積み荷はここから先へ今までの順に積み、最後に逆にする（先に取り出すものを上へ）。
        let children = s.stack.len();
        let acc = own(surface, &mut s.stack);
        s.levels.push(Level {
            surface,
            row,
            x,
            y,
            acc,
            clean: true,
            cut: false,
            spent: rows.saturating_add(1),
        });
        s.stack[children..].reverse();
    }
    s.reported |= !lent && budget.reported();
    answer
}
