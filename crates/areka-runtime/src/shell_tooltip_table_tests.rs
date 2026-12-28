//! `shell_tooltip_table.rs` の兄弟テスト。

use areka_parsers::shell::{TooltipBrace, parse_all};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::{ShellTooltipTable, TooltipEntry, TooltipSetError, build_shell_tooltips};

fn brace(heading: &str, lines: &[&str]) -> TooltipBrace {
    TooltipBrace {
        heading: heading.to_string(),
        lines: lines.iter().map(|l| l.to_string()).collect(),
    }
}

/// 警告 1 件の（event・heading・line・reason）。無い欄は空。
type Warned = (String, String, String, String);

fn warned(event: &str, heading: &str, line: &str, reason: &str) -> Warned {
    (event.into(), heading.into(), line.into(), reason.into())
}

fn build(braces: &[TooltipBrace]) -> (ShellTooltipTable, Vec<Warned>) {
    let (table, events) = capture(|| build_shell_tooltips(braces));
    let field =
        |e: &CapturedEvent, name: &str| e.field_str(name).or(e.field(name)).unwrap_or("").into();
    let warns = events
        .iter()
        .filter(|e| e.target == "areka_runtime::shell_tooltip_table")
        .map(|e| {
            assert_eq!(e.level, Level::WARN);
            (
                field(e, "event"),
                field(e, "heading"),
                field(e, "line"),
                field(e, "reason"),
            )
        })
        .collect();
    (table, warns)
}

fn quiet(braces: &[TooltipBrace]) -> ShellTooltipTable {
    let (table, warns) = build(braces);
    assert_eq!(warns, []);
    table
}

/// 番号の順に引いた並び。件数とも突き合わせる。
fn list(table: &ShellTooltipTable, scope: u32) -> Vec<(String, String)> {
    let rows: Vec<_> = (0..)
        .map_while(|i| table.by_index(scope, i))
        .map(|e| (e.name, e.text))
        .collect();
    assert_eq!(rows.len(), table.count(scope));
    rows
}

fn rows(want: &[(&str, &str)]) -> Vec<(String, String)> {
    want.iter()
        .map(|(n, t)| (n.to_string(), t.to_string()))
        .collect()
}

fn entry(name: &str, text: &str) -> TooltipEntry {
    TooltipEntry {
        name: name.to_string(),
        text: text.to_string(),
    }
}

#[test]
fn three_headings_map_to_scopes_in_written_order() {
    let text = "\
sakura.tooltips
{
Head,つつかれると痛いです。
Bust,だめ
}
kero.tooltips
{
Head,相方の頭
}
char12.tooltips
{
Tail,しっぽ
}
";
    let table = quiet(&parse_all(text).tooltip_braces);
    assert_eq!(
        list(&table, 0),
        rows(&[("Head", "つつかれると痛いです。"), ("Bust", "だめ")])
    );
    assert_eq!(list(&table, 1), rows(&[("Head", "相方の頭")]));
    assert_eq!(list(&table, 12), rows(&[("Tail", "しっぽ")]));
    assert_eq!(list(&table, 2), []);
    assert_eq!(table.by_name(1, "Bust"), None);
    assert_eq!(table.by_name(2, "Head"), None);
}

#[test]
fn two_spellings_of_a_scope_share_one_list() {
    let (table, warns) = build(&[
        brace("kero.tooltips", &["Head,前", "Face,顔"]),
        brace("char1.tooltips", &["Tail,尾", "head,後"]),
        brace("char0.tooltips", &["Head,本体"]),
    ]);
    assert_eq!(
        list(&table, 1),
        rows(&[("Head", "後"), ("Face", "顔"), ("Tail", "尾")])
    );
    assert_eq!(list(&table, 0), rows(&[("Head", "本体")]));
    assert_eq!(
        warns,
        [warned(
            "shell_tooltip_row_replaced",
            "kero.tooltips",
            "Head,前",
            ""
        )]
    );
}

#[test]
fn unreadable_headings_warn_once_and_drop_the_brace() {
    let (table, warns) = build(&[
        brace("xsakura.tooltips", &["Head,a", "no comma"]),
        brace("char.tooltips", &["Head,b"]),
        brace("sakura.tooltips", &["Head,c"]),
    ]);
    assert_eq!(list(&table, 0), rows(&[("Head", "c")]));
    assert_eq!(
        warns,
        ["xsakura.tooltips", "char.tooltips"].map(|h| warned(
            "shell_tooltip_heading_unreadable",
            h,
            "",
            ""
        ))
    );
}

#[test]
fn rows_split_at_the_first_comma_and_keep_the_text_as_written() {
    let table = quiet(&[brace(
        "sakura.tooltips",
        &["Head,痛い , です", "Hair[a,b],文", " Bust , 文"],
    )]);
    assert_eq!(
        list(&table, 0),
        rows(&[
            ("Head", "痛い , です"),
            ("Hair[a", "b],文"),
            ("Bust", " 文")
        ])
    );
}

