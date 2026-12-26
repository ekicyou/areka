//! 段の表の行の数・重なり・引き方のテスト。

use super::*;
use crate::consumer_ledger::test_support::ledger_keys;
use crate::consumer_ledger::{CommandConsumer, ConsumerLedger};
use crate::script_restriction::{RESTRICTIONS, RestrictedTag};
use areka_parsers::sakura::{is_reserved_command_name, parse_noted};
use areka_sylphya::keytable::{ByName, Home, KEY_TABLE};
use std::collections::BTreeMap;

/// 台本の先頭の命令の段。
fn first_impact(script: &str) -> Option<Impact> {
    impact_of(&parse_noted(script)[0])
}

/// 2 つの行の両方に当たる綴りが在るか。
fn overlaps(a: TagForm, b: TagForm) -> bool {
    let (
        TagForm::Command {
            name: name_a,
            first: first_a,
            second: second_a,
        },
        TagForm::Command {
            name: name_b,
            first: first_b,
            second: second_b,
        },
    ) = (a, b)
    else {
        return a == b;
    };
    let firsts = match (first_a, first_b) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    };
    let seconds = match (second_a, second_b) {
        (Second::Any, _) | (_, Second::Any) => true,
        (Second::Is(word), Second::Written) | (Second::Written, Second::Is(word)) => {
            !word.is_empty()
        }
        (Second::Is(word), Second::Omitted) | (Second::Omitted, Second::Is(word)) => {
            word.is_empty()
        }
        (a, b) => a == b,
    };
    name_a == name_b && firsts && seconds
}

/// 行の綴りを 1 つ書いた台本。
fn sample(form: TagForm) -> String {
    match form {
        TagForm::Command {
            name,
            first,
            second,
        } => {
            let second = match second {
                Second::Any | Second::Omitted => None,
                Second::Is(word) => Some(word),
                Second::Written => Some(r"C:\a.nar"),
            };
            let words: Vec<&str> = [Some(name), first, second].into_iter().flatten().collect();
            format!(r"\![{}]", words.join(","))
        }
        TagForm::Tag(spelling) => format!(r"\{spelling}"),
        TagForm::Variable => "%username".to_owned(),
        TagForm::Text => "こんにちは".to_owned(),
    }
}

#[test]
fn each_tier_has_the_expected_number_of_rows() {
    let count = |impact| IMPACT_ROWS.iter().filter(|r| r.impact == impact).count();
    assert_eq!(
        (
            count(Impact::High),
            count(Impact::Medium),
            count(Impact::Low)
        ),
        (41, 16, 201)
    );
}

#[test]
fn no_two_rows_match_the_same_spelling() {
    let mut pairs = Vec::new();
    for (i, a) in IMPACT_ROWS.iter().enumerate() {
        for b in &IMPACT_ROWS[i + 1..] {
            if overlaps(a.form, b.form) {
                pairs.push((a.form, b.form));
            }
        }
    }
    assert!(pairs.is_empty(), "同じ綴りに 2 行が当たる: {pairs:?}");
}

#[test]
fn the_overlap_check_sees_wider_and_repeated_rows() {
    let nar = |second| bang_second("execute", "createnar", second);
    assert!(overlaps(tag("j"), tag("j")));
    assert!(overlaps(bang("open"), bang_arg("open", "file")));
    assert!(overlaps(nar(Second::Any), nar(Second::Omitted)));
    assert!(overlaps(nar(Second::Is("a")), nar(Second::Written)));
    assert!(!overlaps(nar(Second::Written), nar(Second::Omitted)));
    assert!(!overlaps(nar(Second::Is("a")), nar(Second::Is("b"))));
    assert!(!overlaps(tag("*"), bang("*")));
}

#[test]
fn a_carrier_name_with_a_backslash_uses_the_tag_row() {
    assert_eq!(impact_of_command("\\j", &["http://a/"]), Some(Impact::High));
    assert_eq!(impact_of_command("\\v", &[]), Some(Impact::Low));
    assert_eq!(impact_of_command("j", &["http://a/"]), None);
}

#[test]
fn spellings_outside_the_table_have_no_tier() {
    for script in [
        r"\![nosuch]",
        r"\![open]",
        r"\y",
        r"\![Open,file]",
        r"\![open,File]",
        r"\![reload,nosuch]",
        r"\![execute,dropdefault]",
        r"\![execute,dropdefault,nosuch]",
        r"\![open,file",
        r"\m[umsg,1",
        r"\![areka.prop.set,a,b]",
        r"\![\j,http://a/]",
    ] {
        assert_eq!(first_impact(script), None, "{script}");
    }
}

