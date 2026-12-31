//! `error` の兄弟テスト。拒否語彙が 16 で閉じていること、詳細を持つ変種の表示が
//! その詳細を落とさないことを判定する。
//!
//! 短い語の重複の無さと `kind()` が変種名であることは、`kind()` と `ALL_KINDS` が
//! 同じ宣言から展開されるので落ちようがなく、ここでは測らない。実物のアーカイブから
//! 16 変種すべてに届き、得た語の集合が `ALL_KINDS` と一致することは
//! `lib_vocabulary_tests.rs` が測る。

use super::*;
use std::path::PathBuf;

#[test]
fn all_kinds_has_sixteen_entries() {
    assert_eq!(
        RefuseReason::ALL_KINDS.len(),
        16,
        "拒否語彙は 16 変種で閉じる（取り出し元の無い同梱は飛ばす）"
    );
}

#[test]
fn integrity_mismatch_display_names_the_entry_and_both_numbers() {
    let shown = RefuseReason::IntegrityMismatch {
        index: 7,
        name: "ghost/master/shiori.dll".to_string(),
        what: Integrity::Crc {
            expected: 0x1234_abcd,
            actual: 0x0000_0001,
        },
    }
    .to_string();
    assert!(shown.contains('7'), "エントリ番号が落ちている: {shown}");
    assert!(
        shown.contains("ghost/master/shiori.dll"),
        "エントリ名が落ちている: {shown}"
    );
    assert!(shown.contains("1234abcd"), "期待値が落ちている: {shown}");
    assert!(shown.contains("00000001"), "実際の値が落ちている: {shown}");
}

#[test]
fn integrity_size_display_carries_both_lengths() {
    let shown = Integrity::Size {
        expected: 1024,
        actual: 7,
    }
    .to_string();
    assert!(shown.contains("1024") && shown.contains('7'), "{shown}");
}

#[test]
fn unsupported_entry_display_names_the_method_number() {
    let shown = RefuseReason::UnsupportedEntry {
        index: 3,
        name: "readme.txt".to_string(),
        what: Unsupported::Compression(99),
    }
    .to_string();
    assert!(shown.contains("99"), "圧縮方式の番号が落ちている: {shown}");
    assert!(shown.contains("readme.txt"), "{shown}");
}

#[test]
fn name_undecodable_display_carries_raw_bytes_and_encoding() {
    let shown = RefuseReason::NameUndecodable {
        index: 4,
        raw_hex: "8140fe".to_string(),
        encoding: "Shift_JIS",
    }
    .to_string();
    assert!(shown.contains("8140fe"), "生バイトが落ちている: {shown}");
    assert!(
        shown.contains("Shift_JIS"),
        "文字コード名が落ちている: {shown}"
    );
}

/// 長すぎる名前の表示は、番号・測った長さ・上限・先頭の一部を全て持ち、
/// 名前の全体は持たない（先頭は 32 単位まで）。
#[test]
fn path_too_long_display_carries_index_length_limit_and_a_bounded_head() {
    let head = "g/".to_string() + &"a".repeat(30);
    assert!(
        head.encode_utf16().count() <= 32,
        "見本の先頭が 32 単位を超えている"
    );
    let reason = RefuseReason::PathTooLong {
        index: 9,
        length: 201,
        limit: 200,
        head: head.clone(),
    };
    assert_eq!(reason.kind(), "PathTooLong");
    let shown = reason.to_string();
    assert!(shown.contains('9'), "エントリ番号が落ちている: {shown}");
    assert!(shown.contains("201"), "測った長さが落ちている: {shown}");
    assert!(shown.contains("200"), "上限が落ちている: {shown}");
    assert!(shown.contains(&head), "先頭の一部が落ちている: {shown}");
    // 先頭の一部の後ろに名前の続き（a が 31 個以上）が出ていない。
    assert!(
        !shown.contains(&"a".repeat(31)),
        "名前の全体が載っている: {shown}"
    );
}

