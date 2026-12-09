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
        parse_args(&s(&["wintf", "wintf.dev"])),
        Ok(Mode::Generate(vec!["wintf", "wintf.dev"]))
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
    assert!(parse_args(&s(&["--check", "wintf"])).is_err());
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

#[test]
fn instruction_list_matches_instruction_files() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".txt").map(str::to_string)
        })
        .collect();
    files.sort();
    let mut listed: Vec<String> = INSTRUCTIONS.iter().map(|n| n.to_string()).collect();
    listed.sort();
    assert_eq!(listed, files);
}
