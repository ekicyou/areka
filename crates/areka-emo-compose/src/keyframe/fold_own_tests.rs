//! サーフェス自身の参照のまとめと、記録を 1 行 1 件にすることのテスト。

use super::tests::{
    Assigned, LENDER, OWN, Record, applied, assign, assign_lent, brace, key, origin,
};
use super::*;

use areka_parsers::shell::parse_all;

use super::super::applied::{CopiedBraces, KeyframeSource, MAX_EXPANDED_NAMES};
use super::super::issue::{KeyframeFault as F, UnusableReason};

const PATTERN: &str = "animation10.pattern0,overlay,1,0,0,0";

fn def(name: &str) -> String {
    brace(
        &format!("keyframe.{name}"),
        &["target,alpha", "time,1s", "frame,0%,0"],
    )
}

fn twice(names: &[&str]) -> F {
    F::AppliedTwice(names.iter().map(|name| name.to_string()).collect())
}

fn own(found: &SurfaceKeyframes) -> &Arc<TargetKeyframes> {
    found.own.as_ref().unwrap()
}

/// 種類が `fault` の記録の（行の番号, 一番小さいサーフェスと個数）。
fn only(found: &Assigned, fault: F) -> Vec<(usize, Option<(u32, u32)>)> {
    let records = found.records().into_iter();
    let same = records.filter(|(_, _, other, _)| *other == fault);
    same.map(|(_, line, _, surfaces)| (line, surfaces))
        .collect()
}

/// 割り当ての前に、上限まで残り `left` にする定義と element の行。行は `surface99` に書く。
fn spend_all_but(left: usize) -> String {
    let wide = ",hop".repeat(MAX_EXPANDED_NAMES - left - 1);
    brace("keyframe.wide", &[&format!("keyframe{wide}")])
        + &brace("surface99", &["element0,overlay,a.png,0,0,--keyframe,wide"])
}

/// `spend_all_but` の行の記録。
fn wide_record() -> Record {
    (OWN, 7, twice(&["hop"]), None)
}

#[test]
fn own_rows_join_across_braces_in_the_order_they_are_read() {
    let first = "keyframe,hop,A,--delay,1s,--transform-origin,1px,1px";
    let second = "keyframe,B";
    let third = "keyframe,A,--transform-origin,3px,3px";
    let text = def("A")
        + &def("B")
        + &brace("surface.append9", &[second])
        + &brace("surface0", &[first])
        + &brace("surface0,1", &[second])
        + &brace("surface.append0", &[third]);
    let found = assign(&text);
    let target = own(found.surface(0));
    assert_eq!(applied(target), ["hop", "B", "A"]);
    let delays = target.applied.iter().map(|one| one.options().delay);
    let delayed: Vec<_> = delays.map(|delay| delay.is_some()).collect();
    assert_eq!(delayed, [true, false, false]);
    assert_eq!(target.transform_origin, origin(3.0));
    assert_eq!(applied(own(found.surface(1))), ["B"]);
    assert_eq!(found.keyframes.surface(9), None);
    assert_eq!(
        found.records(),
        [
            (OWN, 19, twice(&["A"]), Some((0, 1))),
            (OWN, 19, F::OriginOverridden, Some((0, 1))),
        ]
    );
}

#[test]
fn surfaces_with_the_same_braces_share_one_value() {
    let text = brace("surface0-99", &["keyframe,hop"])
        + &brace("surface50-99", &["element0,overlay,a.png,0,0"])
        + &brace("surface.append50-99", &["keyframe,swing,hop"])
        + &brace("surface200", &["keyframe,hop"]);
    let found = assign(&text);
    let [low, high, alone] = [0, 50, 200].map(|id| own(found.surface(id)));
    for id in 0..100 {
        let shared = if id < 50 { low } else { high };
        assert!(Arc::ptr_eq(own(found.surface(id)), shared), "{id}");
    }
    assert_eq!(
        (applied(low), applied(high)),
        (vec!["hop"], vec!["swing", "hop"])
    );
    assert!(!Arc::ptr_eq(low, alone));
    assert_eq!(low, alone);
    assert_eq!(found.records(), [(OWN, 3, twice(&["hop"]), Some((50, 50)))]);
}

