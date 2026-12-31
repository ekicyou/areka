use super::*;

use areka_parsers::shell::parse_all;
use dola::TimeSpan;

use KeyframeFault as F;

use crate::keyframe::{
    Axes, KeyframePoint, KeyframeTarget, KeyframeValue, Length, LengthUnit, read_easing,
};

const SHELL: SetId = SetId(3);

fn braces(text: &str) -> Vec<KeyframeBrace> {
    parse_all(text).keyframes.braces
}

/// 見出しの順に、書いた行を中身にしたブレスを並べる。
fn text(written: &[(&str, &str)]) -> String {
    written
        .iter()
        .map(|(heading, rows)| format!("{heading}\n{{\n{rows}\n}}\n"))
        .collect()
}

/// 記録は (行の番号, 種類) にする。
fn read(text: &str) -> (KeyframeTable, Vec<(usize, F)>) {
    let (table, issues) = KeyframeTable::read(SHELL, &braces(text));
    let issues = issues
        .into_iter()
        .map(|issue| {
            assert_eq!((issue.shell, issue.surfaces), (SHELL, None));
            (issue.row.line, issue.fault)
        })
        .collect();
    (table, issues)
}

fn motion<'a>(table: &'a KeyframeTable, name: &str) -> &'a KeyframeDef {
    match table.get(name) {
        Some(KeyframeEntry {
            body: KeyframeBody::Motion(def),
            ..
        }) => def,
        other => panic!("{name}: {other:?}"),
    }
}

fn points(def: &KeyframeDef) -> Vec<(f64, KeyframeValue)> {
    let pair = |point: &KeyframePoint| (point.offset, point.value.clone());
    def.points.iter().map(pair).collect()
}

/// 点の形を、書いた綴りの並びと比べる。
fn assert_easings(def: &KeyframeDef, written: &[Option<&str>]) {
    let easings: Vec<_> = def
        .points
        .iter()
        .map(|point| point.easing.clone())
        .collect();
    let expected: Vec<_> = written
        .iter()
        .map(|name| name.map(|name| read_easing(name).unwrap()))
        .collect();
    assert_eq!(easings, expected, "{}", def.name);
}

fn names(table: &KeyframeTable) -> Vec<&str> {
    table.iter().map(|(name, _)| name).collect()
}

const FADE: &str = "target,alpha\ntime,1s\nframe,0%,0";
const TURN: &str = "target,rotate\ntime,2s\nframe,0%,0deg";

#[test]
fn unusable_headings_are_recorded_once_and_define_nothing() {
    for (heading, fault) in [
        ("keyframe.", F::EmptyName),
        ("keyframe.a,b", F::NameHasComma),
        ("keyframe.[a,b]", F::NameHasComma),
        ("keyframe.,a", F::NameHasComma),
        ("keyframe.--a", F::NameStartsWithDashes),
        ("Keyframe.a", F::HeadingNotLowercase),
        ("KEYFRAME.", F::HeadingNotLowercase),
        ("keyframE.a,b", F::HeadingNotLowercase),
        ("keyframe", F::HeadingWithoutName),
        ("Keyframe", F::HeadingWithoutName),
        ("keyframe,a", F::HeadingWithoutName),
        ("Keyframe , a.b", F::HeadingWithoutName),
    ] {
        let (table, issues) = read(&text(&[(heading, "nonsense")]));
        assert_eq!(issues, [(1, fault)], "{heading}");
        assert_eq!(table, KeyframeTable::default(), "{heading}");
    }
}

#[test]
fn names_keep_dots_and_dashes_inside_and_non_ascii_letters() {
    for name in ["a.b", "-a", "a--b", "押す.cursor", "keyframe.a", "A"] {
        let (table, issues) = read(&text(&[(&format!("keyframe.{name}"), FADE)]));
        assert_eq!(issues, [], "{name}");
        let def = motion(&table, name);
        assert_eq!((&*def.name, def.shell), (name, Some(SHELL)));
    }
}

