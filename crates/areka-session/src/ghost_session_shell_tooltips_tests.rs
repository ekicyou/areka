//! ツールチップの定義リストの読み手と書きの受け手の決定論テスト（本物の読み口と番人・手で入れた表）。

use areka_sylphya::store::MemBackend;
use areka_sylphya::{
    AskerContext, AskerId, DottedResolution, PersistScope, ScopeRoots, SylphyaInit, WriteOutcome,
    spawn_sylphya,
};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;

const BAD_SCOPE: &str = "the scope must be a non-negative integer";
const EMPTY_NAME: &str = "the region name is empty";
const NO_ENTRY: &str = "no tooltip definition at this index";

fn name(scope: &str, rest: &str) -> String {
    format!("currentghost.seriko.tooltip.scope({scope}).{rest}")
}

fn table_of(rows: &[(u32, &str, &str)]) -> ShellTooltipTable {
    let table = ShellTooltipTable::default();
    for (scope, region, text) in rows {
        table.set_by_name(*scope, region, text).unwrap();
    }
    table
}

fn filled() -> ShellTooltipTable {
    table_of(&[
        (0, "Head", r"line 1\nline 2, %month"),
        (0, "12", "twelve"),
        (0, "Bust", "bust"),
        (1, "Head", "kero head"),
    ])
}

fn rows(table: &ShellTooltipTable, scope: u32) -> Vec<(String, String)> {
    (0..table.count(scope) as u32)
        .map(|at| {
            let entry = table.by_index(scope, at).unwrap();
            (entry.name, entry.text)
        })
        .collect()
}

fn read(reader: &SylphyaReader, name: &str) -> Option<String> {
    let asker = AskerContext {
        asker: AskerId::new("test"),
    };
    match reader.resolve_dotted_str(&asker, name) {
        DottedResolution::Value(value) => Some(value),
        DottedResolution::NotFound => None,
    }
}

fn set(reader: &SylphyaReader, name: &str, value: &str) -> WriteOutcome {
    reader
        .kvs(AskerId::new("ghost/a"))
        .set(PersistScope::Ghost, name, value)
}

/// 番人を起こして `table` で登録し、`f` の間から番人が止まるまでの警告を返す。
fn with_wired(table: &ShellTooltipTable, f: impl FnOnce(&SylphyaReader)) -> Vec<CapturedEvent> {
    let ((), mut events) = capture(|| {
        let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
        wire(&parts.reader, Some(table.clone()));
        f(&parts.reader);
        parts.publisher.close();
        parts.handle.join().expect("join");
    });
    events.retain(|e| e.level <= Level::WARN);
    events
}

#[test]
fn the_five_names_answer_from_the_list() {
    with_wired(&filled(), |r| {
        for (scope, rest, want) in [
            ("0", "textlist.count", "3"),
            ("1", "textlist.count", "1"),
            ("7", "textlist.count", "0"),
            ("0", "textlist.index(0).name", "Head"),
            ("0", "textlist.index(0).text", r"line 1\nline 2, %month"),
            ("0", "textlist.index(1).name", "12"),
            ("0", "textlist.index(2).text", "bust"),
            ("0", "textlist(hEAD).name", "Head"),
            ("0", "textlist(Head).text", r"line 1\nline 2, %month"),
            ("0", "textlist(12).name", "12"),
            ("0", "textlist(12).text", "twelve"),
            ("1", "textlist(Head).text", "kero head"),
        ] {
            let name = name(scope, rest);
            assert_eq!(read(r, &name).as_deref(), Some(want), "{name}");
        }
    });
}

#[test]
fn a_missing_definition_and_a_scope_that_is_no_number_have_no_value() {
    with_wired(&filled(), |r| {
        for scope in ["-1", "x", ""] {
            for rest in [
                "textlist.count",
                "textlist.index(0).name",
                "textlist.index(0).text",
                "textlist(Head).name",
                "textlist(Head).text",
            ] {
                let name = name(scope, rest);
                assert_eq!(read(r, &name), None, "{name}");
            }
        }
        for (scope, rest) in [
            ("0", "textlist.index(3).name"),
            ("0", "textlist.index(3).text"),
            ("0", "textlist(1).text"),
            ("0", "textlist(Foot).name"),
            ("0", "textlist(Foot).text"),
            ("0", "textlist().text"),
            ("1", "textlist(Bust).text"),
            ("7", "textlist.index(0).text"),
        ] {
            let name = name(scope, rest);
            assert_eq!(read(r, &name), None, "{name}");
        }
    });
}

