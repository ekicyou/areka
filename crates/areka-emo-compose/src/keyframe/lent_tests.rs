//! 相手のシェルから写したブレスの読み取りのテスト（転記とブレスの対応は手で組む）。

use super::*;

use areka_parsers::shell::{ShellText, parse_all};

use super::super::issue::UnusableReason;
use KeyframeFault as F;

const OWN: SetId = SetId(0);
const LENDER: SetId = SetId(1);
const FARTHER: SetId = SetId(2);

/// `target` が `alpha` で、終わりの値が `end` の定義。
fn def(name: &str, end: &str) -> String {
    format!("keyframe.{name}\n{{\ntarget,alpha\ntime,1s\nframe,100%,{end}\n}}\n")
}

fn brace(heading: &str, rows: &str) -> String {
    format!("{heading}\n{{\n{rows}\n}}\n")
}

fn element(options: &str) -> String {
    format!("element0,overlay,a.png,0,0,{options}")
}

fn from(shell: SetId, at: usize) -> CopiedFrom {
    CopiedFrom { shell, at }
}

/// 写したブレスの対応を（取り込んだ後の位置, 元の位置）で受ける。
fn copied(surfaces: &[(usize, CopiedFrom)], appends: &[(usize, CopiedFrom)]) -> CopiedBraces {
    CopiedBraces {
        surfaces: surfaces.iter().copied().collect(),
        appends: appends.iter().copied().collect(),
    }
}

/// 自前を先頭に並べた文面を読む。
fn reading(texts: &[String], copied: CopiedBraces) -> KeyframeReading {
    let texts: Vec<ShellText> = texts.iter().map(|text| parse_all(text)).collect();
    let sources: Vec<_> = texts
        .iter()
        .map(|text| KeyframeSource {
            text: &text.keyframes,
            shell: &text.shell,
        })
        .collect();
    KeyframeReading::new(&sources, copied)
}

fn issues(reading: &KeyframeReading) -> Vec<(SetId, &str, F)> {
    let issues = reading.issues.iter();
    issues
        .inspect(|issue| assert_eq!(issue.surfaces, None))
        .map(|issue| (issue.shell, &*issue.row.text, issue.fault.clone()))
        .collect()
}

/// 当てる定義の（書いたシェル, 名前）。
fn applied(rows: &[AppliedKeyframe]) -> Vec<(Option<SetId>, &str)> {
    let defs = rows.iter().map(AppliedKeyframe::def);
    defs.map(|def| (def.shell, &*def.name)).collect()
}

/// ブレスの最初の element の行に当てる定義。
fn of_element((_, block): (CopiedFrom, &ReadBlock)) -> Vec<(Option<SetId>, &str)> {
    applied(&block.elements[0].target.applied)
}

#[test]
fn a_row_finds_its_names_in_the_shell_that_wrote_it() {
    let row = element("--keyframe,hop1,only");
    let reading = reading(
        &[
            def("hop1", "10%") + &def("only", "1%") + &brace("surface.append0", &row),
            def("hop1", "20%") + &brace("surface0", &row),
            def("hop1", "30%") + &def("only", "3%") + &brace("surface.append0", &row),
        ],
        copied(&[(0, from(LENDER, 0))], &[(1, from(FARTHER, 0))]),
    );
    let [own, lent, farther] = [
        reading.append(0).unwrap(),
        reading.surface(0).unwrap(),
        reading.append(1).unwrap(),
    ];
    assert_eq!(of_element(own), [(Some(OWN), "hop1"), (Some(OWN), "only")]);
    assert_eq!(of_element(lent), [(Some(LENDER), "hop1")]);
    assert_eq!(
        of_element(farther),
        [(Some(FARTHER), "hop1"), (Some(FARTHER), "only")]
    );
    assert_eq!(
        issues(&reading),
        [(LENDER, &*row, F::MissingName(vec!["only".to_string()]))]
    );

    let tables = reading.tables();
    assert_eq!(tables.len(), 3);
    for (table, (_, block)) in tables.iter().zip([own, lent, farther]) {
        let KeyframeBody::Motion(def) = &table.get("hop1").unwrap().body else {
            panic!("{table:?}");
        };
        assert!(Arc::ptr_eq(def, block.elements[0].target.applied[0].def()));
    }
}

#[test]
fn a_replaced_builtin_reaches_only_the_rows_of_its_own_shell() {
    let row = brace("surface0", &element("--keyframe,hop,swing"));
    let reading = reading(
        &[def("hop", "10%") + &row, def("swing", "20%") + &row],
        copied(&[(1, from(LENDER, 0))], &[]),
    );
    assert_eq!(
        of_element(reading.surface(0).unwrap()),
        [(Some(OWN), "hop"), (None, "swing")]
    );
    assert_eq!(
        of_element(reading.surface(1).unwrap()),
        [(None, "hop"), (Some(LENDER), "swing")]
    );
    assert_eq!(issues(&reading), []);
}