#[test]
fn names_differing_only_in_case_are_different_definitions() {
    let (table, issues) = read(&text(&[("keyframe.a", FADE), ("keyframe.A", TURN)]));
    assert_eq!(issues, []);
    assert_eq!(names(&table), ["A", "a", "hop", "swing"]);
    assert_eq!(motion(&table, "a").target, KeyframeTarget::Alpha);
    assert_eq!(motion(&table, "A").target, KeyframeTarget::Rotate);

    let (table, _) = read(&text(&[("keyframe.Hop", FADE)]));
    assert_eq!(table.get("hop"), KeyframeTable::default().get("hop"));
}

#[test]
fn long_names_differing_only_at_the_end_are_different_definitions() {
    let (a, b) = (
        format!("{}a", "n".repeat(64)),
        format!("{}b", "n".repeat(64)),
    );
    let (table, issues) = read(&text(&[
        (&format!("keyframe.{a}"), FADE),
        (&format!("keyframe.{b}"), TURN),
    ]));
    assert_eq!(issues, []);
    assert_eq!(motion(&table, &a).target, KeyframeTarget::Alpha);
    assert_eq!(motion(&table, &b).target, KeyframeTarget::Rotate);
}

#[test]
fn whitespace_after_the_prefix_is_not_part_of_the_name() {
    let (table, issues) = read(&text(&[("keyframe. a", FADE)]));
    assert_eq!(issues, []);
    assert_eq!(names(&table), ["a", "hop", "swing"]);
}

#[test]
fn the_last_brace_of_a_name_wins_and_earlier_ones_are_not_read() {
    let written = text(&[
        ("keyframe.a", "target,alpha\nnonsense"),
        ("keyframe.b", TURN),
        ("keyframe.a", "nonsense"),
        ("keyframe.a", FADE),
    ]);
    let (table, issues) = read(&written);
    assert_eq!(issues, [(1, F::Replaced), (12, F::Replaced)]);
    assert_eq!(
        motion(&table, "a"),
        motion(&read(&text(&[("keyframe.a", FADE)])).0, "a")
    );
}

#[test]
fn an_unusable_last_brace_does_not_fall_back_to_an_earlier_one() {
    let (table, issues) = read(&text(&[("keyframe.a", FADE), ("keyframe.a", "time,1s")]));
    let reason = UnusableReason::NoTarget;
    assert_eq!(issues, [(1, F::Replaced), (7, F::Unusable(reason))]);
    assert_eq!(
        table.get("a"),
        Some(&KeyframeEntry {
            origin: KeyframeOrigin::Shell,
            body: KeyframeBody::Unusable(reason),
        })
    );
}

#[test]
fn an_unusable_heading_does_not_replace_a_definition() {
    let (table, issues) = read(&text(&[("keyframe.a", FADE), ("Keyframe.a", TURN)]));
    assert_eq!(issues, [(7, F::HeadingNotLowercase)]);
    assert_eq!(motion(&table, "a").target, KeyframeTarget::Alpha);
}

#[test]
fn braces_of_several_texts_are_read_in_the_given_order() {
    let mut all = braces(&text(&[("keyframe.a", FADE)]));
    all.extend(braces(&text(&[("keyframe.a", TURN), ("keyframe.b", FADE)])));
    let (table, issues) = KeyframeTable::read(SHELL, &all);
    let [issue] = &issues[..] else {
        panic!("{issues:?}");
    };
    assert_eq!((&issue.row, &issue.fault), (&all[0].head, &F::Replaced));
    assert_eq!(motion(&table, "a").target, KeyframeTarget::Rotate);
    assert_eq!(motion(&table, "b").target, KeyframeTarget::Alpha);
}

