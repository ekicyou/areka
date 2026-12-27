use super::*;
use areka_shiori_client::pass_thru::SSTP_PASS_THRU;

fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

#[test]
fn unusable_names_are_refused() {
    for name in ["", " ", "a b", "a:b", "a\u{1}", "a\r\nb", "名前", "a\u{7f}"] {
        assert_eq!(
            PassThru::mcp(owned(&[(name, "v")])),
            Err(PairError::UnusableName(name.to_owned())),
            "{name:?}"
        );
    }
}

#[test]
fn names_that_already_carry_the_prefix_in_use_are_refused() {
    for (prefix, name) in [
        (MCP_PASS_THRU, "X-MCP-PassThru-Command"),
        (MCP_PASS_THRU, "x-mcp-PASSTHRU-Command"),
        (MCP_PASS_THRU, "X-MCP-PassThru-"),
        (SSTP_PASS_THRU, "x-sstp-passthru-Command"),
    ] {
        assert_eq!(
            PassThru::new(prefix, owned(&[(name, "v")])),
            Err(PairError::HasPrefix(name.to_owned())),
            "{prefix} {name}"
        );
    }
}

#[test]
fn names_that_differ_only_in_case_are_refused_with_both_spellings() {
    assert_eq!(
        PassThru::mcp(owned(&[("Mood", "1"), ("Other", "2"), ("mOOD", "3")])),
        Err(PairError::Duplicate("Mood".into(), "mOOD".into()))
    );
}

#[test]
fn values_with_line_breakers_are_refused() {
    for value in ["a\rb", "a\nb", "a\0b", "\r\n"] {
        assert_eq!(
            PassThru::mcp(owned(&[("Command", value)])),
            Err(PairError::LineBreak("Command".into())),
            "{value:?}"
        );
    }
}

#[test]
fn the_first_error_is_returned_pair_by_pair_in_the_order_of_checks() {
    let unusable = |name: &str| Err(PairError::UnusableName(name.into()));
    for (pairs, expected) in [
        // 1 組の中: 使えない名前 → 頭つき → 重なり → 値の改行。
        (
            &[("X-MCP-PassThru-a b", "\n")][..],
            unusable("X-MCP-PassThru-a b"),
        ),
        (
            &[("X-MCP-PassThru-a", "\n")],
            Err(PairError::HasPrefix("X-MCP-PassThru-a".into())),
        ),
        (
            &[("a", "1"), ("A", "\n")],
            Err(PairError::Duplicate("a".into(), "A".into())),
        ),
        // 組の間: 先の組の誤りが先。
        (
            &[("a", "\n"), ("", "1")],
            Err(PairError::LineBreak("a".into())),
        ),
    ] {
        assert_eq!(PassThru::mcp(owned(pairs)), expected, "{pairs:?}");
    }
}

#[test]
fn accepted_pairs_become_headers_of_either_route_unchanged() {
    let pairs = owned(&[
        ("Command", "status"),
        ("cOmmand2", "\u{1}"),
        ("Empty", ""),
        ("Spaces", " \t前後の空白\u{3000} "),
        ("!", "a: b"),
        ("~", "好感度=80"),
    ]);
    for (prefix, built) in [
        ("X-MCP-PassThru-", PassThru::mcp(pairs.clone())),
        (
            "X-SSTP-PassThru-",
            PassThru::new(SSTP_PASS_THRU, pairs.clone()),
        ),
    ] {
        let built = built.expect(prefix);
        let expected: Vec<_> = pairs
            .iter()
            .map(|(name, value)| (format!("{prefix}{name}"), value.clone()))
            .collect();
        assert_eq!(built.prefix(), prefix);
        assert_eq!(built.headers(), expected);
    }
}

#[test]
fn no_pairs_make_no_headers() {
    assert!(PassThru::mcp(vec![]).expect("空").headers().is_empty());
}