#[test]
fn unsafe_path_display_carries_the_reason_detail() {
    let shown = RefuseReason::UnsafePath {
        index: 6,
        name: "CON.txt".to_string(),
        why: UnsafeWhy::InvalidWindowsName("CON".to_string()),
    }
    .to_string();
    assert!(shown.contains("CON"), "{shown}");
    assert!(shown.contains("CON.txt"), "{shown}");
}

#[test]
fn missing_install_txt_display_lists_the_top_level() {
    let shown = RefuseReason::MissingInstallTxt {
        top_level: vec!["emo2".to_string(), "docs".to_string()],
    }
    .to_string();
    assert!(shown.contains("emo2") && shown.contains("docs"), "{shown}");
}

#[test]
fn empty_package_display_lists_the_folders() {
    let shown = RefuseReason::EmptyPackage {
        folders: vec!["docs".to_string(), "extra".to_string()],
    }
    .to_string();
    assert!(shown.contains("docs") && shown.contains("extra"), "{shown}");
}

#[test]
fn unsupported_type_display_carries_what_was_found() {
    let shown = RefuseReason::UnsupportedType {
        found: Some("plugin".to_string()),
    }
    .to_string();
    assert!(shown.contains("plugin"), "{shown}");
}

/// `type` が無い場合の表示に Rust の綴り（`None`）を出さない。
#[test]
fn absent_values_are_shown_in_words_not_in_rust_syntax() {
    let no_type = RefuseReason::UnsupportedType { found: None }.to_string();
    assert_eq!(no_type, "対応していない種別: （指定なし）");

    let no_target = RefuseReason::TargetGhostMissing { target: None }.to_string();
    assert_eq!(no_target, "宛先のゴーストが無い: （指定なし）");

    let named_target = RefuseReason::TargetGhostMissing {
        target: Some("emo2".to_string()),
    }
    .to_string();
    assert_eq!(named_target, "宛先のゴーストが無い: emo2");
}

#[test]
fn case_collision_display_names_both_sides() {
    let shown = RefuseReason::CaseCollision {
        a: "A.txt".to_string(),
        b: "a.txt".to_string(),
    }
    .to_string();
    assert!(
        shown.contains("A.txt") && shown.contains("a.txt"),
        "{shown}"
    );
}

#[test]
fn refused_display_carries_the_archive_path_and_the_reason() {
    let shown = NarError::Refused {
        archive: PathBuf::from(r"C:\samples\emo2.nar"),
        reason: RefuseReason::MissingRequiredKey { key: "directory" },
    }
    .to_string();
    // `PathBuf` は thiserror が `.display()` を通すので、
    // Debug の引用符は付かない（付いたらここが赤くなる）。
    assert_eq!(
        shown,
        r"C:\samples\emo2.nar: 拒否: 必須キー directory が無い"
    );
}

#[test]
fn io_display_carries_phase_path_and_source() {
    let shown = NarError::Io {
        archive: PathBuf::from(r"C:\samples\emo2.nar"),
        phase: IoPhase::Commit,
        path: PathBuf::from(r"C:\root\ghost\emo2"),
        source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "使用中"),
        committed: Vec::new(),
        rolled_back: true,
        survivors: Box::default(),
    }
    .to_string();
    // 2 つの `PathBuf` が引用符無しで出る。
    assert!(
        shown.starts_with(r"C:\samples\emo2.nar: Commit で I/O に失敗: C:\root\ghost\emo2: "),
        "書式が崩れている: {shown}"
    );
    assert!(shown.contains("使用中"), "元の失敗が落ちている: {shown}");
}