#[test]
fn builtin_definitions_are_there_without_records() {
    let (table, issues) = KeyframeTable::read(SHELL, &[]);
    assert_eq!(issues, []);
    assert_eq!(table, KeyframeTable::default());
    assert_eq!(names(&table), ["hop", "swing"]);
    assert_eq!(table.get("nothing"), None);
    for name in ["hop", "swing"] {
        assert_eq!(table.get(name).unwrap().origin, KeyframeOrigin::Builtin);
        let def = motion(&table, name);
        assert_eq!((&*def.name, def.shell), (name, None));
        assert_eq!(def.time, TimeSpan::try_from_secs_f64(0.3).unwrap());
    }

    let hop = motion(&table, "hop");
    assert_eq!(hop.target, KeyframeTarget::Translate(Axes::Y));
    let em = |value| {
        let unit = LengthUnit::Em;
        KeyframeValue::Length(Length { value, unit })
    };
    let px = |value| {
        let unit = LengthUnit::Px;
        KeyframeValue::Length(Length { value, unit })
    };
    assert_eq!(
        points(hop),
        [(0.0, px(0.0)), (0.5, em(-0.3)), (1.0, px(0.0))]
    );
    assert_easings(hop, &[Some("ease-out"), Some("ease-in"), None]);
    let swing = motion(&table, "swing");
    assert_eq!(swing.target, KeyframeTarget::Rotate);
    let degrees = [
        (0.0, 0.0),
        (0.125, 13.0),
        (0.375, -9.0),
        (0.625, 6.0),
        (0.875, -2.0),
        (1.0, 0.0),
    ]
    .map(|(offset, value)| (offset, KeyframeValue::Degrees(value)));
    assert_eq!(points(swing), degrees);
    let shape = Some("ease-in-out");
    assert_easings(swing, &[shape, shape, shape, shape, shape, None]);
}

#[test]
fn the_same_text_in_a_shell_gives_the_same_values_as_the_builtins() {
    let (table, issues) = read(BUILTIN_TEXT);
    assert_eq!(issues, []);
    assert_eq!(names(&table), ["hop", "swing"]);
    for name in ["hop", "swing"] {
        assert_eq!(table.get(name).unwrap().origin, KeyframeOrigin::Shell);
        let written = motion(&table, name);
        assert_eq!(written.shell, Some(SHELL));
        let builtin = KeyframeTable::default();
        let builtin = KeyframeDef {
            shell: Some(SHELL),
            ..motion(&builtin, name).clone()
        };
        assert_eq!(*written, builtin);
    }
}

#[test]
fn a_shell_replaces_only_the_builtin_it_names() {
    let (table, issues) = read(&text(&[("keyframe.hop", FADE)]));
    assert_eq!(issues, []);
    assert_eq!(table.get("hop").unwrap().origin, KeyframeOrigin::Shell);
    assert_eq!(motion(&table, "hop").target, KeyframeTarget::Alpha);
    assert_eq!(table.get("swing"), KeyframeTable::default().get("swing"));
}

#[test]
fn an_unusable_shell_definition_replaces_the_builtin() {
    let (table, issues) = read(&text(&[("keyframe.swing", "target,rotate\ntime,1s")]));
    let reason = UnusableReason::NoPoints;
    assert_eq!(issues, [(1, F::Unusable(reason))]);
    assert_eq!(
        table.get("swing"),
        Some(&KeyframeEntry {
            origin: KeyframeOrigin::Shell,
            body: KeyframeBody::Unusable(reason),
        })
    );
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn def_names(expansion: &Expansion) -> Vec<&str> {
    expansion.defs.iter().map(|def| &*def.name).collect()
}

fn body<'a>(table: &'a KeyframeTable, name: &str) -> &'a KeyframeBody {
    &table.get(name).unwrap().body
}

const NO_NAMES: KeyframeBody = KeyframeBody::Unusable(UnusableReason::NoUsableNames);

