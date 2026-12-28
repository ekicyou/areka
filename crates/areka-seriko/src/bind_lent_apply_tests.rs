//! 着せ替えの操作を、自前と全部の借り口へ名前で当てる決まりの檻。
//!
//! 席 0 は自前、席 1・2 は借り口（面 100・200）。どの席の表も、カテゴリ「帽子」のパーツ x（10）・y（11）・z（12）から
//! 幾つかと、触らないカテゴリ「靴」の x（20）・y（21・どちらも初めから着る）を持つ。

use std::sync::Arc;

use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;
use dola::time::testing::at_ms;

use super::super::tests::groups_of;
use super::super::{
    AppliedBind, BindResolver, DefaultBinds, NamedBindResult, apply_bind_directive,
    apply_named_bind, parse_bind_directive,
};
use crate::SurfaceTarget;
use crate::state::{BindApplyOutcome, ScopeStates};
use crate::test_support::{capture_logs, count, lenders_of};

/// 席 1 つの帽子: パーツ（書く順）・`bindoption` の字・初めから着ているパーツ。
type Hat<'a> = (&'a str, &'a str, &'a str);

const NONE: Hat = ("", "", "");
const HATS: [(char, u32); 3] = [('x', 10), ('y', 11), ('z', 12)];

fn lines(side: &str, (parts, option, worn): Hat) -> String {
    let mut out = String::new();
    for part in parts.chars() {
        let id = HATS.iter().find(|(p, _)| *p == part).expect("x・y・z").1;
        out += &format!("{side}.bindgroup{id}.name,帽子,{part}\r\n");
        if worn.contains(part) {
            out += &format!("{side}.bindgroup{id}.default,1\r\n");
        }
    }
    if !option.is_empty() {
        out += &format!("{side}.bindoption0.group,帽子,{option}\r\n");
    }
    for (id, part) in [(20, "x"), (21, "y")] {
        out +=
            &format!("{side}.bindgroup{id}.name,靴,{part}\r\n{side}.bindgroup{id}.default,1\r\n");
    }
    out
}

struct Stage {
    states: ScopeStates,
    resolver: BindResolver,
    scope: ActorKey,
    seats: u32,
}

/// `seats` の先頭が自前、残りが相手の相手（自前の値を重ねない）の借り口。
fn stage(seats: &[Hat]) -> Stage {
    let text = |hat| format!("charset,UTF-8\r\n{}", lines("sakura", hat));
    let own = groups_of(&text(seats[0]));
    let lent = (seats[1..].iter())
        .map(|hat| (groups_of(&text(*hat)).remove(&0).expect("表"), false))
        .collect();
    let lenders = lenders_of(lent);
    Stage {
        states: ScopeStates::new(DefaultBinds::with_lenders(&own, lenders.clone())),
        resolver: BindResolver::with_lenders(&own, lenders),
        scope: ActorKey::from("0"),
        seats: seats.len() as u32,
    }
}

impl Stage {
    fn show(&mut self, surface: u32) {
        self.states.apply(&self.scope, SurfaceTarget::Show(surface));
    }

    fn hide(&mut self) {
        self.states.apply(&self.scope, SurfaceTarget::Hide);
    }

    /// `\![bind,…]`。当てたパーツの記録の材料を返す。
    fn bind(&mut self, tokens: &[&str]) -> Vec<AppliedBind> {
        let directive = parse_bind_directive(tokens);
        apply_bind_directive(&mut self.states, &self.resolver, &self.scope, &directive)
    }

    /// 帽子のパーツの着脱を書かない形。決まった着脱を返す。
    fn flip(&mut self, part: &str) -> bool {
        let applied = self.bind(&["帽子", part]);
        assert_eq!(applied.len(), 1, "{applied:?}");
        applied[0].on
    }

    /// 席ごとの、着ている帽子。靴はいつも両方着ている。
    fn worn(&self) -> Vec<String> {
        let worn = self.states.worn_binds(&self.scope);
        (0..self.seats)
            .map(|seat| {
                for shoe in [20, 21] {
                    assert!(
                        worn.contains(seat * 1000 + shoe),
                        "席 {seat} の靴: {worn:?}"
                    );
                }
                (HATS.iter())
                    .filter(|(_, id)| worn.contains(seat * 1000 + id))
                    .map(|(part, _)| *part)
                    .collect()
            })
            .collect()
    }