#[test]
fn a_number_listed_twice_takes_the_rows_once_also_when_lent() {
    let text = brace(
        "surface0,1,0",
        &[
            "keyframe,hop,--transform-origin,1px,1px",
            "element0,overlay,a.png,0,0,--name,腕",
        ],
    );
    for found in [assign(&text), assign_lent("", &text)] {
        assert_eq!(found.records(), []);
        assert_eq!(applied(own(found.surface(0))), ["hop"]);
        assert!(Arc::ptr_eq(own(found.surface(0)), own(found.surface(1))));
        assert_eq!(
            found.surface(0).elements[&key(0, 0)].name.as_deref(),
            Some("腕")
        );
    }
}

#[test]
fn repeats_inside_a_row_and_between_braces_are_one_record_with_the_uncut_names_told_apart() {
    let head = "x".repeat(64);
    let cut = format!("{head}…");
    let [x1, x2] = ["1", "2"].map(|tail| format!("{head}{tail}"));
    let row = format!("keyframe,A,A,{x1},--keyframe,{x1},{x2}");
    let text = def("A")
        + &def(&x1)
        + &def(&x2)
        + &brace("surface0-9", &[&row])
        + &brace("surface.append5", &[&format!("keyframe,{x2}")])
        + &brace("surface.append6-7", &[&format!("keyframe,{x1},A")]);
    let found = assign(&text);
    assert_eq!(
        found.records(),
        [(OWN, 21, twice(&["A", &cut, &cut]), None)]
    );
    assert_eq!(applied(own(found.surface(5))), ["A", &*x1, &*x2]);
}

#[test]
fn a_repeat_inside_a_row_alone_stays_the_record_of_the_reading() {
    let row = "keyframe,hop,--keyframe,hop,swing";
    let text = brace("surface0-9", &[row, "keyframe,swing,--rate,x"]);
    let found = assign(&text);
    let twice = twice(&["hop", "swing"]);
    let unreadable = F::OptionUnreadable(vec!["--rate".to_string()]);
    assert_eq!(
        found.records(),
        [(OWN, 3, twice, None), (OWN, 4, unreadable, None)]
    );
}

#[test]
fn a_row_that_loses_different_names_in_different_surfaces_lists_them_all() {
    let text = brace("surface0-9", &["keyframe,hop,swing"])
        + &brace("surface.append4-6", &["keyframe,swing"])
        + &brace("surface.append2-3,6", &["keyframe,hop"]);
    let found = assign(&text);
    assert_eq!(
        found.records(),
        [(OWN, 3, twice(&["hop", "swing"]), Some((2, 5)))]
    );
}

#[test]
fn an_origin_is_recorded_once_for_every_surface_where_a_later_one_wins() {
    let at = |px: u32| format!("keyframe,hop,--transform-origin,{px}px,{px}px");
    let plain = "keyframe,--transform-origin,0px,0px";
    let text = brace("surface0-9", &[plain, &at(1), "keyframe,swing"])
        + &brace("surface.append3-4", &[&at(2)])
        + &brace("surface.append8", &["keyframe,swing"]);
    let found = assign(&text);
    for (id, px) in [(0, 1.0), (3, 2.0), (8, 1.0)] {
        assert_eq!(own(found.surface(id)).transform_origin, origin(px));
    }
    assert_eq!(
        only(&found, F::OriginOverridden),
        [(3, Some((0, 10))), (4, Some((3, 2)))]
    );
}