#[test]
fn a_copy_leads_back_to_the_brace_it_was_written_in() {
    let named = |name: &str| element(&format!("--name,{name}"));
    let braces = |heading: &str, names: &[&str]| -> String {
        names
            .iter()
            .map(|name| brace(heading, &named(name)))
            .collect()
    };
    let reading = reading(
        &[
            braces("surface0", &["自0", "自1"]) + &braces("surface.append0", &["自追0"]),
            braces("surface0", &["相0", "相1", "相2", "相3"])
                + &braces("surface.append0", &["相追0", "相追1", "相追2"]),
        ],
        copied(
            &[
                (2, from(LENDER, 3)),
                (3, from(LENDER, 0)),
                (5, from(LENDER, 3)),
            ],
            &[(1, from(LENDER, 2)), (2, from(LENDER, 1))],
        ),
    );
    let found = |(from, block): (CopiedFrom, &ReadBlock)| {
        let name = block.elements[0].name.as_deref().unwrap();
        (from, name.to_string())
    };
    let surfaces: Vec<_> = (0..7).map(|at| reading.surface(at).map(found)).collect();
    let is = |shell, at, name: &str| Some((from(shell, at), name.to_string()));
    assert_eq!(
        surfaces,
        [
            is(OWN, 0, "自0"),
            is(OWN, 1, "自1"),
            is(LENDER, 3, "相3"),
            is(LENDER, 0, "相0"),
            // 絵のために作ったブレスは、元の行が無い。
            None,
            is(LENDER, 3, "相3"),
            None,
        ]
    );
    let appends: Vec<_> = (0..4).map(|at| reading.append(at).map(found)).collect();
    assert_eq!(
        appends,
        [
            is(OWN, 0, "自追0"),
            is(LENDER, 2, "相追2"),
            is(LENDER, 1, "相追1"),
            None,
        ]
    );
    let read: Vec<_> = reading.surfaces.keys().copied().collect();
    assert_eq!(
        read,
        [from(OWN, 0), from(OWN, 1), from(LENDER, 0), from(LENDER, 3)]
    );
    let read: Vec<_> = reading.appends.keys().copied().collect();
    assert_eq!(read, [from(OWN, 0), from(LENDER, 1), from(LENDER, 2)]);
}

#[test]
fn whether_an_animation_has_a_pattern_is_seen_in_the_brace_it_was_written_in() {
    const PATTERN: &str = "animation10.pattern0,overlay,1,0,0,0\n";
    let row = "animation10.keyframe,hop";
    let reading = reading(
        &[
            brace("surface0", PATTERN),
            brace("surface0", row) + &brace("surface1", &format!("{PATTERN}{row}")),
        ],
        copied(&[(1, from(LENDER, 1)), (2, from(LENDER, 0))], &[]),
    );
    let animations = |at| {
        let (_, block) = reading.surface(at).unwrap();
        block.animations.keys().copied().collect::<Vec<_>>()
    };
    assert_eq!((animations(1), animations(2)), (vec![10], vec![]));
    assert_eq!(issues(&reading), [(LENDER, row, F::NoPattern)]);
}

#[test]
fn a_brace_copied_a_hundred_times_is_read_once() {
    let row = element("--keyframe,無,hop");
    let copies: Vec<_> = (1..=100).map(|at| (at, from(LENDER, 0))).collect();
    let reading = reading(
        &[
            brace("surface0", &element("--name,腕")),
            brace("surface0", &row),
        ],
        copied(&copies, &copies),
    );
    assert_eq!(
        issues(&reading),
        [(LENDER, &*row, F::MissingName(vec!["無".to_string()]))]
    );
    assert_eq!(reading.expanded.accepted, 2);
    let blocks = copies.iter().map(|&(at, _)| reading.surface(at).unwrap().1);
    let first = &reading.surfaces[&from(LENDER, 0)];
    assert_eq!(
        blocks.filter(|&block| std::ptr::eq(block, first)).count(),
        100
    );
}

#[test]
fn a_brace_nobody_copied_spends_nothing_but_loose_rows_are_still_recorded() {
    let wide = ",hop".repeat(MAX_EXPANDED_NAMES - 2);
    let balloon = "element1,balloon,箱,0,0,--name,腕";
    let unused = format!("{}\n{balloon}\nKeyframe,A", element("--keyframe,wide,無"));
    let used = element("--keyframe,hop");
    let reading = reading(
        &[
            String::new(),
            format!("keyframe.wide\n{{\nkeyframe{wide}\n}}\nkeyframe.bad\n{{\ntime,1s\n}}\n")
                + &brace("surface0", &unused)
                + &brace("surface1", &used)
                + &brace("surface.append1", &unused),
        ],
        copied(&[(0, from(LENDER, 1))], &[]),
    );
    assert_eq!(reading.expanded.accepted, 1);
    assert!(reading.appends.is_empty());
    assert_eq!(of_element(reading.surface(0).unwrap()), [(None, "hop")]);
    assert_eq!(
        issues(&reading),
        [
            (
                LENDER,
                "keyframe.bad",
                F::Unusable(UnusableReason::NoTarget)
            ),
            (LENDER, balloon, F::OnBalloon),
            (LENDER, balloon, F::OnBalloon),
            (LENDER, "Keyframe,A", F::RowNotLowercase),
            (LENDER, "Keyframe,A", F::RowNotLowercase),
        ]
    );
}