#[test]
fn a_composite_gives_the_same_values_as_its_names_written_out() {
    let (table, issues) = read(&text(&[
        ("keyframe.both", "keyframe,turn,fade\nkeyframe,hop"),
        ("keyframe.nest", "keyframe,swing,both,fade"),
        ("keyframe.fade", FADE),
        ("keyframe.turn", TURN),
    ]));
    assert_eq!(issues, []);
    let both = table.expand(&["both"]);
    assert_eq!(both, table.expand(&["turn", "fade", "hop"]));
    assert_eq!(def_names(&both), ["turn", "fade", "hop"]);
    for def in &both.defs {
        assert_eq!(**def, *motion(&table, &def.name));
    }
    let nest = table.expand(&["nest"]);
    assert_eq!(
        nest,
        table.expand(&["swing", "turn", "fade", "hop", "fade"])
    );
    assert_eq!(def_names(&nest), ["swing", "turn", "hop", "fade"]);
    assert_eq!(nest.repeated, ["fade"].map(Arc::from));
    assert!(Arc::ptr_eq(&nest.repeated[0], &nest.defs[3].name));
}

#[test]
fn expansion_reports_the_names_it_did_not_use_in_written_order() {
    let (table, _) = read(&text(&[
        ("keyframe.pair", "keyframe,hop,swing"),
        ("keyframe.bad", "time,1s"),
        ("keyframe.empty", "keyframe,nothing"),
    ]));
    let written = [
        "gone", "hop", "bad", "pair", "HOP", "empty", "pair", "swing", "",
    ];
    let expansion = table.expand(&written);
    assert_eq!(def_names(&expansion), ["hop", "swing"]);
    assert_eq!(expansion.missing, ["gone", "HOP", ""]);
    assert_eq!(expansion.unusable, ["bad", "empty"]);
    assert_eq!(expansion.repeated, ["hop", "pair", "swing"].map(Arc::from));
    assert_eq!(table.expand::<&str>(&[]), Expansion::default());
}

#[test]
fn unknown_and_unusable_names_are_recorded_per_row_and_left_out() {
    let (table, issues) = read(&text(&[
        (
            "keyframe.c",
            "keyframe,x,hop,bad,y\nkeyframe,swing\nkeyframe,z,bad",
        ),
        ("keyframe.bad", "time,1s"),
    ]));
    let expected = [
        (7, F::Unusable(UnusableReason::NoTarget)),
        (3, F::MissingName(owned(&["x", "y"]))),
        (3, F::UnusableName(owned(&["bad"]))),
        (5, F::MissingName(owned(&["z"]))),
        (5, F::UnusableName(owned(&["bad"]))),
    ];
    assert_eq!(issues.len(), expected.len(), "{issues:?}");
    for issue in expected {
        assert!(issues.contains(&issue), "{issue:?}: {issues:?}");
    }
    let kept = KeyframeBody::Composite(vec!["hop".into(), "swing".into()]);
    assert_eq!(*body(&table, "c"), kept);
    assert_eq!(def_names(&table.expand(&["c"])), ["hop", "swing"]);
}

#[test]
fn a_composite_without_usable_names_is_unusable_for_the_ones_that_hold_it() {
    let (table, issues) = read(&text(&[
        ("keyframe.top", "keyframe,mid,hop"),
        ("keyframe.mid", "keyframe,low"),
        ("keyframe.low", "keyframe,nothing"),
        ("keyframe.blank", "keyframe,"),
    ]));
    let unusable = F::Unusable(UnusableReason::NoUsableNames);
    let expected = [
        (3, F::UnusableName(owned(&["mid"]))),
        (5, unusable.clone()),
        (7, F::UnusableName(owned(&["low"]))),
        (9, unusable.clone()),
        (11, F::MissingName(owned(&["nothing"]))),
        (13, unusable),
        (15, F::EmptyNameField),
    ];
    assert_eq!(issues.len(), expected.len(), "{issues:?}");
    for issue in expected {
        assert!(issues.contains(&issue), "{issue:?}: {issues:?}");
    }
    for name in ["mid", "low", "blank"] {
        assert_eq!(*body(&table, name), NO_NAMES, "{name}");
    }
    assert_eq!(def_names(&table.expand(&["top"])), ["hop"]);
}