#[test]
fn a_column_over_the_limit_loses_its_references_but_keeps_the_origin() {
    // 読む段で 5、割り当ての後に 5 使う。
    let rows = |left: usize| {
        spend_all_but(left)
            + &brace(
                "surface0-9",
                &[
                    "keyframe,hop,--transform-origin,1px,1px",
                    "keyframe,--transform-origin,2px,2px",
                    "keyframe,swing,hop",
                ],
            )
            + &brace("surface.append5", &["keyframe,hop,swing"])
    };
    let used = assign(&rows(5 + 3 + 5));
    assert_eq!(applied(own(used.surface(0))), ["swing", "hop"]);
    assert_eq!(applied(own(used.surface(5))), ["hop", "swing"]);
    assert_eq!(only(&used, F::TooManyApplied), []);

    let over = assign(&rows(5 + 3 + 4));
    assert_eq!(own(over.surface(0)), own(used.surface(0)));
    let left = own(over.surface(5));
    assert_eq!(
        (applied(left), left.transform_origin),
        (vec![], origin(2.0))
    );
    let one = Some((5, 1));
    assert_eq!(
        only(&over, F::TooManyApplied),
        [(11, one), (12, one), (13, one), (17, one)]
    );
    let mut others = over.records();
    others.retain(|(_, _, fault, _)| *fault != F::TooManyApplied);
    assert_eq!(
        others,
        [
            wide_record(),
            (OWN, 11, twice(&["hop"]), Some((0, 9))),
            (OWN, 11, F::OriginOverridden, Some((0, 10))),
            (OWN, 12, F::NamelessKeyframe, None),
        ]
    );
}

#[test]
fn columns_spend_the_limit_from_the_smallest_surface_and_once_for_all_that_share() {
    // 読む段で 5、列 1 つに 2 か 1 使う。
    let text = spend_all_but(5 + 2 + 1)
        + &brace("surface7-90", &["keyframe,hop,swing"])
        + &brace("surface3,95", &["keyframe,swing,hop"])
        + &brace("surface91", &["keyframe,hop"]);
    let found = assign(&text);
    let names = [3, 95, 91].map(|id| applied(own(found.surface(id))));
    assert_eq!(
        names,
        [vec!["swing", "hop"], vec!["swing", "hop"], vec!["hop"]]
    );
    assert!((7..=90).all(|id| found.keyframes.surface(id).is_none()));
    assert_eq!(
        found.records(),
        [wide_record(), (OWN, 11, F::TooManyApplied, Some((7, 84))),]
    );
}

#[test]
fn a_row_refused_in_both_stages_is_one_record() {
    let text = spend_all_but(6)
        + &brace(
            "surface0-9",
            &[
                "keyframe,wide,--transform-origin,1px,1px",
                "keyframe,hop,swing",
            ],
        )
        + &brace("surface.append0-9", &["keyframe,swing,hop"]);
    let found = assign(&text);
    let target = own(found.surface(0));
    assert_eq!(
        (applied(target), target.transform_origin),
        (vec![], origin(1.0))
    );
    let all = Some((0, 10));
    assert_eq!(
        only(&found, F::TooManyApplied),
        [(11, None), (12, all), (16, all)]
    );
}

#[test]
fn a_lender_that_uses_up_the_limit_leaves_the_own_rows_alone() {
    let wide = ",hop".repeat(MAX_EXPANDED_NAMES - 2);
    let lent = brace("keyframe.wide", &[&format!("keyframe{wide}")])
        + &brace("surface0", &["element0,overlay,a.png,0,0,--keyframe,wide"]);
    let found = assign_lent(&brace("surface5", &["keyframe,hop"]), &lent);
    assert_eq!(applied(own(found.surface(5))), ["hop"]);
    assert_eq!(applied(found.element(0, 0, 0)), ["hop"]);
    assert_eq!(found.records(), [(LENDER, 7, twice(&["hop"]), None)]);
}

