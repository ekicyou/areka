use std::path::Path;

use areka_nar::SkippedCompanion;

use super::*;
use crate::install::ends::tests::{failed, installed, item, missed_for, package, refused};
use crate::install::ends::{ContentEnd, ContentReport, InstalledContent, Miss, PackageEnd};
use crate::install::judge::FailureWord;

const ARCHIVE: &str = "C:/dl/set.nar";

fn body(end: &PackageEnd) -> String {
    notice(Path::new(ARCHIVE), end).expect("警告を組む").body
}

fn named(folder: &str, name: &str, miss: Miss) -> ContentReport {
    ContentReport {
        folder: folder.to_string(),
        end: ContentEnd::Missed {
            name: Some(name.to_string()),
            miss,
        },
    }
}

fn skipped(directory: &str, source: &str) -> SkippedCompanion {
    SkippedCompanion {
        directory: directory.to_string(),
        key: "balloon.directory".to_string(),
        source: source.to_string(),
    }
}

fn with_skipped(skipped: Vec<SkippedCompanion>) -> ContentReport {
    ContentReport {
        folder: "g".to_string(),
        end: ContentEnd::Installed(InstalledContent {
            name: "g".to_string(),
            items: vec![item("ghost", "g")],
            skipped,
        }),
    }
}

/// 入った物 1 つの後ろに `contents` を並べたパッケージ。
fn partial(contents: Vec<ContentReport>) -> PackageEnd {
    let mut all = vec![installed("a", vec![item("ghost", "g")])];
    all.extend(contents);
    package(all, &[], &[])
}

#[test]
fn the_notice_lists_what_went_in_and_what_did_not() {
    let end = package(
        vec![
            installed(
                "ghost",
                vec![item("ghost", "あたらしい"), item("balloon", "まるい")],
            ),
            named("dress", "きがえ", refused("さくら")),
        ],
        &["extra"],
        &["docs"],
    );
    let found = notice(Path::new(ARCHIVE), &end).expect("警告を組む");
    assert_eq!(found.title, "インストールの警告 - pack");
    assert_eq!(
        found.body,
        "書庫: set.nar\n\
         入った物: ゴースト あたらしい\n\
         入った物: バルーン まるい\n\
         入らなかった物: きがえ（dress）— 今のゴーストに宛てた物ではないため（宛先: さくら）\n\
         途中でやめたため、入れなかった物: extra\n\
         install.txt が無いため、飛ばしたフォルダ: docs"
    );
}

#[test]
fn each_reason_has_its_sentence() {
    use FailureWord::{Extraction, FileIo, InvalidType, Unsupported};
    for (miss, sentence) in [
        (Miss::Declined, "利用条件が受け入れられなかったため"),
        (failed(InvalidType), "install.txt の書き方に不備があるため"),
        (
            failed(Unsupported),
            "areka が扱わない種類か、入れられない置き場のため",
        ),
        (failed(Extraction), "中身を読めないため"),
        (failed(FileIo), "ファイルに書けなかったため"),
        (
            Miss::Failed {
                word: FileIo,
                rolled_back: false,
            },
            "ファイルに書けなかったため（元の中身を戻せませんでした。場所は記録にあります）",
        ),
    ] {
        // 名前を読めなかった中身はフォルダ名だけを出す。
        let found = body(&partial(vec![missed_for("x", miss)]));
        assert_eq!(
            found,
            format!("書庫: set.nar\n入った物: ゴースト g\n入らなかった物: x — {sentence}")
        );
    }
}

#[test]
fn a_skipped_companion_uses_the_single_archive_lines() {
    let end = package(
        vec![with_skipped(vec![skipped("maru", "balloon/maru")])],
        &[],
        &[],
    );
    assert_eq!(
        body(&end),
        "書庫: set.nar\n\
         入った物: ゴースト g\n\
         入らなかったバルーン: maru（書庫に取り出し元 balloon/maru が無かったため）\n\
         入らなかったバルーンの代わりに、入っている別のバルーンが使われます。"
    );
}

#[test]
fn each_heading_shows_eight_lines_and_counts_the_rest() {
    let folders: Vec<String> = (0..10).map(|i| format!("f{i}")).collect();
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    let mut contents = vec![installed(
        "a",
        (0..9).map(|i| item("shell", &format!("s{i}"))).collect(),
    )];
    contents.extend((0..11).map(|i| missed_for(&format!("m{i}"), Miss::Declined)));
    contents.push(with_skipped(
        (0..8).map(|i| skipped(&format!("b{i}"), "s")).collect(),
    ));
    let found = body(&package(contents, &folders, &folders));
    let lines: Vec<&str> = found.lines().collect();
    let count = |head: &str| lines.iter().filter(|l| l.starts_with(head)).count();
    for head in [
        "入った物: ",
        "入らなかったバルーン: ",
        "入らなかった物: ",
        "途中でやめたため、入れなかった物: ",
        "install.txt が無いため、飛ばしたフォルダ: ",
    ] {
        assert_eq!(count(head), 8, "{head}");
    }
    // 入った物は 10（9＋1）、入らなかった物は 11、フォルダは 10 ずつ。8 件ちょうどの見出しには出さない。
    let rest: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.starts_with("ほか "))
        .collect();
    assert_eq!(rest, ["ほか 2 件", "ほか 3 件", "ほか 2 件", "ほか 2 件"]);
    assert_eq!(lines[9], "ほか 2 件");
}

