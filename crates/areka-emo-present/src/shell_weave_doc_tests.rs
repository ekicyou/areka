//! 作者向けの文書 `doc/composite-shell.md` に載せた例が、書いたとおりに読めることを見る。

use std::path::Path;

use areka_emo_atlas::{AnimationLimits, MemoryDecoder};
use areka_emo_compose::{EmoWorld, KeyAnswer};

use super::tests::Roots;
use crate::shell_locator::{LoadMode, ShellSource};
use crate::shell_target::load_shell_target_from;

const DOC: &str = include_str!("../../../doc/composite-shell.md");

/// 文書の中の、`charset,UTF-8` で始まる塊（`surfaces.txt` 1 本分の例）。
fn examples() -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in DOC.lines() {
        match (open.as_mut(), line.starts_with("```")) {
            (None, true) => open = Some(String::new()),
            (Some(_), true) => blocks.extend(open.take()),
            (Some(block), false) => {
                block.push_str(line);
                block.push('\n');
            }
            (None, false) => {}
        }
    }
    blocks.retain(|block| block.starts_with("charset,UTF-8\n"));
    blocks
}

/// 絵を番号ごとに持つ相手を置き、その絵を `dec` に入れる。
fn lender(roots: &Roots, dec: &mut MemoryDecoder, shell: &str, ids: &[u32]) {
    let dir = roots.dir(&format!("g/shell/{shell}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("descript.txt"), "charset,UTF-8\n").unwrap();
    for id in ids {
        let name = format!("surface{id}.png");
        std::fs::write(dir.join(&name), "").unwrap();
        dec.insert(dir.join(name), 1, 1, 4, vec![10, 20, 30, 255], true);
    }
}

/// 起動で最初に出すサーフェス（番号は `initial`）と `\s[key]` が指す絵の、持ち主のシェル名と絵の名前。
fn picture(world: &EmoWorld, scope: u32, key: &str, initial: u32) -> (String, String) {
    let keys = world.surface_keys();
    let KeyAnswer::Surface(id) = keys.resolve(Some(scope), key) else {
        panic!("{key} が解けない");
    };
    assert_eq!(keys.initial_surface(scope, initial), id, "scope {scope}");
    let (lender, number) = world.lenders().lent(id).expect("借りたサーフェス");
    let lender = &world.lenders().facts(lender).unwrap().key.lender.0;
    let shell = Path::new(lender).file_name().unwrap().to_string_lossy();
    let file = world.surface(id).unwrap().elements[0].path.as_str();
    assert!(file.contains(&number.to_string()));
    (shell.into_owned(), file.to_string())
}

#[test]
fn the_examples_in_the_authors_document_show_the_pictures_it_says() {
    let examples = examples();
    assert_eq!(examples.len(), 2, "surfaces.txt の例は 2 つ");
    let roots = Roots::new(&[]);
    let mut dec = MemoryDecoder::new();
    lender(&roots, &mut dec, "confiserie", &[0]);
    lender(&roots, &mut dec, "citypop", &[0, 10]);
    lender(&roots, &mut dec, "marika", &[0]);
    let own = roots.dir("g/shell/me");
    std::fs::write(own.join("descript.txt"), "charset,UTF-8\n").unwrap();

    let shown: Vec<_> = examples
        .iter()
        .map(|text| {
            std::fs::write(own.join("surfaces.txt"), text).unwrap();
            let read = |source: &ShellSource<'_>| {
                let mode = LoadMode::Display(AnimationLimits::current());
                load_shell_target_from(source, &dec, mode)
            };
            let mut target = roots.with_source(read).expect("例が読める");
            let world = target.take_world();
            [picture(&world, 0, "0", 0), picture(&world, 1, "10", 10)]
        })
        .collect();

    let row = |shell: &str, file: &str| (shell.to_string(), file.to_string());
    let sakura = row("confiserie", "surface0.png");
    assert_eq!(
        shown,
        [
            [sakura.clone(), row("citypop", "surface10.png")],
            [sakura, row("marika", "surface0.png")],
        ]
    );
}