#[test]
fn the_second_argument_splits_the_tier() {
    for (script, impact) in [
        (r"\![execute,createnar]", Impact::Medium),
        (r"\![execute,createnar,]", Impact::Medium),
        (r"\![execute,createnar,C:\a.nar]", Impact::High),
        (r"\![execute,createupdatedata]", Impact::Medium),
        (r"\![execute,createupdatedata,C:\a]", Impact::High),
        (r"\![execute,dropdefault,url,http://a/]", Impact::Medium),
        (r"\![execute,dropdefault,file,a.png]", Impact::Low),
    ] {
        assert_eq!(first_impact(script), Some(impact), "{script}");
    }
}

#[test]
fn a_script_written_from_each_row_gets_the_tier_of_that_row() {
    let wrong: Vec<_> = IMPACT_ROWS
        .iter()
        .filter_map(|row| {
            let script = sample(row.form);
            let got = first_impact(&script);
            (got != Some(row.impact)).then_some((row.form, script, row.impact, got))
        })
        .collect();
    assert!(wrong.is_empty(), "(行, 台本, 行の段, 引けた段): {wrong:#?}");
}

#[test]
fn tags_read_in_different_ways_reach_their_rows() {
    for (script, impact) in [
        (r"\j[http://a/]", Impact::High),
        (r"\6", Impact::High),
        (r"\m[umsg,1,2]", Impact::High),
        (r"\![open,file,a.txt]", Impact::High),
        (r"\![update]", Impact::Medium),
        (r"\![update,platform]", Impact::Medium),
        (r"\![execute,install,path,a.nar]", Impact::Medium),
        (r"\![execute,install,url,http://a/]", Impact::Medium),
        (r"\![execute,dropdefault,url,http://a/]", Impact::Medium),
        (r"\![execute,dropdefault,file,a.png]", Impact::Low),
        (r"\p[1]", Impact::Low),
        (r"\s[0]", Impact::Low),
        (r"\b[0]", Impact::Low),
        (r"\i[1]", Impact::Low),
        (r"\w9", Impact::Low),
        (r"\_w[5]", Impact::Low),
        (r"\n[half]", Impact::Low),
        (r"\q[a,b]", Impact::Low),
        (r"\_l[1,2]", Impact::Low),
        (r"\f[bold,1]", Impact::Low),
        (r"\_a[a]", Impact::Low),
        (r"\_u[0]", Impact::Low),
        (r"\_u[0x41]", Impact::Low),
        (r"\_m[0x41]", Impact::Low),
        (r"\+", Impact::Low),
        (r"%*", Impact::Low),
        (r"%property[a]", Impact::Low),
    ] {
        assert_eq!(first_impact(script), Some(impact), "{script}");
    }
}

#[test]
fn tiers_are_ordered_and_named() {
    assert!(Impact::Low < Impact::Medium && Impact::Medium < Impact::High);
    assert_eq!(
        [Impact::Low, Impact::Medium, Impact::High].map(Impact::as_str),
        ["low", "medium", "high"]
    );
}

/// 行の綴りを、段の決まりの文書に書く形にする。
fn spelling(form: TagForm) -> String {
    match form {
        TagForm::Command {
            name,
            first,
            second,
        } => {
            let Some(first) = first else {
                return format!(r"\![{name},…]");
            };
            let rest = match second {
                Second::Any => ",…".to_owned(),
                Second::Is(word) => format!(",{word},…"),
                Second::Written => ",出力先".to_owned(),
                Second::Omitted => String::new(),
            };
            format!(r"\![{name},{first}{rest}]")
        }
        TagForm::Tag(spelling) => format!(r"\{spelling}"),
        TagForm::Variable => "%…".to_owned(),
        TagForm::Text => "地の文".to_owned(),
    }
}