#[test]
fn names_are_cut_at_forty_characters() {
    let fits = "あ".repeat(40);
    let long = "い".repeat(41);
    let cut = format!("{}…", "い".repeat(39));
    let mut end = package(
        vec![
            installed("a", vec![item("ghost", &fits)]),
            named(&long, &long, refused(&long)),
            with_skipped(vec![skipped(&long, &long)]),
        ],
        &[&long],
        &[&long],
    );
    end.name = long.clone();
    let found = notice(Path::new(&format!("C:/dl/{long}")), &end).expect("警告を組む");
    assert_eq!(found.title, format!("インストールの警告 - {cut}"));
    assert!(found.body.contains(&fits));
    assert!(!found.body.contains(&"い".repeat(40)), "{}", found.body);
    // 書庫・入らなかった物の 3 か所・扱わなかった物・飛ばしたフォルダ・飛ばした同梱の 2 か所。
    assert_eq!(found.body.matches(&cut).count(), 8, "{}", found.body);
}

#[test]
fn the_source_result_is_the_last_line() {
    let end = partial(vec![missed_for("x", Miss::Declined)]);
    let built = notice(Path::new(ARCHIVE), &end).expect("警告を組む");
    for (result, line) in [
        (
            SourceResult::Deleted,
            "この書庫は消しました。もう一度入れるには、書庫を用意し直してください。",
        ),
        (
            SourceResult::Failed,
            "この書庫を消せませんでした。次の起動でもう一度入ります。",
        ),
    ] {
        let found = with_source_result(built.clone(), result);
        assert_eq!(found.title, built.title);
        assert_eq!(found.body, format!("{}\n{line}", built.body));
    }
}

#[test]
fn there_is_no_notice_without_something_to_tell_or_without_anything_installed() {
    let archive = Path::new(ARCHIVE);
    assert_eq!(notice(archive, &partial(vec![])), None);
    let none = package(vec![missed_for("x", Miss::Declined)], &["y"], &["docs"]);
    assert_eq!(notice(archive, &none), None);
    for end in [
        partial(vec![missed_for("x", Miss::Declined)]),
        package(vec![installed("a", vec![item("ghost", "g")])], &["y"], &[]),
        package(vec![installed("a", vec![item("ghost", "g")])], &[], &["d"]),
        package(vec![with_skipped(vec![skipped("b", "s")])], &[], &[]),
    ] {
        assert!(notice(archive, &end).is_some(), "{end:?}");
    }
}

#[test]
fn control_characters_in_names_become_spaces() {
    let dirty = |name: &str| format!("{name}\r\n\0z");
    let mut end = package(
        vec![
            installed("a", vec![item("ghost", &dirty("g"))]),
            with_skipped(vec![skipped(&dirty("b"), &dirty("s"))]),
            named(&dirty("f"), &dirty("m"), refused(&dirty("t"))),
        ],
        &[&dirty("u")],
        &[&dirty("d")],
    );
    end.name = dirty("p");
    let found = notice(Path::new(ARCHIVE), &end).expect("警告を組む");
    assert!(!found.title.contains(['\r', '\n', '\0']), "{found:?}");
    assert!(!found.body.contains(['\r', '\0']), "{found:?}");
    assert_eq!(found.body.split('\n').count(), 8, "{found:?}");
    assert_eq!(found.title, "インストールの警告 - p   z");
    assert_eq!(
        found.body,
        "書庫: set.nar\n\
         入った物: ゴースト g   z\n\
         入った物: ゴースト g\n\
         入らなかったバルーン: b   z（書庫に取り出し元 s   z が無かったため）\n\
         入らなかったバルーンの代わりに、入っている別のバルーンが使われます。\n\
         入らなかった物: m   z（f   z）— 今のゴーストに宛てた物ではないため（宛先: t   z）\n\
         途中でやめたため、入れなかった物: u   z\n\
         install.txt が無いため、飛ばしたフォルダ: d   z"
    );
}

/// 単体の書庫の警告も使う行。名前に改行や NUL が混ざっても 1 行のまま後ろまで出す。
#[test]
fn control_characters_in_a_name_do_not_break_the_line() {
    assert_eq!(installed_line("ghost", "a\n\0b"), "入った物: ゴースト a  b");
    assert_eq!(
        skipped_line("d\r\ne", "s\0t"),
        "入らなかったバルーン: d  e（書庫に取り出し元 s t が無かったため）"
    );
}