#[test]
fn a_set_replaces_the_text_or_appends_with_the_written_spelling() {
    let table = filled();
    let warnings = with_wired(&table, |r| {
        for (scope, rest, value) in [
            ("0", "textlist(HEAD).text", "new head"),
            ("0", "textlist.index(2).text", "new bust"),
            ("0", "textlist(Skirt.Left).text", "skirt"),
            ("0", "textlist(007).text", "seven"),
            ("5", "textlist(Head).text", "no window yet"),
        ] {
            let name = name(scope, rest);
            assert_eq!(set(r, &name, value), WriteOutcome::Written, "{name}");
        }
        assert_eq!(
            read(r, &name("0", "textlist(skirt.left).name")).as_deref(),
            Some("Skirt.Left")
        );
        assert_eq!(
            read(r, &name("0", "textlist(7).text")).as_deref(),
            Some("seven")
        );
    });
    assert_eq!(
        rows(&table, 0),
        [
            ("Head", "new head"),
            ("12", "twelve"),
            ("Bust", "new bust"),
            ("Skirt.Left", "skirt"),
            ("7", "seven"),
        ]
        .map(|(n, t)| (n.to_owned(), t.to_owned()))
    );
    assert_eq!(table.count(5), 1);
    assert_eq!(table.count(1), 1);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn an_empty_set_removes_the_row_and_closes_the_numbers() {
    let table = filled();
    let warnings = with_wired(&table, |r| {
        let count = name("0", "textlist.count");
        assert_eq!(
            set(r, &name("0", "textlist(head).text"), ""),
            WriteOutcome::Written
        );
        assert_eq!(read(r, &count).as_deref(), Some("2"));
        assert_eq!(
            read(r, &name("0", "textlist.index(0).name")).as_deref(),
            Some("12")
        );
        assert_eq!(read(r, &name("0", "textlist(Head).text")), None);

        assert_eq!(
            set(r, &name("0", "textlist.index(0).text"), ""),
            WriteOutcome::Written
        );
        assert_eq!(read(r, &count).as_deref(), Some("1"));
        assert_eq!(
            read(r, &name("0", "textlist.index(0).text")).as_deref(),
            Some("bust")
        );

        assert_eq!(
            set(r, &name("0", "textlist(Nowhere).text"), ""),
            WriteOutcome::Written
        );
        assert_eq!(read(r, &count).as_deref(), Some("1"));
    });
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn a_refused_set_changes_nothing_and_warns_once() {
    for (scope, rest, value, reason) in [
        ("0", "textlist.index(3).text", "x", NO_ENTRY),
        ("0", "textlist.index(3).text", "", NO_ENTRY),
        ("7", "textlist.index(0).text", "x", NO_ENTRY),
        ("0", "textlist().text", "x", EMPTY_NAME),
        ("0", "textlist().text", "", EMPTY_NAME),
        ("-1", "textlist(Head).text", "x", BAD_SCOPE),
        ("x", "textlist.index(0).text", "x", BAD_SCOPE),
        ("", "textlist(Head).text", "x", BAD_SCOPE),
    ] {
        let table = filled();
        let name = name(scope, rest);
        let warnings = with_wired(&table, |r| {
            assert_eq!(
                set(r, &name, value),
                WriteOutcome::Rejected(reason),
                "{name}"
            );
        });
        let seen: Vec<_> = warnings
            .iter()
            .map(|e| {
                (
                    e.field_str("event"),
                    e.field_str("key"),
                    e.field_str("reason"),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [(
                Some("property_set_rejected"),
                Some(name.as_str()),
                Some(reason)
            )]
        );
        let before = filled();
        assert_eq!(rows(&table, 0), rows(&before, 0), "{name}");
        assert_eq!((table.count(1), table.count(7)), (1, 0), "{name}");
    }
}

#[test]
fn count_and_name_still_refuse_a_set_as_before() {
    let table = filled();
    with_wired(&table, |r| {
        for rest in [
            "textlist.count",
            "textlist.index(0).name",
            "textlist(Head).name",
        ] {
            let name = name("0", rest);
            assert_eq!(set(r, &name, "x"), WriteOutcome::Refused, "{name}");
        }
    });
    assert_eq!(rows(&table, 0), rows(&filled(), 0));
}

/// シェルの切り替えの後始末は表の取っ手を替えずに中身を入れ替えるので、登録し直さずに新しい中身を答える。
#[test]
fn the_wired_names_follow_the_contents_put_in_by_a_shell_switch() {
    let table = filled();
    with_wired(&table, |r| {
        set(r, &name("0", "textlist(Head).text"), "set");
        set(r, &name("0", "textlist(Added).text"), "set");
        table.replace_from(&table_of(&[(0, "Head", "next shell")]));
        assert_eq!(read(r, &name("0", "textlist.count")).as_deref(), Some("1"));
        assert_eq!(
            read(r, &name("0", "textlist(Head).text")).as_deref(),
            Some("next shell")
        );
        assert_eq!(read(r, &name("0", "textlist(Added).text")), None);
    });
}

#[test]
fn without_a_table_every_name_answers_from_an_empty_list() {
    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    wire(&parts.reader, None);
    assert_eq!(
        read(&parts.reader, &name("0", "textlist.count")).as_deref(),
        Some("0")
    );
    assert_eq!(read(&parts.reader, &name("0", "textlist(Head).text")), None);
}