#[test]
fn own_columns_take_their_share_of_the_limit_before_lent_ones() {
    // 読む段で自前が 1、相手が 2 使う。割り当ての後に自前が 1、相手が 2 要る。
    let own_text = |left| spend_all_but(left) + &brace("surface5", &["keyframe,hop"]);
    let lent = brace("surface0", &["keyframe,swing,hop"]);
    let fits = assign_lent(&own_text(1 + 2 + 1 + 2), &lent);
    assert_eq!(applied(own(fits.surface(0))), ["swing", "hop"]);
    assert_eq!(applied(own(fits.surface(5))), ["hop"]);
    assert_eq!(fits.records(), [wide_record()]);

    let over = assign_lent(&own_text(1 + 2 + 1 + 1), &lent);
    assert!(over.keyframes.surface(0).is_none());
    assert_eq!(applied(own(over.surface(5))), ["hop"]);
    let refused = (LENDER, 3, F::TooManyApplied, Some((0, 1)));
    assert_eq!(over.records(), [wide_record(), refused]);
}

#[test]
fn lent_columns_share_what_is_left_from_the_smallest_surface() {
    // 読む段で相手が 3 使い、残りの 2 は小さい方のサーフェスだけで無くなる。
    let lent = brace("surface0", &["keyframe,swing,hop"]) + &brace("surface1", &["keyframe,hop"]);
    let found = assign_lent(&spend_all_but(3 + 2), &lent);
    assert_eq!(applied(own(found.surface(0))), ["swing", "hop"]);
    assert!(found.keyframes.surface(1).is_none());
    let refused = (LENDER, 7, F::TooManyApplied, Some((1, 1)));
    assert_eq!(found.records(), [wide_record(), refused]);
}

#[test]
fn a_column_with_both_shells_loses_only_the_part_that_does_not_fit() {
    let own_text = |left, rows: &[&str]| spend_all_but(left) + &brace("surface.append0", rows);
    let lent = brace("surface0", &["keyframe,swing,--transform-origin,1px,1px"]);
    let shown = |found: &Assigned| {
        let target = own(found.surface(0));
        let names = applied(target).join("|");
        (names, target.transform_origin)
    };

    let found = assign_lent(&own_text(1 + 1 + 1, &["keyframe,hop"]), &lent);
    assert_eq!(shown(&found), ("hop".to_string(), origin(1.0)));
    let one = Some((0, 1));
    assert_eq!(
        found.records(),
        [wide_record(), (LENDER, 3, F::TooManyApplied, one)]
    );

    // 自前の行は 3 要るのに、自前の残りは 2 しか無い。相手の行は、合計の残りの 1 に収まる。
    let rows = ["keyframe,hop", "keyframe,swing,hop"];
    let found = assign_lent(&own_text(3 + 1 + 1, &rows), &lent);
    assert_eq!(shown(&found), ("swing".to_string(), origin(1.0)));
    let refused = |line| (OWN, line, F::TooManyApplied, one);
    assert_eq!(found.records(), [wide_record(), refused(11), refused(12)]);
}

#[test]
fn the_same_name_from_two_shells_is_not_applied_twice() {
    let lent = def("hop1") + &brace("surface0-1", &["keyframe,hop1,hop"]);
    let own_text = def("hop1") + &brace("surface.append0", &["keyframe,hop1"]);
    let found = assign_lent(&own_text, &lent);
    let both = own(found.surface(0));
    assert_eq!(applied(both), ["hop1", "hop", "hop1"]);
    let shells: Vec<_> = both.applied.iter().map(|one| one.def().shell).collect();
    assert_eq!(shells, [Some(LENDER), None, Some(OWN)]);
    assert_eq!(found.records(), []);

    let own_text = brace(
        "surface.append0",
        &["keyframe,hop,--transform-origin,1px,1px"],
    );
    let found = assign_lent(&own_text, &lent);
    assert_eq!(applied(own(found.surface(0))), ["hop1", "hop"]);
    assert_eq!(
        found.records(),
        [(LENDER, 9, twice(&["hop"]), Some((0, 1)))]
    );
}