#[test]
fn io_keeps_what_was_committed_and_whether_it_was_rolled_back() {
    let element = InstalledElement {
        kind: ElementKind::Balloon,
        name: "kaku".to_string(),
        path: PathBuf::from(r"C:\root\balloon\kaku"),
        target_ghost: None,
        existing: ExistingState::New,
    };
    let survivor = SurvivingTree {
        destination: PathBuf::from(r"C:\root\ghost\emo2"),
        path: PathBuf::from(r"C:\root\.nar-work\1-0\old-0"),
    };
    let err = NarError::Io {
        archive: PathBuf::from(r"C:\samples\emo2.nar"),
        phase: IoPhase::Rollback,
        path: PathBuf::from(r"C:\root\ghost\emo2"),
        source: std::io::Error::other("失敗"),
        committed: vec![element.clone()],
        rolled_back: false,
        survivors: vec![survivor.clone()].into(),
    };
    match err {
        NarError::Io {
            phase,
            committed,
            rolled_back,
            survivors,
            ..
        } => {
            assert_eq!(phase, IoPhase::Rollback);
            assert_eq!(committed, vec![element]);
            assert!(!rolled_back);
            assert_eq!(*survivors, [survivor]);
        }
        other => panic!("Io を期待した: {other}"),
    }
}

/// 警告の変種名。ワイルドカードの腕を持たないので、変種を足すとここが
/// コンパイルエラーになる＝「8 種」の主張が恒真にならない。
fn warning_name(warning: &ManifestWarning) -> &'static str {
    match warning {
        ManifestWarning::UnsupportedCompanionKind { .. } => "UnsupportedCompanionKind",
        ManifestWarning::CompanionOnNonGhost { .. } => "CompanionOnNonGhost",
        ManifestWarning::IgnoredKey { .. } => "IgnoredKey",
        ManifestWarning::RefreshIgnoredForSupplement => "RefreshIgnoredForSupplement",
        ManifestWarning::InvalidMaskEntry { .. } => "InvalidMaskEntry",
        ManifestWarning::SourceDirectoryCleaned { .. } => "SourceDirectoryCleaned",
        ManifestWarning::CompanionNotSearched { .. } => "CompanionNotSearched",
        ManifestWarning::AcceptIgnoredForFreeShell { .. } => "AcceptIgnoredForFreeShell",
    }
}

#[test]
fn manifest_warnings_are_eight_and_carry_their_key() {
    let warnings = [
        ManifestWarning::UnsupportedCompanionKind {
            key: "headline0".to_string(),
        },
        ManifestWarning::CompanionOnNonGhost {
            key: "balloon.directory".to_string(),
        },
        ManifestWarning::IgnoredKey {
            key: "bootghost".to_string(),
        },
        ManifestWarning::RefreshIgnoredForSupplement,
        ManifestWarning::InvalidMaskEntry {
            key: "refreshundeletemask".to_string(),
            value: "..".to_string(),
        },
        ManifestWarning::SourceDirectoryCleaned {
            key: "balloon0.source.directory".to_string(),
            written: "../extra\\bal1".to_string(),
            read: "extra/bal1".to_string(),
        },
        ManifestWarning::CompanionNotSearched {
            key: "balloon2.directory".to_string(),
        },
        ManifestWarning::AcceptIgnoredForFreeShell {
            value: "さくら".to_string(),
        },
    ];
    for warning in &warnings {
        warning_name(warning);
    }
    assert!(warnings[0].to_string().contains("headline0"));
    assert!(warnings[1].to_string().contains("balloon.directory"));
    assert!(warnings[2].to_string().contains("bootghost"));
    assert!(!warnings[3].to_string().is_empty());
    let mask = warnings[4].to_string();
    assert!(
        mask.contains("refreshundeletemask") && mask.contains(".."),
        "{mask}"
    );
    // 鍵・書かれていた値・取り除いた後の値の 3 つを落とさない。
    let cleaned = warnings[5].to_string();
    assert!(
        cleaned.contains("balloon0.source.directory")
            && cleaned.contains("../extra\\bal1")
            && cleaned.contains("extra/bal1"),
        "{cleaned}"
    );
    // 知らない鍵の読み飛ばしと区別できる表示で、鍵を落とさない。
    let not_searched = warnings[6].to_string();
    assert!(
        not_searched.contains("balloon2.directory"),
        "{not_searched}"
    );
    assert_ne!(
        not_searched,
        ManifestWarning::IgnoredKey {
            key: "balloon2.directory".to_string(),
        }
        .to_string()
    );
    assert!(warnings[7].to_string().contains("さくら"));
}
