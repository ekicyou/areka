use super::*;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|a| a.to_string()).collect()
}

#[test]
fn no_args_selects_every_instruction() {
    assert_eq!(parse_args(&[]), Ok(Mode::Generate(INSTRUCTIONS.to_vec())));
}

#[test]
fn names_select_only_those_instructions() {
    assert_eq!(
        parse_args(&s(&["trial"])),
        Ok(Mode::Generate(vec!["trial"]))
    );
}

#[test]
fn check_selects_every_instruction() {
    assert_eq!(
        parse_args(&s(&["--check"])),
        Ok(Mode::Check(INSTRUCTIONS.to_vec()))
    );
}

#[test]
fn unknown_name_is_an_error() {
    assert!(parse_args(&s(&["no-such-instruction"])).is_err());
}

#[test]
fn check_with_names_is_an_error() {
    assert!(parse_args(&s(&["--check", "trial"])).is_err());
}

#[test]
fn out_line_is_read_and_rewritten_keeping_other_lines() {
    let text = "--out crates/x/src/bindings.rs\n--dead-code\n--filter\n  GetTickCount\n";
    assert_eq!(out_path(text), Some("crates/x/src/bindings.rs"));
    assert_eq!(
        rewrite_out(text, "target/tool-bindings-check/x.rs"),
        Some(
            "--out target/tool-bindings-check/x.rs\n--dead-code\n--filter\n  GetTickCount\n"
                .to_string()
        )
    );
}

#[test]
fn io_error_text_is_ascii() {
    let e = std::fs::read("target/tool-bindings-check/no-such-file").unwrap_err();
    let text = io_error_text(&e);
    assert!(text.is_ascii(), "{text}");
    assert!(text.contains("NotFound"), "{text}");
}

#[test]
fn missing_out_line_is_none() {
    let text = "--dead-code\n--filter GetTickCount\n";
    assert_eq!(out_path(text), None);
    assert_eq!(rewrite_out(text, "a.rs"), None);
}
