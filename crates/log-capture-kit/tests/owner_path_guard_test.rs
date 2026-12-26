//! 再公開と配置の依存の見張り。
//!
//! 型と関数は、使う所が持ち主のクレートから直接引く（`structure.md` の「Import Organization」）。
//! [`REEXPORT_FREE_CRATES`] の `src/` の下に、ワークスペースの別のクレートの物を外へ出す
//! `pub use`・`pub extern crate` が 1 つでもあれば赤にする。非公開のモジュールの中の `pub use` も、
//! モジュールが後で公開されるとそのまま外へ出るので赤にする。
//! 同じファイルの中で別名やモジュールを 1 段はさむ形（`use areka_talk as t; pub use t::X;`）も当たる。
//! areka-placement の `Cargo.toml` は、依存の表のどれかに areka-ghost の行があれば赤にする。
//!
//! # 捕まえない物
//!
//! - 別のファイルやモジュールの別名を通した `pub use super::t::X`・`pub use crate::t::X`。
//! - 同じファイルの中で別名を 2 段はさむ形（`use areka_talk as t; use t::meta as m; pub use m::X;`）。
//! - 同じファイルの中で `*` で取り込んだ名前を通す形（`use areka_talk::*; pub use meta::X;`）。
//! - `pub type X = areka_talk::X;`、値を写した `pub const`、中で呼ぶだけの関数。
//! - マクロが作る `use` と `include!`。
//! - `pub(crate) use`。
//! - `Cargo.toml` で名前を変えた依存（`t = { package = "areka-talk" }`）と、`r#` の付いた名前。
//! - areka-placement が別のクレートを通して areka-ghost に届く依存（直接の行だけを見る）。
//!
//! # 誤って当たる形
//!
//! - 見張る 3 クレートに、ワークスペースのクレートと同じ名前の自分のモジュールを置いたとき。
//! - 別名はファイルの全体で集めるので、`mod tests` の中の `use areka_talk::meta;` と、外の自分の
//!   モジュールの `pub use meta::X;` が同じファイルに在るとき。

mod workspace_scan;

use std::collections::BTreeSet;

use workspace_scan::{
    Hit, ManifestLine, manifest_lines, mentions_crate, read_source, render, strip_comments,
    walk_workspace_sources, workspace_manifests,
};

const REEXPORT_FREE_CRATES: [&str; 3] = ["areka-sakura", "areka-kanade", "areka-ghost"];
const PLACEMENT_MANIFEST: &str = "crates/areka-placement/Cargo.toml";

/// `(1 始まりの行番号, 字)`。
type Token = (usize, String);

/// `crates/**/Cargo.toml` の `[package]` の `name`（`-` は `_` に直す）。
///
/// `[lib]` の `name` は集めない。試験用の DLL が `shiori` を名乗り、areka-kanade の自分のモジュールと
/// 同じ名前なので、集めると誤って当たる。
fn workspace_crate_names() -> BTreeSet<String> {
    workspace_manifests("")
        .iter()
        .flat_map(|(_, text)| manifest_lines(text))
        .filter(|line| line.section == "package")
        .filter_map(|line| {
            let (key, value) = line.text.split_once('=')?;
            (key.trim() == "name").then(|| value.trim().trim_matches(['"', '\'']).replace('-', "_"))
        })
        .collect()
}

