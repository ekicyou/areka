//! 束縛を公開する宣言の見張り。
//!
//! 生成した束縛は各 crate の非公開の module に置き、公開の module として出さず、中の名前を
//! 公開の道で出し直さない。`crates/**/*.rs` の注を除いた字面で、裸の `pub` に続く
//! `mod bindings` と、裸の `pub` の `use` の中に `bindings` の道を含むものを数え、
//! 1 件でもあれば赤にする。`pub(crate)` などの範囲つきの `pub` は公開ではないので数えない。
//! 先進坑（[`PILOT_WORKSPACE`]）は areka の workspace の外の独立した workspace で、束縛を公開する案を
//! 比べた記録そのものなので数えない。
//!
//! 走査の字面は本ファイルに逐語で現れないよう `concat!` で組む（本ファイルも走査の対象なので、
//! 逐語で置くと自分を拾う）。

mod workspace_scan;

use workspace_scan::{Hit, read_source, render, strip_comments, walk_workspace_sources};

const PUB: &str = "pub";

/// 自前の `[workspace]` と `Cargo.lock` を持ち、areka の workspace の外で組まれる先進坑。
const PILOT_WORKSPACE: &str = "crates/pilot/examples/pilot-windows-rs-next/";
const MOD_LABEL: &str = concat!("pub mod", " bindings");
const USE_LABEL: &str = concat!("pub", " use … bindings");

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `text[at..at + len]` の前後が識別子の文字でないか。
fn is_word(text: &str, at: usize, len: usize) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at + len..].chars().next();
    !before.is_some_and(is_ident_char) && !after.is_some_and(is_ident_char)
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word)
        .any(|(at, _)| is_word(text, at, word.len()))
}

/// 公開の宣言の `(1 始まりの行番号, 種類)` を返す（純関数）。
fn public_binding_declarations(src: &str) -> Vec<(usize, &'static str)> {
    let text = strip_comments(src);
    let mut found = Vec::new();
    for (at, _) in text.match_indices(PUB) {
        if !is_word(&text, at, PUB.len()) {
            continue;
        }
        let rest = text[at + PUB.len()..].trim_start();
        let kind = if let Some(after) = rest.strip_prefix("mod")
            && after.starts_with(char::is_whitespace)
        {
            let name = after.trim_start();
            (name.starts_with("bindings") && is_word(name, 0, "bindings".len()))
                .then_some(MOD_LABEL)
        } else if let Some(after) = rest.strip_prefix("use")
            && after.starts_with(char::is_whitespace)
        {
            let statement = after.split(';').next().unwrap_or(after);
            has_word(statement, "bindings").then_some(USE_LABEL)
        } else {
            None
        };
        if let Some(kind) = kind {
            found.push((text[..at].matches('\n').count() + 1, kind));
        }
    }
    found
}

fn hits_in(path: &str, src: &str) -> Vec<Hit> {
    public_binding_declarations(src)
        .into_iter()
        .map(|(line, kind)| Hit::new(path, line, kind))
        .collect()
}

#[test]
fn no_crate_declares_its_bindings_public() {
    let hits: Vec<Hit> = walk_workspace_sources()
        .iter()
        .filter(|path| !path.starts_with(PILOT_WORKSPACE))
        .flat_map(|path| hits_in(path, &read_source(path)))
        .collect();
    assert!(
        hits.is_empty(),
        "束縛を公開する宣言か、束縛の名前の公開の出し直しがある。束縛は非公開の `mod bindings;` に置くこと:\n{}",
        render(&hits)
    );
}

/// 較正: 公開の宣言の形はどれも 1 件ずつ当たり、非公開・範囲つき・注・別の名は当たらない。
#[test]
fn the_detector_flags_public_forms_and_ignores_private_ones() {
    let public = [
        format!("{PUB} mod bindings;"),
        format!("{PUB} mod bindings {{\n}}"),
        format!("{PUB}  mod\n    bindings;"),
        format!("{PUB} use bindings::*;"),
        format!("{PUB} use crate::bindings::HWND;"),
        format!("{PUB} use self::bindings as win;"),
        format!("{PUB} use crate::{{\n    bindings::HWND,\n    other::Thing,\n}};"),
    ];
    for sample in &public {
        assert_eq!(
            public_binding_declarations(sample).len(),
            1,
            "公開の宣言が当たらない: {sample}"
        );
    }

    let private = [
        "mod bindings;".to_owned(),
        "use crate::bindings::*;".to_owned(),
        format!("{PUB}(crate) mod bindings;"),
        format!("{PUB}(crate) use crate::bindings::HWND;"),
        format!("{PUB}(super) use bindings::HWND;"),
        format!("// {PUB} mod bindings;"),
        format!("/* {PUB} use crate::bindings::HWND; */"),
        format!("{PUB} mod bindings_tests;"),
        format!("{PUB} use crate::my_bindings::Thing;"),
        format!("{PUB} use crate::other::Thing;\nuse crate::bindings::HWND;"),
        format!("{PUB} fn bindings() {{}}"),
        format!("{PUB} module_bindings: u32,"),
    ];
    for sample in &private {
        assert_eq!(
            public_binding_declarations(sample),
            Vec::new(),
            "公開でない形が当たる: {sample}"
        );
    }
}

/// 較正: 実物のソースの末尾に公開の宣言を 1 つ足すと、その行の 1 件だけが返る。
#[test]
fn adding_one_public_declaration_to_a_real_source_turns_red() {
    let path = "crates/wintf/src/lib.rs";
    let src = read_source(path);
    assert_eq!(hits_in(path, &src), Vec::new());

    let added = format!("{src}\n{PUB} mod bindings;\n");
    let line = added.lines().count();
    assert_eq!(hits_in(path, &added), vec![Hit::new(path, line, MOD_LABEL)]);
}

/// 較正: 外す先進坑は今も列挙に在り、中に公開の案の記録を持つ（外す理由が消えたら外すのをやめる）。
#[test]
fn the_excluded_pilot_workspace_still_holds_public_bindings() {
    let pilot_hits: Vec<Hit> = walk_workspace_sources()
        .iter()
        .filter(|path| path.starts_with(PILOT_WORKSPACE))
        .flat_map(|path| hits_in(path, &read_source(path)))
        .collect();
    assert!(
        !pilot_hits.is_empty(),
        "先進坑に公開の宣言が無い（消えたか動いた）。PILOT_WORKSPACE を外す扱いをやめること"
    );
}