#[test]
fn a_lent_shell_reads_the_same_as_on_its_own() {
    let row = "element0,overlay,a.png,0,0,--name,腕,--keyframe,A,hop";
    let animation = [
        PATTERN,
        "animation10.name,腕",
        "animation10.keyframe,A,--keyframe,A",
    ];
    let text = def("A")
        + &brace("surface0,0,3-9", &[row, "keyframe,A,無"])
        + &brace("surface.append0-5", &[row, "keyframe,A", animation[0]])
        + &brace("surface8", &animation);
    let [alone, lent] = [assign(&text), assign_lent("", &text)];
    let mut records = lent.records();
    assert!(records.len() > 4);
    for (shell, ..) in &mut records {
        assert_eq!(std::mem::replace(shell, OWN), LENDER);
    }
    assert_eq!(records, alone.records());
    let shape = |found: &Assigned| -> Vec<_> {
        let of = |target: &TargetKeyframes| applied(target).join("|");
        let surfaces = found.keyframes.surfaces();
        surfaces
            .map(|(id, one)| {
                let elements = one.elements.iter();
                let animations = one.animations.iter();
                (
                    id,
                    one.own.as_ref().map(|target| of(target)),
                    elements
                        .map(|(&key, one)| (key, one.name.clone(), of(&one.target)))
                        .collect::<Vec<_>>(),
                    animations
                        .map(|(&id, one)| (id, one.name.clone(), of(&one.target)))
                        .collect::<Vec<_>>(),
                )
            })
            .collect()
    };
    assert_eq!(shape(&lent), shape(&alone));
}

#[test]
fn an_animation_named_like_an_element_keeps_its_name_and_is_recorded_once() {
    let animation = brace("surface0-99", &[PATTERN, "animation10.name,腕"]);
    let later = brace("surface.append100", &[PATTERN, "animation10.name,腕"]);
    let element = "element0,overlay,a.png,0,0,--name,腕";
    let text = animation.clone()
        + &brace("surface.append20-29,40,25", &[element])
        + &brace(
            "surface100",
            &[element, "element1,overlay,b.png,0,0,--name,足"],
        )
        + &later
        + &brace("surface.append0-100", &[PATTERN, "animation10.name,足"]);
    let found = assign(&text);
    let shared = F::NameSharedWithAnimation("腕".to_string());
    assert_eq!(
        found.records(),
        [
            (OWN, 4, shared.clone(), Some((20, 11))),
            (OWN, 18, shared, Some((100, 1))),
        ]
    );
    for id in [19, 20, 100] {
        let name = found.surface(id).animations[&10].name.as_deref();
        assert_eq!(name, Some("腕"));
    }
    let lent = assign_lent(&brace("surface.append1", &[element]), &animation);
    assert!(matches!(
        lent.records()[..],
        [(LENDER, 4, F::NameSharedWithAnimation(_), Some((1, 1)))]
    ));
}

#[test]
fn surfaces_and_animations_with_nothing_left_are_not_in_the_table() {
    let text = brace("surface0", &["keyframe,無"])
        + &brace("surface1", &[PATTERN, "animation10.keyframe,無"])
        + &brace("surface2", &["element0,overlay,a.png,0,0"])
        + &brace(
            "surface3",
            &[
                PATTERN,
                "animation10.keyframe,無",
                "animation11.pattern0,overlay,1,0,0,0",
                "animation11.keyframe,--transform-origin,1px,1px",
                "animation12.pattern0,overlay,1,0,0,0",
                "animation12.name,帽子",
            ],
        )
        + &brace("surface4", &["keyframe,--transform-origin,1px,1px"]);
    let found = assign(&text);
    let ids: Vec<_> = found.keyframes.surfaces().map(|(id, _)| id).collect();
    assert_eq!(ids, [3, 4]);
    assert_eq!(found.keyframes.surface(1), None);
    let kept: Vec<_> = found.surface(3).animations.keys().copied().collect();
    assert_eq!((kept, &found.surface(3).own), (vec![11, 12], &None));
    assert_eq!(own(found.surface(4)).transform_origin, origin(1.0));
}

