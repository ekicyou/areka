//! 最初の文字コードの優先順の決定（`decide_charset`）の単体テスト。

use areka_parsers::charset::DefaultEncoding;
use areka_shiori_client::Charset;

use super::{CharsetCandidate, decide_charset};

fn candidates<'a>(labels: [Option<&'a str>; 3]) -> [CharsetCandidate<'a>; 3] {
    let [first, second, third] = labels;
    [
        ("first", first, true),
        ("second", second, false),
        ("third", third, false),
    ]
    .map(|(key, label, forced)| CharsetCandidate { key, label, forced })
}

#[test]
fn the_first_readable_candidate_wins_and_carries_its_forced_flag() {
    for (labels, forced, source) in [
        (
            [Some("EUC-JP"), Some("UTF-8"), Some("UTF-8")],
            true,
            "first",
        ),
        ([None, Some("EUC-JP"), Some("UTF-8")], false, "second"),
        ([None, None, Some("EUC-JP")], false, "third"),
    ] {
        let decision = decide_charset(&candidates(labels), DefaultEncoding::Ansi);
        assert_eq!(decision.charset.name(), "EUC-JP", "{labels:?}");
        assert_eq!(decision.forced, forced, "{labels:?}");
        assert_eq!(decision.source, source, "{labels:?}");
        assert!(decision.rejected.is_empty(), "{labels:?}");
    }
}

#[test]
fn unreadable_candidates_are_skipped_and_listed_in_order() {
    let decision = decide_charset(
        &candidates([Some("UTF-16"), Some("nonsuch"), Some("EUC-JP")]),
        DefaultEncoding::Ansi,
    );

    assert_eq!(decision.charset.name(), "EUC-JP");
    assert!(!decision.forced);
    assert_eq!(decision.source, "third");
    assert_eq!(
        decision.rejected,
        [
            ("first", "UTF-16", "not_encodable"),
            ("second", "nonsuch", "unknown"),
        ]
    );
}

/// 採った候補より後ろは読まない。
#[test]
fn candidates_after_the_adopted_one_are_not_reported() {
    let decision = decide_charset(
        &candidates([Some("EUC-JP"), Some("nonsuch"), None]),
        DefaultEncoding::Ansi,
    );

    assert!(decision.rejected.is_empty());
}

#[test]
fn all_unreadable_or_absent_falls_to_the_default() {
    for (labels, rejected) in [
        ([None, None, None], 0),
        ([Some("a"), Some("b"), Some("c")], 3),
    ] {
        for (default, expected) in [
            (DefaultEncoding::Ansi, Charset::SHIFT_JIS),
            (DefaultEncoding::Utf8, Charset::UTF_8),
        ] {
            let decision = decide_charset(&candidates(labels), default);
            assert_eq!(decision.charset, expected);
            assert!(!decision.forced);
            assert_eq!(decision.source, "default");
            assert_eq!(decision.rejected.len(), rejected);
        }
    }
}
