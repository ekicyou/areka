//! 作者向けの文書 `doc/composite-shell.md` に載せた例が、書いたとおりに読めることを見る。

use std::path::Path;

use areka_emo_atlas::{AnimationLimits, AtlasTable, MemoryDecoder};
use areka_emo_compose::{BindSet, Composer, EmoWorld, KeyAnswer, PatternState, PlanItem};
use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::read_bindgroup_defaults;
use areka_parsers::shell::LenderId;

use super::tests::Roots;
use crate::shell_locator::{LoadMode, ShellSource};
use crate::shell_target::load_shell_target_from;

const DOC: &str = include_str!("../../../doc/composite-shell.md");

/// 1 画素の絵が抜き色で消えないように、絵の透過を使う。
const SELF_ALPHA: &str = "charset,UTF-8\nseriko.use_self_alpha,1\n";

/// 文書の中の、`charset,UTF-8` で始まる塊（例のファイル 1 本分）。
fn blocks() -> Vec<String> {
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

/// `surfaces.txt` の例（書いた順）。先の 2 つが借りるだけの例、残りが上書きと相手の画像の例。
fn examples() -> Vec<String> {
    let examples: Vec<_> = blocks().into_iter().filter(|b| b.contains('{')).collect();
    assert_eq!(examples.len(), 5, "surfaces.txt の例は 5 つ");
    examples
}

fn row(shell: &str, file: &str) -> (String, String) {
    (shell.to_string(), file.to_string())
}

/// 絵を番号ごとに持つ相手を置き、その絵を `dec` に入れる。
fn lender(roots: &Roots, dec: &mut MemoryDecoder, shell: &str, ids: &[u32]) {
    let dir = roots.dir(&format!("g/shell/{shell}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("descript.txt"), SELF_ALPHA).unwrap();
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
    let examples = &examples()[..2];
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

    let sakura = row("confiserie", "surface0.png");
    assert_eq!(
        shown,
        [
            [sakura.clone(), row("citypop", "surface10.png")],
            [sakura, row("marika", "surface0.png")],
        ]
    );
}

/// 合成した絵の中の画像 1 枚（持ち主のシェル名, ファイル名, 位置）。
type Drawn = (String, String, (i64, i64));

fn drawn_at(shell: &str, file: &str, at: (i64, i64)) -> Drawn {
    (shell.to_string(), file.to_string(), at)
}

/// 合成した絵に出る画像。`dress` は着ける自前の着せ替えの番号。
fn drawn(world: &EmoWorld, atlas: &AtlasTable, id: u32, dress: Option<u32>) -> Vec<Drawn> {
    let lenders = world.lenders();
    let binds = BindSet::from_ids(dress.map(|dress| lenders.gate(id, dress)));
    let plan = Composer::new()
        .plan(world, atlas, id, &binds, &PatternState::default())
        .expect("計画を組める");
    let images = plan.items.iter().filter_map(|item| match item {
        PlanItem::Image {
            element, transform, ..
        } => Some((atlas.key(*element), transform.offset())),
        _ => None,
    });
    images
        .map(|(key, at)| {
            let mut facts = (1..).map_while(|n| lenders.facts(LenderId(n)));
            let shell = facts.find(|facts| facts.set == key.set).map(|facts| {
                let dir = Path::new(&facts.key.lender.0);
                dir.file_name().unwrap().to_string_lossy().into_owned()
            });
            // 絵の組 0 は合成シェル自身。
            assert_eq!(shell.is_none(), key.set.0 == 0);
            drawn_at(shell.as_deref().unwrap_or("me"), key.rel_path.as_str(), at)
        })
        .collect()
}

#[test]
fn the_override_examples_in_the_authors_document_show_the_pictures_it_says() {
    let examples = examples();
    let descript = blocks().into_iter().find(|b| b.contains(".bindgroup"));
    let descript = descript.expect("着せ替えを登録する descript.txt の例");
    let roots = Roots::new(&[]);
    let mut dec = MemoryDecoder::new();
    lender(&roots, &mut dec, "confiserie", &[0, 1, 10]);
    lender(&roots, &mut dec, "marika", &[0]);
    let own = roots.dir("g/shell/me");
    let pictures = [
        "g/shell/me/smile.png",
        "g/shell/me/hat.png",
        "g/shell/marika/ribbon.png",
    ];
    for place in pictures {
        let file = roots.dir(place);
        std::fs::write(&file, "").unwrap();
        dec.insert(file, 1, 1, 4, vec![10, 20, 30, 255], true);
    }
    let registered = |descript: &str| {
        let text = format!("{descript}seriko.use_self_alpha,1\n");
        std::fs::write(own.join("descript.txt"), text).unwrap();
        read_bindgroup_defaults(&own, DefaultEncoding::Ansi)
    };
    let shown = |surfaces: &str, scope: u32, key: &str, dress: Option<u32>| {
        std::fs::write(own.join("surfaces.txt"), surfaces).unwrap();
        let read = |source: &ShellSource<'_>| {
            let mode = LoadMode::Display(AnimationLimits::current());
            load_shell_target_from(source, &dec, mode)
        };
        let mut target = roots.with_source(read).expect("例が読める");
        let world = target.take_world();
        let KeyAnswer::Surface(id) = world.surface_keys().resolve(Some(scope), key) else {
            panic!("{key} が解けない");
        };
        drawn(&world, target.atlas(), id, dress)
    };
    let face = |id: u32| drawn_at("confiserie", &format!("surface{id}.png"), (0, 0));
    let hat = drawn_at("me", "hat.png", (40, 12));

    let kero_line = "kero.bindgroup900.name,小物,帽子";
    let for_kero = registered(&format!("{descript}{kero_line}\n"));
    let sakura_only = registered(&descript);
    assert!(!sakura_only.contains_key(&1), "kero は着けられない");
    let sakura = &sakura_only[&0];
    let [name] = &sakura.names[..] else {
        panic!("着せ替えは 1 つ: {:?}", sakura.names);
    };
    assert!(sakura.default_on.is_empty(), "初めは着けない");
    let kero = &for_kero[&1].names[0];
    assert_eq!(
        (kero.id, &kero.category, &kero.part),
        (name.id, &name.category, &name.part)
    );
    let tag = format!(r"\![bind,{},{},1]", name.category, name.part);

    let [smile, dressed, parts] = &examples[2..] else {
        panic!("手を加える例は 3 つ");
    };
    for example in [smile, dressed, parts] {
        assert_eq!(shown(example, 1, "10", None), [face(10)], "kero の最初の絵");
    }

    assert_eq!(
        shown(smile, 0, "1", None),
        [drawn_at("me", "smile.png", (0, 0))]
    );
    assert_eq!(shown(smile, 0, "0", None), [face(0)]);

    for id in [0, 1] {
        let key = id.to_string();
        assert_eq!(shown(dressed, 0, &key, None), [face(id)]);
        let worn = shown(dressed, 0, &key, Some(name.id));
        assert_eq!(worn, [face(id), hat.clone()]);
    }
    let heading = "surface.append,confiserie:0-9";
    let widened = "surface.append,confiserie:0-9,confiserie:10";
    let kero_worn = |example: &str| shown(example, 1, "10", Some(name.id));
    assert_eq!(kero_worn(dressed), [face(10)], "0-9 に 10 番は入らない");
    let dressed = dressed.replace(&format!("{heading}\n"), &format!("{widened}\n"));
    assert_eq!(kero_worn(&dressed), [face(10), hat]);

    assert_eq!(
        shown(parts, 0, "500", None),
        [face(0), drawn_at("marika", "ribbon.png", (30, 10))]
    );

    for said in [
        tag.as_str(),
        "(40, 12) の位置に `hat.png`",
        "(30, 10) の位置に、`marika` の `ribbon.png`",
        kero_line,
        widened,
    ] {
        assert!(DOC.contains(said), "文書に無い: {said}");
    }
}