/// 注と、文字列・文字のリテラルを除いた字を、名前・`::`・記号 1 字に分ける（純関数）。
///
/// `strip_comments` はリテラルの中身を残すので、文の見本の文字列に当たらないようここで捨てる。
fn code_tokens(src: &str) -> Vec<Token> {
    let chars: Vec<char> = strip_comments(src).chars().collect();
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    let mut out: Vec<Token> = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        i += 1;
        if is_name(c) {
            while i < chars.len() && is_name(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let hashes = chars[i..].iter().take_while(|c| **c == '#').count();
            if matches!(word.as_str(), "r" | "br" | "cr") && chars.get(i + hashes) == Some(&'"') {
                i += hashes + 1;
                while i < chars.len()
                    && !(chars[i] == '"'
                        && chars[i + 1..].iter().take_while(|c| **c == '#').count() >= hashes)
                {
                    i += 1;
                }
                i = (i + 1 + hashes).min(chars.len());
            } else {
                out.push((line, word));
            }
        } else if c == '"'
            || (c == '\'' && (chars.get(i) == Some(&'\\') || chars.get(i + 1) == Some(&'\'')))
        {
            while i < chars.len() && chars[i] != c {
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            i = (i + 1).min(chars.len());
        } else if c == ':' && chars.get(i) == Some(&':') {
            i += 1;
            out.push((line, "::".to_owned()));
        } else if !c.is_whitespace() {
            out.push((line, c.to_string()));
        }
        line += chars[start..i].iter().filter(|c| **c == '\n').count();
    }
    out
}

/// 取り込みの 1 項目。
struct Import {
    path: Vec<String>,
    alias: Option<String>,
}

impl Import {
    /// 道の最初の名前（先頭の `self::` は外す）。
    fn first(&self) -> Option<&String> {
        self.path.iter().find(|name| *name != "self")
    }

    /// 取り込んだ側で付く名前。
    fn bound_name(&self) -> Option<&String> {
        self.alias
            .as_ref()
            .or_else(|| self.path.iter().rfind(|name| *name != "self"))
    }
}

/// `use` の木を `tokens[*at]` から読み、項目ごとの道に広げる（純関数）。
fn expand_use_tree(tokens: &[Token], at: &mut usize, prefix: &[String], out: &mut Vec<Import>) {
    let mut path = prefix.to_vec();
    let mut alias = None;
    loop {
        let token = tokens.get(*at).map(|(_, text)| text.as_str());
        *at += 1;
        match token {
            None | Some("," | "}") => {
                if path.len() > prefix.len() {
                    out.push(Import {
                        path: std::mem::replace(&mut path, prefix.to_vec()),
                        alias: alias.take(),
                    });
                }
                if token != Some(",") {
                    return;
                }
            }
            Some("{") => {
                expand_use_tree(tokens, at, &path, out);
                path = prefix.to_vec();
            }
            Some("as") => {
                alias = tokens.get(*at).map(|(_, text)| text.clone());
                *at += 1;
            }
            Some("::") => {}
            Some(name) => path.push(name.to_owned()),
        }
    }
}

/// 別のクレートの物を外へ出す宣言の `(1 始まりの行番号, 出している道)` を返す（純関数）。
fn foreign_reexports(src: &str, crates: &BTreeSet<String>) -> Vec<(usize, String)> {
    let tokens = code_tokens(src);
    let text = |at: usize| tokens.get(at).map(|(_, text)| text.as_str());
    let mut public = Vec::new();
    let mut aliases = BTreeSet::new();
    for at in 0..tokens.len() {
        let tree = match (text(at), text(at + 1)) {
            // 型の境界の `use<'a, T>` は取り込みではない。
            (Some("use"), Some(next)) if next != "<" => at + 1,
            (Some("extern"), Some("crate")) => at + 2,
            _ => continue,
        };
        let len = tokens[tree..]
            .iter()
            .take_while(|(_, text)| text != ";")
            .count();
        let mut imports = Vec::new();
        expand_use_tree(&tokens[tree..tree + len], &mut 0, &[], &mut imports);
        if at > 0 && text(at - 1) == Some("pub") {
            let line = tokens[at - 1].0;
            public.extend(imports.into_iter().map(|import| (line, import)));
        } else {
            aliases.extend(
                imports
                    .iter()
                    .filter(|import| import.first().is_some_and(|name| crates.contains(name)))
                    .filter_map(|import| import.bound_name().cloned()),
            );
        }
    }
    public
        .into_iter()
        .filter(|(_, import)| {
            import
                .first()
                .is_some_and(|name| crates.contains(name) || aliases.contains(name))
        })
        .map(|(line, import)| (line, import.path.join("::")))
        .collect()
}

/// 依存の表のどれかで `package` を名指す行を返す（純関数）。
///
/// `[dependencies.<package>]` の形は見出しの 1 行だけを返す。
fn dependency_lines_on(manifest: &str, package: &str) -> Vec<ManifestLine> {
    manifest_lines(manifest)
        .into_iter()
        .filter(|line| line.section.contains("dependencies"))
        .filter(|line| {
            mentions_crate(&line.text, package)
                && (line.is_header || !mentions_crate(&line.section, package))
        })
        .collect()
}

fn sources_of(package: &str) -> Vec<String> {
    let src = format!("crates/{package}/src/");
    walk_workspace_sources()
        .into_iter()
        .filter(|path| path.starts_with(&src))
        .collect()
}

fn sample_crates() -> BTreeSet<String> {
    ["areka_talk", "dola"].map(str::to_owned).into()
}

#[test]
fn the_three_crates_reexport_nothing_from_other_crates() {
    let crates = workspace_crate_names();
    let hits: Vec<Hit> = REEXPORT_FREE_CRATES
        .iter()
        .flat_map(|package| sources_of(package))
        .flat_map(|path| {
            foreign_reexports(&read_source(&path), &crates)
                .into_iter()
                .map(move |(line, item)| Hit::new(path.clone(), line, item))
        })
        .collect();
    assert!(
        hits.is_empty(),
        "別のクレートの物を再公開している。型と関数は、使う所が持ち主のクレートから直接引くこと（structure.md の「Import Organization」）:\n{}",
        render(&hits)
    );
}

#[test]
fn placement_does_not_depend_on_ghost() {
    let hits: Vec<Hit> = dependency_lines_on(&read_source(PLACEMENT_MANIFEST), "areka-ghost")
        .into_iter()
        .map(|line| Hit::new(PLACEMENT_MANIFEST, line.line, line.text))
        .collect();
    assert!(
        hits.is_empty(),
        "areka-placement は areka-ghost に依存しない。areka-ghost の物は持ち主のクレートから直接引き、areka-ghost の型を使う部品は areka-runtime に置いて、配置は値かトレイトを引数で受けること:\n{}",
        render(&hits)
    );
}

/// 較正: 外へ出す形はどれも、出している項目ごとに 1 件ずつ当たる。
#[test]
fn foreign_reexports_are_found_in_every_form() {
    let samples: [(&str, &[(usize, &str)]); 19] = [
        ("pub use areka_talk::TalkId;", &[(1, "areka_talk::TalkId")]),
        ("pub use dola::cue::*;", &[(1, "dola::cue::*")]),
        ("pub use areka_talk;", &[(1, "areka_talk")]),
        ("pub use areka_talk as t;", &[(1, "areka_talk")]),
        ("pub use ::areka_talk::X;", &[(1, "areka_talk::X")]),
        ("pub use areka_talk::X as _;", &[(1, "areka_talk::X")]),
        (
            "pub use {areka_talk::X, crate::y};",
            &[(1, "areka_talk::X")],
        ),
        (
            "\npub\n  use areka_talk::{\n    A,\n    b::{self, C as D},\n};",
            &[
                (2, "areka_talk::A"),
                (2, "areka_talk::b::self"),
                (2, "areka_talk::b::C"),
            ],
        ),
        (
            "mod inner {\n    pub use dola::TimePoint;\n}",
            &[(2, "dola::TimePoint")],
        ),
        ("pub extern crate areka_talk;", &[(1, "areka_talk")]),
        ("pub extern crate areka_talk as t;", &[(1, "areka_talk")]),
        (
            "use areka_talk as t;\npub use t::TalkId;",
            &[(2, "t::TalkId")],
        ),
        (
            "pub use self::t::TalkId;\nuse areka_talk as t;",
            &[(1, "self::t::TalkId")],
        ),
        ("use areka_talk::meta;\npub use meta::X;", &[(2, "meta::X")]),
        (
            "use areka_talk::meta::{self};\npub use meta::X;",
            &[(2, "meta::X")],
        ),
        (
            "pub(crate) use areka_talk as t;\npub use t::X;",
            &[(2, "t::X")],
        ),
        (
            "extern crate areka_talk as t;\npub use t::X;",
            &[(2, "t::X")],
        ),
        // リテラルの終わりを読み違えると、後ろの本物を見落とす。
        (
            "const Q: char = '\"'; const E: &str = \"\\\"\";\nconst R: &str = r#\"\"\n\"#;\npub use dola::X;",
            &[(4, "dola::X")],
        ),
        (
            "fn f<'a>(x: &'a str) -> impl Sized + use<'a> { x }\npub use dola::X;",
            &[(2, "dola::X")],
        ),
    ];
    for (src, expected) in samples {
        let expected: Vec<(usize, String)> = expected
            .iter()
            .map(|(line, path)| (*line, (*path).to_owned()))
            .collect();
        assert_eq!(foreign_reexports(src, &sample_crates()), expected, "{src}");
    }
}

/// 較正: 自分の物・範囲つき・非公開・注・リテラルの中の字・外のクレートの物は当たらない。
#[test]
fn own_and_private_uses_are_ignored() {
    let samples = [
        "pub use contract::*;",
        "pub use shiori::ShioriBackend;",
        "pub use crate::sysvar::SystemVarSnapshot;",
        "pub use self::contract::Own;",
        "pub use super::dola::Own;",
        "pub use my_dola::Own;",
        "pub use contract::{dola, areka_talk::Own};",
        "pub use contract::Own as dola;",
        "pub use std::time::Duration;",
        "pub(crate) use areka_talk::X;",
        "pub(super) use dola::X;",
        "pub(in crate::talk) use areka_talk::X;",
        "pub(crate) extern crate areka_talk;",
        "use areka_talk::X;",
        "use areka_talk as t;\npub use contract::t;",
        "use areka_talk::{X, meta as m};\npub use meta::Own;",
        "use contract as t;\npub use t::Own;",
        "extern crate areka_talk;",
        "// pub use areka_talk::X;",
        "/// pub use areka_talk::X;\npub struct Own;",
        "/* pub use areka_talk::X; */",
        "const S: &str = \"pub use dola::X;\";",
        "const S: &str = \"\\\"pub use dola::X;\";",
        "const S: &str = r#\"\"pub use dola::X;\"#;",
        "const S: &[u8] = b\"\npub use dola::X;\n\";",
        "const S: &str = \"use areka_talk as t;\";\npub use t::Own;",
        "pub fn dola() {}",
        "pub struct Own { pub dola: u32 }",
    ];
    for src in samples {
        assert_eq!(
            foreign_reexports(src, &sample_crates()),
            Vec::new(),
            "{src}"
        );
    }
}

/// 較正: 依存の表の形はどれも 1 件ずつ当たり、注の行と別のクレートは当たらない。
#[test]
fn dependency_lines_are_found_in_every_table() {
    let line = "areka-ghost = { path = \"../areka-ghost\" }";
    for manifest in [
        format!("[dependencies]\n{line}\n"),
        format!("[dev-dependencies]\n{line}\n"),
        format!("[build-dependencies]\n{line}\n"),
        format!("[target.'cfg(windows)'.dependencies]\n{line}\n"),
        "[dependencies.areka-ghost]\npath = \"../areka-ghost\"\n".to_owned(),
        "[dependencies]\nx = { package = \"areka-ghost\", path = \"../g\" }\n".to_owned(),
    ] {
        assert_eq!(
            dependency_lines_on(&manifest, "areka-ghost").len(),
            1,
            "{manifest}"
        );
    }

    let clean = "[package]\nname = \"areka-ghost\"\n\n[dependencies]\n# areka-ghost = \"1\"\nareka-user-data = { path = \"../areka-user-data\" } # areka-ghost\n";
    assert!(dependency_lines_on(clean, "areka-ghost").is_empty());
}

/// 較正: 名前の集まりと 3 クレートのソースを実際に読めていて、1 行足すとその行だけが増える。
#[test]
fn the_scan_sees_real_sources_and_names() {
    let crates = workspace_crate_names();
    for name in ["dola", "areka_talk", "areka_shiori_client"] {
        assert!(crates.contains(name), "{name} が名前の集まりに無い");
    }
    assert!(!crates.contains("shiori"));
    for package in REEXPORT_FREE_CRATES {
        assert!(
            !sources_of(package).is_empty(),
            "{package} のソースを 1 つも読んでいない"
        );
    }

    let src = read_source("crates/areka-sakura/src/contract.rs");
    let added = format!("{src}\npub use areka_talk::TalkId;\n");
    let mut expected = foreign_reexports(&src, &crates);
    expected.push((added.lines().count(), "areka_talk::TalkId".to_owned()));
    assert_eq!(foreign_reexports(&added, &crates), expected);
}