/// 記録を (見出し, 種類) にして並べる。行の番号は書く順で変わるので使わない。
fn issues_by_heading(written: &[(&str, &str)]) -> (KeyframeTable, Vec<(String, F)>) {
    let (table, issues) = KeyframeTable::read(SHELL, &braces(&text(written)));
    let mut issues: Vec<_> = issues
        .into_iter()
        .map(|issue| (issue.row.heading.to_string(), issue.fault))
        .collect();
    issues.sort_by_key(|issue| format!("{issue:?}"));
    (table, issues)
}

#[test]
fn cycles_are_recorded_the_same_whatever_the_order_of_the_braces() {
    let mut written = [
        ("keyframe.own", "keyframe,hop,own"),
        ("keyframe.a", "keyframe,hop,b"),
        ("keyframe.b", "keyframe,a\nkeyframe,swing,a,a"),
        ("keyframe.outer", "keyframe,a,own"),
        ("keyframe.dead", "keyframe,dead"),
    ];
    let head = |name: &str| format!("keyframe.{name}");
    let cycle = |names: &[&str]| F::CompositeCycle(owned(names));
    let mut expected = vec![
        (head("own"), cycle(&["own"])),
        (head("a"), cycle(&["b"])),
        (head("b"), cycle(&["a"])),
        (head("b"), cycle(&["a", "a"])),
        (head("dead"), cycle(&["dead"])),
        (head("dead"), F::Unusable(UnusableReason::NoUsableNames)),
    ];
    expected.sort_by_key(|issue| format!("{issue:?}"));
    let (first, _) = issues_by_heading(&written);
    for _ in 0..written.len() {
        written.rotate_left(1);
        for _ in 0..2 {
            written.reverse();
            let (table, issues) = issues_by_heading(&written);
            assert_eq!(issues, expected, "{written:?}");
            assert_eq!(table, first, "{written:?}");
        }
    }
    let expand = |name: &str| first.expand(&[name]);
    assert_eq!(def_names(&expand("own")), ["hop"]);
    assert_eq!(def_names(&expand("a")), ["hop", "swing"]);
    assert_eq!(def_names(&expand("b")), ["swing", "hop"]);
    assert_eq!(def_names(&expand("outer")), ["swing", "hop"]);
    assert_eq!(*body(&first, "dead"), NO_NAMES);
}

#[test]
fn a_shell_composite_named_like_a_builtin_returns_to_itself() {
    let (table, issues) = read(&text(&[("keyframe.hop", "keyframe,hop,swing")]));
    assert_eq!(issues, [(3, F::CompositeCycle(owned(&["hop"])))]);
    assert_eq!(table.get("hop").unwrap().origin, KeyframeOrigin::Shell);
    assert_eq!(def_names(&table.expand(&["hop"])), ["swing"]);
}

#[test]
fn ten_thousand_levels_end_in_either_order() {
    const LEVELS: usize = 10_000;
    let mut written: Vec<_> = (0..LEVELS)
        .map(|n| match n + 1 {
            LEVELS => (format!("keyframe.c{n}"), "keyframe,hop".to_string()),
            next => (format!("keyframe.c{n}"), format!("keyframe,c{next}")),
        })
        .collect();
    for _ in 0..2 {
        written.reverse();
        let borrowed: Vec<_> = written.iter().map(|(h, r)| (&**h, &**r)).collect();
        let (table, issues) = read(&text(&borrowed));
        assert_eq!(issues, []);
        let (expansion, seen) = table.expand_within(&["c0"], usize::MAX).unwrap();
        assert_eq!(def_names(&expansion), ["hop"]);
        assert_eq!(seen, LEVELS + 1);
    }

    let ring: Vec<_> = (0..LEVELS)
        .map(|n| {
            (
                format!("keyframe.c{n}"),
                format!("keyframe,c{}", (n + 1) % LEVELS),
            )
        })
        .collect();
    let borrowed: Vec<_> = ring.iter().map(|(h, r)| (&**h, &**r)).collect();
    let (table, issues) = read(&text(&borrowed));
    let cycles = issues
        .iter()
        .filter(|(_, fault)| matches!(fault, F::CompositeCycle(_)));
    assert_eq!((cycles.count(), issues.len()), (LEVELS, 2 * LEVELS));
    assert_eq!(*body(&table, "c0"), NO_NAMES);
}