    /// 帽子の控え（`+x`＝着けた・`-x`＝外した／外れた）。
    fn notes(&self) -> String {
        let notes = self.states.dress_notes(&self.scope).iter();
        notes
            .map(|n| format!("{}{}", if n.on { '+' } else { '-' }, n.part))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// 初めの姿 → 操作 → 後の姿。席の役を入れ替えても（自前がどの役でも）同じになる。
fn check(what: &str, seats: [Hat; 3], tokens: &[&str], after: [&str; 3]) {
    for turn in 0..3 {
        for shown in [None, Some(0), Some(100), Some(200)] {
            let (mut seats, mut after) = (seats, after);
            seats.rotate_left(turn);
            after.rotate_left(turn);
            let mut stage = stage(&seats);
            if let Some(surface) = shown {
                stage.show(surface);
            }
            stage.bind(tokens);
            assert_eq!(
                stage.worn(),
                after,
                "{what}（入れ替え {turn}・面 {shown:?}）"
            );
        }
    }
}

#[test]
fn putting_on_replaces_the_category_where_the_name_exists() {
    for option in ["", "mustselect"] {
        check(
            "名前を持つ所",
            [("xyz", option, "yz"), ("xz", option, ""), NONE],
            &["帽子", "x", "1"],
            ["x", "x", ""],
        );
    }
}

#[test]
fn putting_on_takes_the_replaced_names_off_where_the_name_is_missing() {
    check(
        "外れた y だけを外し、誰も外していない z は残す",
        [("xy", "", "y"), ("yz", "", "yz"), ("yz", "", "")],
        &["帽子", "x", "1"],
        ["x", "z", ""],
    );
    check(
        "着ていなかった y も、外れた名前に入る",
        [("xy", "", ""), ("y", "", "y"), NONE],
        &["帽子", "x", "1"],
        ["x", "", ""],
    );
    check(
        "外れた名前は、名前を持つ所の全部から集める",
        [("xy", "", ""), ("xz", "mustselect", ""), ("yz", "", "yz")],
        &["帽子", "x", "1"],
        ["x", "x", ""],
    );
}

#[test]
fn putting_on_leaves_multiple_and_mustselect_alone_where_the_name_is_missing() {
    check(
        "名前を持たない multiple と mustselect",
        [
            ("xy", "", "y"),
            ("yz", "multiple", "y"),
            ("yz", "mustselect", "y"),
        ],
        &["帽子", "x", "1"],
        ["x", "y", "y"],
    );
}

#[test]
fn putting_on_a_multiple_part_only_adds_it() {
    check(
        "足す・持たない所は何もしない",
        [("xyz", "multiple", "y"), ("yz", "", "yz"), NONE],
        &["帽子", "x", "1"],
        ["xy", "yz", ""],
    );
    check(
        "multiple の所のほかの名前は、外れた名前に入らない",
        [("xy", "multiple", "y"), ("xz", "", "z"), ("yz", "", "yz")],
        &["帽子", "x", "1"],
        ["xy", "x", "y"],
    );
}

#[test]
fn taking_off_touches_the_named_part_only() {
    check(
        "外す・持たない所は何もしない",
        [("xy", "", "xy"), ("xy", "multiple", "xy"), ("yz", "", "y")],
        &["帽子", "x", "0"],
        ["y", "y", "y"],
    );
    check(
        "着ている mustselect は外さず、ほかの所は外す",
        [
            ("xy", "mustselect", "x"),
            ("xy", "", "x"),
            ("xy", "mustselect", "y"),
        ],
        &["帽子", "x", "0"],
        ["x", "", "y"],
    );
}

#[test]
fn a_whole_category_goes_part_by_part_inside_each_table() {
    check(
        "書かれた順の最後が残る。よその順にも、よそで外れた名前にも引かれない",
        [("yx", "", ""), ("xy", "mustselect", "x"), ("y", "", "y")],
        &["帽子", "", "1"],
        ["x", "y", "y"],
    );
    check(
        "multiple は全部着る",
        [("xyz", "multiple", ""), ("xy", "", ""), NONE],
        &["帽子", "", "1"],
        ["xyz", "y", ""],
    );
    check(
        "全部外す。着ている mustselect だけ残る",
        [
            ("xyz", "", "yz"),
            ("xy", "mustselect", "y"),
            ("yz", "multiple", "yz"),
        ],
        &["帽子", "", "0"],
        ["", "y", ""],
    );
}

/// 甲（麦わら＝x・野球帽＝y）で野球帽を着けると、麦わらしか無い乙でも麦わらが外れ、野球帽を外しても戻らない。
#[test]
fn a_hat_replaced_in_one_picture_does_not_come_back_in_another() {
    let mut stage = stage(&[NONE, ("xy", "", ""), ("x", "", "")]);
    stage.show(100);
    stage.bind(&["帽子", "x", "1"]);
    assert_eq!(stage.worn(), ["", "x", "x"]);
    stage.bind(&["帽子", "y", "1"]);
    stage.show(200);
    assert_eq!(stage.worn(), ["", "y", ""]);
    assert_eq!(
        stage.states.current_binds(&stage.scope).ids(),
        stage.states.worn_binds(&stage.scope).ids()
    );
    stage.bind(&["帽子", "y", "0"]);
    assert_eq!(stage.worn(), ["", "", ""]);
}

/// 話し手の側の自前の表だけを使う。kero の操作は sakura の表も姿も見ない。
#[test]
fn only_the_table_of_the_own_side_is_used() {
    let own = groups_of(&format!(
        "charset,UTF-8\r\n{}{}",
        lines("sakura", ("x", "", "")),
        lines("kero", ("y", "", "y"))
    ));
    let lent = groups_of(&format!(
        "charset,UTF-8\r\n{}",
        lines("sakura", ("xy", "", ""))
    ));
    let lenders = lenders_of(vec![(lent[&0].clone(), false)]);
    let mut stage = Stage {
        states: ScopeStates::new(DefaultBinds::with_lenders(&own, lenders.clone())),
        resolver: BindResolver::with_lenders(&own, lenders),
        scope: ActorKey::from("1"),
        seats: 2,
    };
    stage.bind(&["帽子", "x", "1"]);
    assert_eq!(
        stage.worn(),
        ["", "x"],
        "kero の y は外れ、kero に x は無い"
    );
    stage.scope = ActorKey::from("0");
    assert_eq!(stage.worn(), ["", ""]);
    assert_eq!(stage.notes(), "");
}

/// 着脱を書かない形は、今の面の表 → 自前の表 → 控え → 着ける、の順に今の状態を決め、全部の所へ当てる。
#[test]
fn a_bare_part_flips_what_the_shown_surface_wears() {
    for (what, seats, surface, on, after) in [
        (
            "今の面では着ている（自前は着ていない）",
            [("x", "", ""), ("x", "", "x"), ("x", "", "")],
            100,
            false,
            ["", "", ""],
        ),
        (
            "今の面では着ていない（自前は着ている）",
            [("x", "", "x"), ("x", "", ""), ("x", "", "x")],
            100,
            true,
            ["x", "x", "x"],
        ),
        (
            "今の面に無ければ自前（ほかの借り口は見ない）",
            [("x", "", "x"), ("y", "", ""), ("x", "", "")],
            100,
            false,
            ["", "", ""],
        ),
        (
            "どちらにも無く控えも無ければ、着ていても着ける",
            [("y", "", ""), ("y", "", ""), ("x", "", "x")],
            100,
            true,
            ["", "", "x"],
        ),
    ] {
        let mut stage = stage(&seats);
        stage.show(surface);
        assert_eq!(stage.flip("x"), on, "{what}");
        assert_eq!(stage.worn(), after, "{what}");
    }
}

/// 隠れている間は、隠れる前の面の借り口で決める。
#[test]
fn a_hidden_scope_flips_by_the_surface_it_last_showed() {
    let mut stage = stage(&[("x", "", ""), ("x", "", "x"), ("x", "", "")]);
    stage.show(100);
    stage.hide();
    let applied = stage.bind(&["帽子", "x"]);
    assert!(!applied[0].on, "{applied:?}");
    assert!(
        matches!(
            applied[0].result,
            NamedBindResult::Applied {
                id: 1010,
                outcome: BindApplyOutcome::StateOnly
            }
        ),
        "{applied:?}"
    );
    assert!(stage.flip("x"));
    assert_eq!(stage.worn(), ["x", "x", "x"]);
}

/// 今の面にも自前にも無い名前は、最後の操作（外れたことも含む）の反対になる。
#[test]
fn a_name_out_of_sight_flips_by_its_note() {
    let mut stage = stage(&[NONE, ("xy", "", ""), NONE]);
    stage.show(200);
    assert!(stage.flip("x"), "控えが無ければ着ける");
    assert!(!stage.flip("x"));
    assert!(stage.flip("x"));
    stage.bind(&["帽子", "y", "1"]);
    assert!(stage.flip("x"), "y を着けて外れた");
    assert_eq!(stage.worn(), ["", "x", ""]);
    assert!(stage.flip("y"), "x を着けて外れた");

    stage.bind(&["靴", "y", "1"]);
    stage.bind(&["帽子", "y", "0"]);
    assert!(stage.flip("y"), "ほかのカテゴリの同じ名前の控えは見ない");
}

/// パーツ名も着脱も書かない形は、今の面の表の書かれた順、残りは自前から借り口の順に、1 つずつ反対へ替える。
#[test]
fn a_bare_category_flips_each_part_in_the_shown_order() {
    let mut stage = stage(&[
        ("yx", "multiple", ""),
        ("zy", "multiple", "z"),
        ("x", "multiple", ""),
    ]);
    let steps = |applied: Vec<AppliedBind>| -> String {
        (applied.iter())
            .map(|a| format!("{}{}", if a.on { '+' } else { '-' }, a.part))
            .collect()
    };
    stage.show(100);
    assert_eq!(steps(stage.bind(&["帽子", "", ""])), "-z+y+x");
    assert_eq!(stage.worn(), ["xy", "y", "x"]);
    stage.show(200);
    assert_eq!(steps(stage.bind(&["帽子"])), "-x-y+z");
    assert_eq!(stage.worn(), ["", "z", ""]);
}

/// 1 つずつなので、前のパーツで外れたことが次のパーツの反対に効く。
#[test]
fn a_bare_category_sees_what_the_former_part_replaced() {
    let mut stage = stage(&[NONE, ("xy", "", "y"), ("xy", "", "")]);
    stage.show(100);
    let applied = stage.bind(&["帽子", "", ""]);
    assert!(applied.iter().all(|a| a.on), "{applied:?}");
    assert_eq!(stage.worn(), ["", "y", "y"]);
}

/// 控えは名前ごとに 1 件で、操作し直すと末尾へ動く。外れた名前が先、操作した名前が後。
#[test]
fn notes_keep_one_entry_per_name_in_the_order_of_operation() {
    let mut stage = stage(&[NONE, ("xyz", "", ""), ("z", "multiple", "")]);
    for (tokens, notes) in [
        (["帽子", "z", "0"], "-z"),
        (["帽子", "x", "1"], "-y -z +x"),
        (["帽子", "y", "0"], "-z +x -y"),
        (["帽子", "z", "1"], "-x -y +z"),
        (["帽子", "z", "1"], "-x -y +z"),
        (["帽子", "", "0"], "-x -y -z"),
    ] {
        stage.bind(&tokens);
        assert_eq!(stage.notes(), notes, "{tokens:?}");
    }
    for _ in 0..20 {
        stage.bind(&["帽子", "", ""]);
        stage.bind(&["靴", "x", "1"]);
    }
    assert_eq!(stage.states.dress_notes(&stage.scope).len(), 5);
}

/// `multiple` は外れた名前を持たないので、操作した名前だけを控える。
#[test]
fn a_multiple_part_notes_itself_only() {
    let mut stage = stage(&[NONE, ("xy", "multiple", "y")]);
    stage.bind(&["帽子", "x", "1"]);
    assert_eq!(stage.notes(), "+x");
}

/// `mustselect` で断られてどこも変わらなければ控えず、どこかで外れれば控える。
#[test]
fn a_refused_undress_is_noted_only_when_some_table_took_it() {
    let must = ("xy", "mustselect", "x");
    let mut refused = stage(&[NONE, must, NONE]);
    for tokens in [["帽子", "x", "0"], ["帽子", "", "0"]] {
        let applied = refused.bind(&tokens);
        assert_eq!(
            applied[0].result,
            NamedBindResult::MustSelectKept { id: 1010 }
        );
        assert!(!refused.notes().contains('x'), "{}", refused.notes());
    }
    assert_eq!(refused.worn(), ["", "x", ""]);

    for tokens in [["帽子", "x", "0"], ["帽子", "", "0"]] {
        for seats in [[NONE, must, ("x", "", "x")], [NONE, ("x", "", "x"), must]] {
            let mut taken = stage(&seats);
            let applied = taken.bind(&tokens);
            let result = &applied[0].result;
            assert!(
                matches!(result, NamedBindResult::Applied { .. }),
                "{result:?}"
            );
            assert!(taken.notes().contains("-x"), "{}", taken.notes());
        }
    }
}

/// 断られたかどうかは、全部の表を見てからパーツごとに決める。断られた所のほかに着ていない所が在っても、
/// どこも変わらなければ前の控えが残り、どこかで外れれば控える。パーツ名を書かない形でも同じ。
#[test]
fn a_refusal_is_judged_per_part_over_every_table() {
    let (must, loose) = (("x", "mustselect", ""), ("xy", "", ""));
    for tokens in [["帽子", "x", "0"], ["帽子", "", "0"]] {
        for (seats, loose_x) in [([must, loose], 2010), ([loose, must], 1010)] {
            for taken in [false, true] {
                let at = format!("{tokens:?} {seats:?} {taken}");
                let mut stage = stage(&[NONE, seats[0], seats[1], ("z", "", "")]);
                stage.bind(&["帽子", "x", "1"]);
                if !taken {
                    stage.states.apply_bind(&stage.scope, loose_x, false);
                }
                stage.show(300);
                assert_eq!(stage.notes(), "-y +x", "{at}");

                let applied = stage.bind(&tokens);
                let row = applied.iter().find(|a| a.part == "x").expect("x の行");
                let refused = matches!(row.result, NamedBindResult::MustSelectKept { .. });
                assert_eq!(refused, !taken, "{at}: {row:?}");
                let note = if taken { "-x" } else { "+x" };
                assert!(stage.notes().contains(note), "{at}: {}", stage.notes());

                assert_eq!(stage.flip("x"), taken, "{at}");
                let worn = stage.worn();
                let (must_seat, loose_seat) = match loose_x {
                    2010 => (1, 2),
                    _ => (2, 1),
                };
                assert_eq!(worn[must_seat], "x", "{at}");
                assert_eq!(worn[loose_seat], if taken { "x" } else { "" }, "{at}");
            }
        }
    }
}

/// 着ていない `mustselect` のパーツを外す操作は断られたのではないので、今までと同じ結果になり、控える。
#[test]
fn undressing_an_unworn_mustselect_part_is_not_a_refusal() {
    let mut stage = stage(&[NONE, ("xy", "mustselect", "y")]);
    let applied = stage.bind(&["帽子", "x", "0"]);
    let unchanged = NamedBindResult::Applied {
        id: 1010,
        outcome: BindApplyOutcome::Unchanged,
    };
    assert_eq!(applied[0].result, unchanged);
    assert_eq!(stage.notes(), "-x");
    assert_eq!(stage.worn(), ["", "y"]);
}

/// 差し替えと、スコープを捨てる時に、控えも消える。
#[test]
fn notes_are_dropped_with_the_shell_and_the_scope() {
    let seats = [NONE, ("x", "", "")];
    let mut swapped = stage(&seats);
    swapped.bind(&["帽子", "x", "1"]);
    let same = swapped.states.binds().clone();
    swapped.states.rebase_shell(same);
    assert_eq!(
        (swapped.notes(), swapped.worn()),
        (String::new(), vec![String::new(); 2])
    );
    assert!(swapped.flip("x"), "控えが無いので着ける");

    let mut left = stage(&seats);
    left.bind(&["帽子", "x", "1"]);
    left.states.retain_scopes(&Default::default());
    assert_eq!(left.notes(), "");
}

/// 何も変えなかった操作は、名前を控えても、着ている組の写しは「既定のまま」。
#[test]
fn a_note_alone_leaves_the_worn_copy_at_the_default() {
    let mut stage = stage(&[NONE, ("x", "", "x")]);
    let copy = stage.states.worn_copy();
    stage.bind(&["帽子", "x", "1"]);
    assert_eq!(stage.notes(), "+x");
    let other = ActorKey::from("1");
    stage.states.apply_bind(&other, 1010, false);
    assert!(copy.get(&other).is_some());
    assert_eq!(copy.get(&stage.scope), None);
    stage.bind(&["帽子", "x", "0"]);
    assert!(
        copy.get(&stage.scope)
            .is_some_and(|worn| !worn.contains(1010))
    );
}

/// 書き出しも使う 1 パーツの入口も、指令と同じに当てる。
#[test]
fn the_single_part_entry_reaches_every_lender_too() {
    let seats = [("xy", "", "y"), ("x", "", ""), ("y", "", "y")];
    let [mut entry, mut command] = [stage(&seats), stage(&seats)];
    let Stage {
        states,
        resolver,
        scope,
        ..
    } = &mut entry;
    let result = apply_named_bind(states, resolver, scope, "帽子", "x", true);
    assert_eq!(result, command.bind(&["帽子", "x", "1"])[0].result);
    assert_eq!(entry.worn(), ["x", "x", ""]);
    assert_eq!(entry.notes(), command.notes());
}

/// 着脱を書いた形なら、`\s` の前でも後でも同じ集合になる。
#[test]
fn dressing_before_or_after_the_surface_gives_the_same_set() {
    let seats = [("yx", "", "x"), ("xy", "", "y"), ("zyx", "mustselect", "z")];
    for tokens in [
        ["帽子", "x", "1"],
        ["帽子", "y", "1"],
        ["帽子", "z", "1"],
        ["帽子", "x", "0"],
        ["帽子", "z", "0"],
        ["帽子", "", "1"],
        ["帽子", "", "0"],
    ] {
        for (from, to) in [(0, 100), (100, 200), (200, 0)] {
            let [mut before, mut after] = [stage(&seats), stage(&seats)];
            before.show(from);
            before.bind(&tokens);
            before.show(to);
            after.show(from);
            after.show(to);
            after.bind(&tokens);
            assert_eq!(before.worn(), after.worn(), "{tokens:?} {from}→{to}");
            assert_eq!(before.notes(), after.notes(), "{tokens:?} {from}→{to}");
        }
    }
}

/// 1 つの操作で替わった分は 1 件の指令にまとまり、記録の番号は今の面の鍵になる。
#[test]
fn one_operation_answers_once_with_the_key_of_the_shown_surface() {
    let mut stage = stage(&[("x", "", ""), ("xy", "", ""), ("x", "", "")]);
    stage.show(200);
    for (tokens, ids) in [
        (["帽子", "x", "1"], vec![(2010, true)]),
        (["帽子", "x", "1"], vec![(2010, false)]),
        (["帽子", "y", "1"], vec![(1011, true)]),
        (["帽子", "", "0"], vec![(2010, false), (1011, true)]),
        (["帽子", "", "1"], vec![(2010, true), (1011, true)]),
    ] {
        let applied = stage.bind(&tokens);
        let got: Vec<_> = (applied.iter())
            .map(|a| match &a.result {
                NamedBindResult::Applied { id, outcome } => {
                    (*id, matches!(outcome, BindApplyOutcome::Changed(_)))
                }
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(got, ids, "{tokens:?}");
    }
}

/// 乗っている間だけの着せ替えは、着脱を書かない形では着ていない扱い。
#[test]
fn a_hovered_part_counts_as_not_worn() {
    let mut lent = groups_of(&format!(
        "charset,UTF-8\r\n{}",
        lines("sakura", ("x", "", ""))
    ))
    .remove(&0)
    .expect("表");
    let hover = groups_of("charset,UTF-8\r\nsakura.bindgroup10.hover,頭\r\n");
    lent.hover = hover[&0].hover.clone();
    let lenders = lenders_of(vec![(lent, false)]);
    let own = Default::default();
    let mut stage = Stage {
        states: ScopeStates::new(DefaultBinds::with_lenders(&own, lenders.clone())),
        resolver: BindResolver::with_lenders(&own, lenders),
        scope: ActorKey::from("0"),
        seats: 0,
    };
    stage.show(100);
    stage.states.set_hover(&stage.scope, Some("頭"), at_ms(0));
    assert!(stage.states.current_binds(&stage.scope).contains(1010));
    assert!(stage.flip("x"));
}

/// 今の面の表に無い名前は `debug!` 1 行。在る名前と、どこにも無い名前では出ない。
#[test]
fn a_name_missing_from_the_shown_surface_leaves_one_debug_line() {
    for (surface, tokens, missing) in [
        (100, ["帽子", "x", "1"], ""),
        (0, ["帽子", "x", "1"], ""),
        (200, ["帽子", "x", "1"], "x"),
        (200, ["帽子", "x", "0"], "x"),
        (200, ["帽子", "x", ""], "x"),
        (200, ["帽子", "", "1"], "yx"),
        (200, ["帽子", "", ""], "yx"),
        (100, ["帽子", "", "0"], "yz"),
        (200, ["帽子", "z", "1"], ""),
        (200, ["無い", "x", "1"], ""),
        (200, ["無い", "", "1"], ""),
    ] {
        let at = format!("{surface} {tokens:?}");
        let mut stage = stage(&[("yx", "", ""), ("x", "", ""), ("z", "", "")]);
        stage.show(surface);
        let mut applied = Vec::new();
        let logs = capture_logs(|| applied = stage.bind(&tokens));
        let lines: Vec<_> = (logs.iter())
            .filter(|l| l.contains("bind_not_in_shown_surface"))
            .collect();
        assert_eq!(lines.len(), missing.len(), "{at}: {logs:#?}");
        for (got, part) in lines.iter().zip(missing.chars()) {
            for field in ["DEBUG", "scope=0", "category=帽子", &format!("part={part}")] {
                assert!(got.contains(field), "{at}: {got}");
            }
        }
        // 記録は当てる側では出さず、結果で返す。
        let nowhere = tokens[0] == "無い";
        let results: Vec<_> = applied.iter().map(|a| &a.result).collect();
        assert_eq!(results == [&NamedBindResult::NotFound], nowhere, "{at}");
        if nowhere {
            assert_eq!((stage.notes(), count(&logs, "bind")), (String::new(), 0));
        }
    }
}

/// 今の借りた面に足した着せ替えの名前では `debug!` を出さない（自前が足した分も、相手が足した分も）。
/// 足していない借りた面と、隠れている間の足していない面では出す。
#[test]
fn a_part_added_to_the_shown_lent_surface_leaves_no_debug_line() {
    let table = |hat| groups_of(&format!("charset,UTF-8\r\n{}", lines("sakura", hat)));
    let own = table(("x", "", ""));
    let lent = |hat| (table(hat).remove(&0).expect("表"), false);
    let lenders = lenders_of(vec![lent(NONE), lent(("y", "", "")), lent(NONE)]);
    // 相手 1 の面 100 に、自前が x を、相手 2 が y を足した。
    let writers = [((100, 10), LenderId(0)), ((100, 11), LenderId(2))].into();
    let lenders = Arc::new(
        Arc::into_inner(lenders)
            .expect("1 つ")
            .with_writers(writers),
    );
    for (surface, missing) in [(100, 0), (300, 2)] {
        for hidden in [false, true] {
            let mut stage = Stage {
                states: ScopeStates::new(DefaultBinds::with_lenders(&own, lenders.clone())),
                resolver: BindResolver::with_lenders(&own, lenders.clone()),
                scope: ActorKey::from("0"),
                seats: 4,
            };
            stage.show(surface);
            if hidden {
                stage.hide();
            }
            for tokens in [["", "1"], ["", "0"], ["", ""]] {
                let logs = capture_logs(|| {
                    stage.bind(&["帽子", tokens[0], tokens[1]]);
                });
                let lines = count(&logs, "bind_not_in_shown_surface");
                assert_eq!(lines, missing, "{surface} {hidden} {tokens:?}: {logs:#?}");
            }
            let logs = capture_logs(|| {
                stage.bind(&["帽子", "x", "1"]);
                stage.bind(&["帽子", "y", "1"]);
            });
            let lines = count(&logs, "bind_not_in_shown_surface");
            assert_eq!(lines, missing, "{surface} {hidden}: {logs:#?}");
            assert_eq!(stage.worn(), ["x", "", "y", ""]);
        }
    }
}

/// 借り口が 1 つも無ければ、控えも `debug!` も作らない。
#[test]
fn a_shell_without_lenders_keeps_no_notes() {
    let own = groups_of(&format!(
        "charset,UTF-8\r\n{}",
        lines("sakura", ("xy", "", ""))
    ));
    let mut stage = Stage {
        states: ScopeStates::new(DefaultBinds::from_groups(&own)),
        resolver: BindResolver::from_groups(&own),
        scope: ActorKey::from("0"),
        seats: 1,
    };
    stage.show(0);
    let logs = capture_logs(|| {
        stage.bind(&["帽子", "x", "1"]);
        stage.bind(&["帽子", "y"]);
        stage.bind(&["帽子", "", ""]);
        stage.bind(&["帽子", "無い"]);
    });
    assert_eq!(stage.worn(), ["y"]);
    assert_eq!(stage.notes(), "");
    assert_eq!(count(&logs, "bind_not_in_shown_surface"), 0, "{logs:#?}");
}