#[test]
fn the_limit_is_spent_by_the_own_shell_first_and_then_by_each_lender() {
    let half = ",hop".repeat(MAX_EXPANDED_NAMES / 2 - 1);
    let half = format!("keyframe.half\n{{\nkeyframe{half}\n}}\n");
    let row = element("--name,腕,--keyframe,half");
    let small = "keyframe,hop";
    let text = |heading| half.clone() + &brace(heading, &format!("{row}\n{small}"));
    // 写した先の位置は、相手 2 を相手 1 より前に、相手を自前より前に置く。
    let lent = copied(&[(0, from(FARTHER, 0)), (1, from(LENDER, 0))], &[]);
    let own_rows = format!("{row}\n{}", element("--keyframe,half"));
    let filled = reading(
        &[
            half.clone() + &brace("surface.append0", &own_rows),
            text("surface0"),
        ],
        copied(&[(0, from(LENDER, 0))], &[]),
    );
    let refused = |reading: &KeyframeReading| -> Vec<_> {
        let issues = issues(reading).into_iter();
        issues
            .filter(|(_, _, fault)| *fault == F::TooManyApplied)
            .map(|(shell, row, _)| (shell, row.to_string()))
            .collect()
    };
    assert_eq!(
        refused(&filled),
        [(LENDER, row.clone()), (LENDER, small.to_string())]
    );
    let (_, lost) = filled.surface(0).unwrap();
    assert_eq!(lost.elements[0].name.as_deref(), Some("腕"));
    assert_eq!(filled.expanded.accepted, MAX_EXPANDED_NAMES);

    let shared = reading(
        &[
            half.clone() + &brace("surface.append0", &row),
            text("surface0"),
            text("surface0"),
        ],
        lent,
    );
    assert_eq!(
        refused(&shared),
        [
            (LENDER, small.to_string()),
            (FARTHER, row.clone()),
            (FARTHER, small.to_string()),
        ]
    );
}

#[test]
fn what_the_own_shell_was_refused_also_counts_against_a_lender() {
    const WIDE: usize = MAX_EXPANDED_NAMES / 4 * 3;
    let wide = ",hop".repeat(WIDE);
    let wide = |name| format!("keyframe.{name}\n{{\nkeyframe{wide}\n}}\n");
    let refused = "keyframe,a,b";
    let (small, plain) = ("keyframe,pair", "keyframe,hop");
    let reading = reading(
        &[
            wide("a") + &wide("b") + &brace("surface0", &format!("{refused}\n{refused}")),
            "keyframe.pair\n{\nkeyframe,hop,swing\n}\n".to_string()
                + &brace("surface0", &format!("{small}\n{plain}")),
        ],
        copied(&[(1, from(LENDER, 0))], &[]),
    );
    assert_eq!(
        issues(&reading),
        [
            (OWN, refused, F::TooManyApplied),
            (OWN, refused, F::TooManyApplied),
            (LENDER, small, F::TooManyApplied),
        ]
    );
    let used = ExpandedNames {
        accepted: 1,
        refused: 2 * (2 + WIDE),
    };
    assert_eq!(reading.expanded, used);
}

#[test]
fn records_name_the_shell_that_wrote_the_row_in_the_order_the_shells_are_read() {
    let texts: Vec<_> = ["自", "一", "二"]
        .iter()
        .map(|name| {
            let row = element(&format!("--keyframe,{name}"));
            format!("keyframe.\n{{\n}}\n{}", brace("surface0", &row))
        })
        .collect();
    let reading = reading(
        &texts,
        copied(&[(1, from(FARTHER, 0)), (2, from(LENDER, 0))], &[]),
    );
    let found: Vec<_> = issues(&reading)
        .into_iter()
        .map(|(shell, _, fault)| (shell, fault))
        .collect();
    let missing = |name: &str| F::MissingName(vec![name.to_string()]);
    assert_eq!(
        found,
        [
            (OWN, F::EmptyName),
            (OWN, missing("自")),
            (LENDER, F::EmptyName),
            (LENDER, missing("一")),
            (FARTHER, F::EmptyName),
            (FARTHER, missing("二")),
        ]
    );
}