#[test]
fn unreadable_rows_warn_with_the_line_and_reason_and_keep_the_others() {
    let (table, warns) = build(&[brace(
        "sakura.tooltips",
        &["Head", "Face,顔", ",文", " ,文", "Bust,", "Tail,尾"],
    )]);
    assert_eq!(list(&table, 0), rows(&[("Face", "顔"), ("Tail", "尾")]));
    assert_eq!(
        warns,
        [
            ("Head", "NoComma"),
            (",文", "EmptyName"),
            (" ,文", "EmptyName"),
            ("Bust,", "EmptyText"),
        ]
        .map(|(line, reason)| warned(
            "shell_tooltip_row_unreadable",
            "sakura.tooltips",
            line,
            reason
        ))
    );
}

#[test]
fn repeated_names_keep_the_first_place_and_spelling_and_the_last_text() {
    let (table, warns) = build(&[brace(
        "sakura.tooltips",
        &["Head,1", "Face,顔", "HEAD,2", "head,", "head,3"],
    )]);
    assert_eq!(list(&table, 0), rows(&[("Head", "3"), ("Face", "顔")]));
    let heading = "sakura.tooltips";
    assert_eq!(
        warns,
        [
            warned("shell_tooltip_row_replaced", heading, "Head,1", ""),
            warned(
                "shell_tooltip_row_unreadable",
                heading,
                "head,",
                "EmptyText"
            ),
            warned("shell_tooltip_row_replaced", heading, "HEAD,2", ""),
        ]
    );
}

#[test]
fn names_ignore_ascii_case_only() {
    let table = quiet(&[brace("sakura.tooltips", &["Head,頭", "É,a", "é,b"])]);
    assert_eq!(table.by_name(0, "hEAD"), Some(entry("Head", "頭")));
    assert_eq!(table.by_name(0, "é"), Some(entry("é", "b")));
    assert_eq!(table.count(0), 3);
}

#[test]
fn setting_by_name_replaces_adds_and_removes() {
    let table = quiet(&[brace("sakura.tooltips", &["Head,頭", "Face,顔", "Tail,尾"])]);
    assert_eq!(table.set_by_name(0, "HEAD", "なでる"), Ok(()));
    assert_eq!(table.set_by_name(0, "Hand", "手"), Ok(()));
    assert_eq!(table.set_by_name(5, "Head", "五"), Ok(()));
    assert_eq!(
        list(&table, 0),
        rows(&[
            ("Head", "なでる"),
            ("Face", "顔"),
            ("Tail", "尾"),
            ("Hand", "手")
        ])
    );
    assert_eq!(list(&table, 5), rows(&[("Head", "五")]));

    assert_eq!(table.set_by_name(0, "face", ""), Ok(()));
    let after = rows(&[("Head", "なでる"), ("Tail", "尾"), ("Hand", "手")]);
    assert_eq!(list(&table, 0), after);
    assert_eq!(table.by_name(0, "Face"), None);

    assert_eq!(table.set_by_name(0, "face", ""), Ok(()));
    assert_eq!(table.set_by_name(9, "face", ""), Ok(()));
    assert_eq!(list(&table, 0), after);
    assert_eq!(table.count(9), 0);
}

#[test]
fn setting_by_index_replaces_and_removes() {
    let table = quiet(&[brace("sakura.tooltips", &["Head,頭", "Face,顔", "Tail,尾"])]);
    assert_eq!(table.set_by_index(0, 1, "かお"), Ok(()));
    assert_eq!(table.set_by_index(0, 0, ""), Ok(()));
    assert_eq!(list(&table, 0), rows(&[("Face", "かお"), ("Tail", "尾")]));
}

#[test]
fn refused_sets_change_nothing() {
    let table = quiet(&[brace("sakura.tooltips", &["Head,頭"])]);
    for text in ["文", ""] {
        assert_eq!(
            table.set_by_name(0, "", text),
            Err(TooltipSetError::EmptyName)
        );
        for (scope, index) in [(0, 1), (0, u32::MAX), (3, 0)] {
            assert_eq!(
                table.set_by_index(scope, index, text),
                Err(TooltipSetError::IndexOutOfRange)
            );
        }
    }
    assert_eq!(list(&table, 0), rows(&[("Head", "頭")]));
    assert_eq!(table.count(3), 0);
}

#[test]
fn replacing_the_contents_is_seen_through_earlier_handles() {
    let table = quiet(&[
        brace("sakura.tooltips", &["Head,前"]),
        brace("kero.tooltips", &["Face,前"]),
    ]);
    let handle = table.clone();
    let next = quiet(&[brace("sakura.tooltips", &["Tail,次"])]);

    table.replace_from(&next);
    assert_eq!(list(&handle, 0), rows(&[("Tail", "次")]));
    assert_eq!(handle.count(1), 0);

    assert_eq!(handle.set_by_name(0, "Tail", "替えた"), Ok(()));
    assert_eq!(list(&table, 0), rows(&[("Tail", "替えた")]));
    assert_eq!(list(&next, 0), rows(&[("Tail", "次")]));
}