#[test]
fn the_document_table_matches_the_rows() {
    let document = include_str!("../../../doc/impact-tiers.md");
    let table = document
        .split_once("<!-- impact-tags:begin -->")
        .and_then(|(_, rest)| rest.split_once("<!-- impact-tags:end -->"))
        .expect("the impact-tags markers")
        .0;
    let mut written = BTreeMap::new();
    // 表の頭の 2 行（見出しと区切り）は読まない。
    for line in table.lines().filter(|l| l.starts_with('|')).skip(2) {
        let mut cells = line.split('|').skip(1).map(str::trim);
        let tier = match cells.next() {
            Some("高") => Impact::High,
            Some("中") => Impact::Medium,
            Some("低") => Impact::Low,
            _ => panic!("unknown tier: {line}"),
        };
        let spelled = cells.next().expect(line).trim_matches('`').to_owned();
        assert!(
            written.insert(spelled, tier).is_none(),
            "written twice in the document: {line}"
        );
    }
    let coded: BTreeMap<_, _> = IMPACT_ROWS
        .iter()
        .map(|row| (spelling(row.form), row.impact))
        .collect();
    let only = |a: &BTreeMap<String, Impact>, b: &BTreeMap<String, Impact>| -> Vec<_> {
        a.iter()
            .filter(|(spelled, tier)| b.get(*spelled) != Some(*tier))
            .map(|(spelled, tier)| format!("{} {spelled}", tier.as_str()))
            .collect()
    };
    let (document_only, code_only) = (only(&written, &coded), only(&coded, &written));
    assert!(
        document_only.is_empty() && code_only.is_empty(),
        "only in doc/impact-tiers.md: {document_only:#?}\nonly in IMPACT_ROWS: {code_only:#?}"
    );
}

/// 受け手の表の 1 組に名前と第 1 引数が合う行のうち、いちばん高い段。第 2 引数の条件は見ない。
fn ledger_impact(name: &str, selector: Option<&str>) -> Option<Impact> {
    IMPACT_ROWS
        .iter()
        .filter(|row| match row.form {
            TagForm::Command {
                name: row_name,
                first,
                ..
            } => row_name == name && (selector.is_none() || first.is_none() || first == selector),
            TagForm::Tag(spelling) => name.strip_prefix('\\') == Some(spelling),
            TagForm::Variable | TagForm::Text => false,
        })
        .map(|row| row.impact)
        .max()
}

#[test]
fn every_command_with_a_consumer_has_a_row() {
    let keys = ledger_keys(&ConsumerLedger::canonical());
    assert!(!keys.is_empty());
    let missing: Vec<_> = keys
        .iter()
        .filter(|(name, selector)| {
            !is_reserved_command_name(name) && ledger_impact(name, selector.as_deref()).is_none()
        })
        .collect();
    assert!(
        missing.is_empty(),
        "受け手が在るのに段の表に行が無い (名前, 第 1 引数): {missing:?}"
    );
}

#[test]
fn no_name_a_script_can_write_is_kept_in_a_file() {
    assert!(KEY_TABLE.iter().any(|row| row.home == Some(Home::File)));
    assert!(KEY_TABLE.iter().any(|row| row.by_name == ByName::Writable));
    let kept: Vec<_> = KEY_TABLE
        .iter()
        .filter(|row| row.by_name == ByName::Writable && row.home == Some(Home::File))
        .map(|row| row.matches)
        .collect();
    assert!(
        kept.is_empty(),
        "台本から書けてファイルに残る名前は、set,property の段を決め直す: {kept:?}"
    );
}

#[test]
fn medium_and_high_commands_go_only_to_sinks_that_record() {
    use CommandConsumer::{InstallSink, ReadmeSink, UpdateSink};
    let ledger = ConsumerLedger::canonical();
    let raised: Vec<_> = ledger_keys(&ledger)
        .into_iter()
        .filter(|(name, selector)| {
            ledger_impact(name, selector.as_deref()).is_some_and(|impact| impact > Impact::Low)
        })
        .map(|(name, selector)| {
            let consumer = ledger.consumer_of(&name, selector.as_deref());
            (name, selector, consumer)
        })
        .collect();
    assert!(!raised.is_empty());
    let unrecorded: Vec<_> = raised
        .iter()
        .filter(|(.., consumer)| !matches!(consumer, Some(ReadmeSink | InstallSink | UpdateSink)))
        .collect();
    assert!(
        unrecorded.is_empty(),
        "段が中か高なのに、記録を残さない受け口が担当する: {unrecorded:?}"
    );
}

#[test]
fn no_tag_restricted_by_its_origin_goes_to_a_sink_that_records() {
    use CommandConsumer::{InstallSink, ReadmeSink, UpdateSink};
    let ledger = ConsumerLedger::canonical();
    let consumers: Vec<_> = RESTRICTIONS
        .iter()
        .filter_map(|row| match row.tag {
            RestrictedTag::Command { name, selector } => {
                Some((row.display, ledger.consumer_of(name, Some(selector))?))
            }
            RestrictedTag::Umsg => None,
        })
        .collect();
    assert!(!consumers.is_empty());
    let recorded: Vec<_> = consumers
        .iter()
        .filter(|(_, consumer)| matches!(consumer, ReadmeSink | InstallSink | UpdateSink))
        .collect();
    assert!(
        recorded.is_empty(),
        "出どころで止めるタグを、影響の記録を残す受け口が担当する: {recorded:?}"
    );
}