#[test]
fn holding_the_next_level_twice_does_not_double_the_work() {
    const LEVELS: usize = 60;
    let written: Vec<_> = (0..LEVELS)
        .map(|n| match n + 1 {
            LEVELS => (format!("keyframe.c{n}"), "keyframe,hop,hop".to_string()),
            next => (
                format!("keyframe.c{n}"),
                format!("keyframe,c{next},c{next}"),
            ),
        })
        .collect();
    let borrowed: Vec<_> = written.iter().map(|(h, r)| (&**h, &**r)).collect();
    let (table, issues) = read(&text(&borrowed));
    assert_eq!(issues, []);
    let (expansion, seen) = table.expand_within(&["c0"], usize::MAX).unwrap();
    assert_eq!(def_names(&expansion), ["hop"]);
    assert_eq!(expansion.repeated.len(), LEVELS);
    assert_eq!(seen, 1 + 2 * LEVELS);
}

#[test]
fn expansion_stops_when_it_would_see_more_names_than_the_limit() {
    let (table, _) = read(&text(&[
        ("keyframe.pair", "keyframe,hop,swing"),
        ("keyframe.own", "keyframe,pair,own"),
    ]));
    for (names, seen, before_stop) in [
        (&[][..], 0, 0),
        (&["hop"], 1, 0),
        (&["gone", "hop", "hop"], 3, 0),
        (&["pair"], 3, 1),
        (&["pair", "pair"], 4, 2),
        (&["own", "hop"], 6, 4),
    ] {
        let all = Ok((table.expand(names), seen));
        assert_eq!(table.expand_within(names, seen), all, "{names:?}");
        if let Some(short) = seen.checked_sub(1) {
            let stopped = table.expand_within(names, short);
            assert_eq!(stopped, Err(before_stop), "{names:?}");
        }
    }
}

/// 表と見比べる図: 合成ごとの名前の並び。名前は字母の番号で、頭の `rows.len()` 個が合成。
struct Graph<'a> {
    alphabet: &'a [&'a str],
    rows: Vec<&'a [usize]>,
}

impl Graph<'_> {
    /// 素朴な手順: 途中の名前だけを飛ばして、全部並べる。
    fn list(&self, name: usize, path: &mut Vec<usize>, out: &mut Vec<usize>) {
        let Some(row) = self.rows.get(name) else {
            if ["hop", "swing"].contains(&self.alphabet[name]) {
                out.push(name);
            }
            return;
        };
        if path.contains(&name) {
            return;
        }
        path.push(name);
        for &inner in *row {
            self.list(inner, path, out);
        }
        path.pop();
    }

    /// 全部並べてから、同じ定義は最後の 1 つを残す。
    fn defs(&self, names: &[usize]) -> Vec<&str> {
        let mut all = Vec::new();
        for &name in names {
            self.list(name, &mut Vec::new(), &mut all);
        }
        let last = |&(at, name): &(usize, &usize)| !all[at + 1..].contains(name);
        let kept = all.iter().enumerate().filter(last);
        kept.map(|(_, &name)| self.alphabet[name]).collect()
    }

    /// `from` から 1 歩以上で `to` へ着くか。
    fn reaches(&self, from: usize, to: usize) -> bool {
        let mut seen = vec![from];
        let mut at = 0;
        while let Some(&name) = seen.get(at) {
            for &inner in self.rows.get(name).copied().unwrap_or_default() {
                if inner == to {
                    return true;
                }
                if !seen.contains(&inner) {
                    seen.push(inner);
                }
            }
            at += 1;
        }
        false
    }

    fn check(&self, brace_of: &[Vec<KeyframeBrace>], picks: &[usize], references: &[Vec<usize>]) {
        let braces: Vec<_> = brace_of
            .iter()
            .zip(picks)
            .map(|(braces, &pick)| braces[pick].clone())
            .collect();
        let (table, issues) = KeyframeTable::read(SHELL, &braces);

        let mut faults = Vec::new();
        for (name, row) in self.rows.iter().enumerate() {
            let head = &braces[name].head;
            if self.defs(&[name]).is_empty() {
                faults.push((head, F::Unusable(UnusableReason::NoUsableNames)));
            }
            let (mut cycle, mut missing, mut unusable) = (vec![], vec![], vec![]);
            for &inner in *row {
                let written = self.alphabet[inner].to_string();
                if self.reaches(inner, name) {
                    cycle.push(written);
                } else if written == "gone" {
                    missing.push(written);
                } else if self.defs(&[inner]).is_empty() {
                    unusable.push(written);
                }
            }
            let row = &braces[name].rows[0];
            for (names, fault) in [
                (cycle, F::CompositeCycle as fn(Vec<String>) -> F),
                (missing, F::MissingName),
                (unusable, F::UnusableName),
            ] {
                if !names.is_empty() {
                    faults.push((row, fault(names)));
                }
            }
        }
        assert_eq!(issues.len(), faults.len(), "{:?}: {issues:?}", self.rows);
        for (row, fault) in &faults {
            let found = issues
                .iter()
                .any(|issue| issue.row == **row && issue.fault == *fault);
            assert!(found, "{:?}: {fault:?} {issues:?}", self.rows);
        }

        for names in references {
            let written: Vec<_> = names.iter().map(|&name| self.alphabet[name]).collect();
            let expansion = table.expand(&written);
            assert_eq!(
                def_names(&expansion),
                self.defs(names),
                "{:?}: {written:?}",
                self.rows
            );
        }
    }
}