#[test]
fn an_animation_with_nothing_left_still_holds_its_number() {
    let text = brace("surface0", &[PATTERN, "animation10.keyframe,無"])
        + &brace("surface.append0", &[PATTERN, "animation10.name,後"]);
    assert_eq!(assign(&text).keyframes.surface(0), None);
}

#[test]
fn definition_records_come_back_without_any_reference_row() {
    let text = parse_all("keyframe.bad\n{\ntime,1s\n}\nsurface0\n{\n}\nkeyframe.\n{\n}\n");
    let source = KeyframeSource {
        text: &text.keyframes,
        shell: &text.shell,
    };
    let reading = KeyframeReading::new(&[source], CopiedBraces::default());
    assert!(reading.fold().is_none());
    let (keyframes, issues) = reading.finish(None);
    let found: Vec<_> = issues
        .iter()
        .map(|issue| (issue.row.line, &issue.fault))
        .collect();
    assert_eq!(
        found,
        [
            (1, &F::Unusable(UnusableReason::NoTarget)),
            (8, &F::EmptyName)
        ]
    );
    assert!(keyframes.table().get("bad").is_some());
    assert_eq!(keyframes.surfaces().count(), 0);
}

#[test]
fn a_table_is_found_by_the_shell_that_wrote_it() {
    let found = assign_lent(&def("A"), &(def("B") + &brace("surface0", &["keyframe,B"])));
    let has = |table: &KeyframeTable| ["A", "B", "hop"].map(|name| table.get(name).is_some());
    assert_eq!(has(found.keyframes.table()), [true, false, true]);
    let tables = [OWN, LENDER, SetId(2)].map(|shell| found.keyframes.table_of(shell).map(has));
    assert_eq!(
        tables,
        [Some([true, false, true]), Some([false, true, true]), None]
    );
    let empty = ShellKeyframes::default();
    assert_eq!(empty.table(), &KeyframeTable::default());
    assert_eq!(
        (empty.table_of(LENDER), empty.surfaces().count()),
        (None, 0)
    );
}

#[test]
fn records_are_in_the_order_of_shells_and_lines_and_the_same_every_time() {
    let row = |name: &str| {
        format!("keyframe,hop,--keyframe,{name},--foo,--bar,--transform-origin,1px,1px")
    };
    let text = brace("surface.append0-40", &["Keyframe,hop", &row("無")])
        + &brace("surface0-50", &[&row("無"), &row("他")])
        + &brace("keyframe.bad", &["time,1s"])
        + &brace("surface.append0-40", &["keyframe,hop"]);
    let text = brace("surface0-40", &[]) + &text;
    let read = || assign_lent(&text, &text);
    let found = read();
    let lines = |shell| -> Vec<_> {
        let of = found.issues.iter().filter(|issue| issue.shell == shell);
        of.map(|issue| issue.row.line).collect()
    };
    let head = [7, 8, 8, 8, 8, 12, 12, 12, 12, 13, 13, 13];
    // 相手の行は自前の行より先に当たるので、最後の 2 行も後に負ける。
    assert_eq!(lines(OWN), [&head[..], &[15]].concat());
    assert_eq!(lines(LENDER), [&head[..], &[13, 15, 21]].concat());
    let shells: Vec<_> = found.issues.iter().map(|issue| issue.shell).collect();
    assert!(shells.is_sorted());
    let unknown = ["--foo", "--bar"].map(str::to_string).to_vec();
    let on_a_row: Vec<_> = found.issues[1..5].iter().map(|i| i.fault.clone()).collect();
    assert_eq!(
        on_a_row,
        [
            F::UnknownOption(unknown),
            F::MissingName(vec!["無".to_string()]),
            twice(&["hop"]),
            F::OriginOverridden,
        ]
    );
    for _ in 0..5 {
        let again = read();
        assert_eq!(again.issues, found.issues);
        assert_eq!(again.keyframes, found.keyframes);
    }
}