/// `count` 種類の番号の、1 個から `longest` 個までの並びの全部。
fn sequences(count: usize, longest: usize) -> Vec<Vec<usize>> {
    let mut all: Vec<Vec<usize>> = vec![vec![]];
    let mut from = 0;
    for _ in 0..longest {
        let to = all.len();
        for at in from..to {
            for name in 0..count {
                let mut longer = all[at].clone();
                longer.push(name);
                all.push(longer);
            }
        }
        from = to;
    }
    all.split_off(1)
}

/// 頭の `composites` 個を合成にした図の全部で、表と解いた答えを素朴な手順と比べる。
fn compare_all_graphs(composites: usize, alphabet: &[&str], longest: usize) {
    let rows = sequences(alphabet.len(), longest);
    let mut references = sequences(composites, 1);
    references.push((0..composites).collect());
    let brace_of: Vec<Vec<KeyframeBrace>> = (0..composites)
        .map(|name| {
            let brace = |row: &Vec<usize>| {
                let row: Vec<_> = row.iter().map(|&name| alphabet[name]).collect();
                let heading = format!("keyframe.{}", alphabet[name]);
                let row = format!("keyframe,{}", row.join(","));
                braces(&text(&[(&heading, &row)])).remove(0)
            };
            rows.iter().map(brace).collect()
        })
        .collect();
    let mut picks = vec![0; composites];
    loop {
        let graph = Graph {
            alphabet,
            rows: picks.iter().map(|&pick| &rows[pick][..]).collect(),
        };
        // 2 つの動きの名前を入れ替えただけの図は、片方だけを見る。
        let mut motions = graph.rows.iter().copied().flatten().map(|&at| alphabet[at]);
        if motions.find(|name| ["hop", "swing"].contains(name)) != Some("swing") {
            graph.check(&brace_of, &picks, &references);
        }
        let Some(at) = picks.iter().position(|&pick| pick + 1 < rows.len()) else {
            break;
        };
        picks[at] += 1;
        picks[..at].fill(0);
    }
}

#[test]
fn every_small_graph_agrees_with_listing_everything_and_keeping_the_last() {
    compare_all_graphs(3, &["a", "b", "c", "hop", "swing"], 2);
    compare_all_graphs(2, &["a", "b", "hop", "swing"], 3);
    compare_all_graphs(2, &["a", "b", "hop", "swing", "gone"], 2);
}
