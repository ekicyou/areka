//! 相手ごとの読み込みの記録の決定論テスト。

use areka_emo_atlas::{AnimationLimits, AtlasTable, MemoryDecoder};
use areka_parsers::shell::LenderId;
use log_capture_kit::{LineFormat, capture_lines};

use super::*;
use crate::shell_locator::LoadMode;
use crate::shell_target::load_shell_target_from;
use crate::shell_target::test_support::insert_solid;
use crate::shell_weave::limit_tests::mutual;
use crate::shell_weave::tests::{Roots, faces, sakura};

fn write(roots: &Roots, place: &str, file: &str, text: &str) {
    std::fs::write(roots.dir(place).join(file), text).expect("書ける");
}

fn pictures(roots: &Roots, rows: &[(&str, &str, u32)]) -> MemoryDecoder {
    let mut dec = MemoryDecoder::new();
    for &(place, name, side) in rows {
        insert_solid(
            &mut dec,
            &roots.dir(place),
            name,
            (side, side),
            [1, 2, 3, 255],
        );
    }
    dec
}

/// 読み込みの記録の行（根のフォルダは `<root>`、区切りは `/`）。
fn load(roots: &Roots, dec: &MemoryDecoder, mode: LoadMode) -> Vec<String> {
    let (_, lines) = capture_lines(LineFormat::LevelFields, || {
        roots.with_source(|source| load_shell_target_from(source, dec, mode).expect("読める"))
    });
    let root = roots.dir("").display().to_string();
    let spellings = [
        root.replace('\\', "\\\\"),
        root.clone(),
        root.to_lowercase().replace('\\', "/"),
    ];
    lines
        .into_iter()
        .map(|mut line| {
            for spelling in &spellings {
                line = line.replace(spelling.trim_end_matches(['\\', '/']), "<root>");
            }
            let line = line.replace("\\\\", "/").replace('\\', "/");
            match line.split_once(" reason=\"") {
                Some((head, tail)) if tail.ends_with(')') || tail.contains("(os error") => {
                    format!("{head} reason=\"<os>\"")
                }
                _ => line,
            }
        })
        .collect()
}

/// 欠けと崩れをひと通り持つ相手 `a` と、それを借りる合成シェル。
fn broken() -> (Roots, MemoryDecoder) {
    let a = "surface abc\n{\n}\n\
             descript\n{\nanimation-sort,sideways\n}\n\
             surface1\n{\nelement0,overlay,p1.png,0,0\nelement1,overlay,gone.png,0,0\n\
             element2,overlay,888,0,0\ncollisionex1,胸,region,nomask.png,255,0,0\n\
             animation1.interval,random,4\nanimation1.pattern0,overlay,777,0,0,0\n\
             animation2.interval,random,4\nanimation2.pattern0,auto,1,0,0,0\n}\n\
             surface2\n{\nelement0,overlay,p1.png,0,0\nelement1,overlay,gone.png,0,0\n}\n\
             sakura.surface.alias\n{\n7,[a:1,7.x]\n}\n\
             surface.alias\n{\n5,[x:1]\n}\n";
    let me = "surface0\n{\nelement0,overlay,me.png,0,0\n\
              animation1.interval,random,4\nanimation1.pattern0,overlay,555,0,0,0\n}\n\
              surface.alias\n{\n5,[a:1]\n}\n\
              sakura.surface.alias\n{\n10,[a:1,a:99,nobody:1,u:1,me:0]\n}\n\
              kero.surface.alias\n{\n10,[a:kero.2,a:kero.98,NoBody:kero.1,u:kero.1,g/ME:0,me:kero.1]\n}\n";
    let roots = Roots::new(&[("g/shell/a", a), ("g/shell/u", ""), ("g/shell/me", me)]);
    write(
        &roots,
        "g/shell/a",
        "descript.txt",
        "charset,UTF-8\nseriko.dpi,192\nsakura.bindgroup010.default,1\n",
    );
    write(
        &roots,
        "g/shell/a",
        "alias.txt",
        "sakura.surface.alias\n{\nbad,[x]\n}\n",
    );
    // 合成シェル自身の崩れた行は、ここでは記録しない（同じファイルを読む呼び手が出す）。
    write(
        &roots,
        "g/shell/me",
        "descript.txt",
        "charset,UTF-8\nsakura.bindgroup020.default,1\n",
    );
    std::fs::remove_file(roots.dir("g/shell/u/descript.txt")).expect("消せる");
    let dec = pictures(
        &roots,
        &[("g/shell/me", "me.png", 4), ("g/shell/a", "p1.png", 3)],
    );
    (roots, dec)
}

fn display() -> LoadMode {
    LoadMode::Display(AnimationLimits::current())
}

#[test]
fn a_display_load_records_each_lender_once_and_keeps_the_lenders_breakage_at_debug() {
    let (roots, dec) = broken();
    let lines = load(&roots, &dec, display());
    let loud: Vec<&str> = lines
        .iter()
        .filter(|line| !line.starts_with("level=DEBUG"))
        .filter(|line| !line.contains("message=self_alpha") && !line.contains("一覧が終わった"))
        .map(String::as_str)
        .collect();
    let got = loud.join("\n");
    assert_eq!(got, EXPECTED, "{got}");

    let debug: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("level=DEBUG"))
        .collect();
    let has = |words: &[&str]| {
        debug
            .iter()
            .any(|line| words.iter().all(|word| line.contains(word)))
    };
    for words in [
        &["コマの相手の面が", "surface_id=1", "name=\"a\""][..],
        &["指したサーフェスが無い", "surface=1", "element=2"],
        &[
            "描けない描画メソッドの pattern",
            "surface_id=1",
            "animation_id=2",
        ],
        &["循環", "surface_id=1", "animation_id=2"],
        &[
            "shell: surfaces.txt の animation-sort の値 `sideways` が ascend／descend でないので descend として組む",
            "folder=<root>/g/shell/a",
        ],
        &["surface abc"],
        &["alias.txt", "`x`"],
        &["event=\"shell_lender_line_refused\"", "5,[x:1]"],
    ] {
        assert!(has(words), "{words:?}\n{}", lines.join("\n"));
    }
}

#[test]
fn a_measuring_load_records_nothing_about_the_lenders() {
    let (roots, dec) = broken();
    let lines = load(&roots, &dec, LoadMode::Measure);
    assert!(
        lines.iter().all(|line| line.starts_with("level=DEBUG")
            && !line.contains("shell_lender")
            && !line.contains("name=\"a\"")),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn a_loop_of_bulk_rows_is_recorded_once_with_the_shells_in_it() {
    let next = |to: &str| faces(&[1]) + &sakura(&format!("*,[{to}:*]"));
    let roots = Roots::new(&[
        ("g/shell/a", &next("b")),
        ("g/shell/b", &next("a")),
        ("g/shell/me", &sakura("p/*,[a:*]\nq/*,[b:*]")),
    ]);
    let dec = pictures(
        &roots,
        &[("g/shell/a", "p1.png", 2), ("g/shell/b", "p1.png", 3)],
    );
    let lines = load(&roots, &dec, display());
    let of = |event: &str| {
        let event = format!("event=\"{event}\"");
        lines
            .iter()
            .filter(|line| line.contains(&event))
            .collect::<Vec<_>>()
    };
    let cycles = of("shell_lender_cycle");
    assert_eq!(cycles.len(), 1, "{cycles:?}");
    assert!(
        cycles[0].starts_with("level=WARN") && cycles[0].contains("shells=\"b → a → b\""),
        "{cycles:?}"
    );
    // 2 つの借り口が指すフォルダも 1 行で、画素はフォルダの分。
    let loaded = of("shell_lender_loaded");
    assert_eq!(loaded.len(), 2, "{loaded:?}");
    assert!(loaded[0].contains("surfaces=1 pixels=4"), "{loaded:?}");
    assert!(loaded[1].contains("surfaces=1 pixels=9"), "{loaded:?}");
}

#[test]
fn surfaces_refused_for_a_limit_are_one_error_per_lender_and_limit() {
    let roots = Roots::new(&[("g/shell/a", &faces(&[1, 2, 3]))]);
    let traced = roots.trace(&sakura("x,[a:1,a:2,a:3]\ny,[a:kero.1]"));
    let atlas = AtlasTable::new(Vec::new(), Vec::new(), Vec::new());
    let world = EmoWorld::build(&areka_parsers::shell::parse(""));
    let (_, lines) = capture_lines(LineFormat::LevelFields, || {
        log_lenders(&LenderLoad {
            traced: &traced,
            unfit: &[(LenderId(1), 2), (LenderId(2), 1)],
            over_lines: &[(LenderId(1), 3)],
            refused: &[],
            own_dpi: 96,
            dirs: &[],
            atlas: &atlas,
            bake_errors: &[],
            regions: &[],
            world: &world,
            dangling: &Default::default(),
            nest: &[],
            shapes: &[],
            own_clips: &[],
        })
    });
    let errors: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("level=ERROR"))
        .collect();
    assert_eq!(errors.len(), 2, "{lines:?}");
    for (line, words) in errors
        .iter()
        .zip([["{1, 2}", "番号"], ["{3}", "写す行の数"]])
    {
        assert!(
            line.contains("event=\"shell_lender_too_large\"")
                && words.iter().all(|word| line.contains(word)),
            "{line}"
        );
    }
    // 断った分は取り込んだ数に入れない（a は 1・2・3 のうち 1 だけが残る）。
    assert!(lines.iter().any(|l| l.contains("surfaces=1 ")), "{lines:?}");
}

#[test]
fn too_many_lenders_are_one_warning_and_none_while_measuring() {
    let roots = mutual(40);
    let me = sakura("p/*,[b:*]\nq,[b:kero.1]");
    write(&roots, "g/shell/me", "surfaces.txt", &me);
    write(&roots, "g/shell/me", "descript.txt", "charset,UTF-8\n");
    let dec = pictures(
        &roots,
        &[("g/shell/b", "p1.png", 2), ("g/shell/c", "p1.png", 2)],
    );
    let of = |mode| -> Vec<String> {
        let lines = load(&roots, &dec, mode).into_iter();
        lines
            .filter(|line| line.contains("shell_lender_"))
            .collect()
    };
    let lines = of(display());
    let warnings: Vec<_> = lines
        .iter()
        .filter(|l| !l.starts_with("level=INFO"))
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    for word in [
        "level=WARN",
        "event=\"shell_lender_too_many\"",
        "name=\"b\"",
        "borrower=\"<root>/g/shell/c\"",
        "lenders=1000",
        "limit=\"借り口の数\"",
        "借りるシェルかスコープを減らすこと",
    ] {
        assert!(warnings[0].contains(word), "{word}: {warnings:?}");
    }
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(of(LoadMode::Measure), Vec::<String>::new());
}

/// 相手の中の書き方の崩れは、自分自身を指す行も含めて相手の作者の問題なので `warn!` にしない。
#[test]
fn a_lender_naming_itself_stays_at_debug() {
    let b = faces(&[1]) + &sakura("self,[b:1]");
    let roots = Roots::new(&[("g/shell/b", &b), ("g/shell/me", &sakura("p/*,[b:*]"))]);
    let dec = pictures(&roots, &[("g/shell/b", "p1.png", 2)]);
    let lines = load(&roots, &dec, display());
    let refused: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("event=\"shell_lender_line_refused\""))
        .collect();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].starts_with("level=DEBUG") && refused[0].contains("text=\"b:1\""),
        "{refused:?}"
    );
}

#[test]
fn refused_headings_are_one_warning_each() {
    let body = "\n{\nelement1,overlay,me.png,1,1\n}\n";
    let headings = [
        "surface.append a:1",
        "surface,a:kero.1",
        "surface.append,a:0-9",
    ];
    let me = "surface0\n{\nelement0,overlay,me.png,0,0\n}\n".to_string()
        + &headings.map(|heading| format!("{heading}{body}")).concat();
    let roots = Roots::new(&[("g/shell/me", &me)]);
    let dec = pictures(&roots, &[("g/shell/me", "me.png", 4)]);
    let lines = load(&roots, &dec, display());
    let loud: Vec<&str> = (lines.iter().map(String::as_str))
        .filter(|l| l.starts_with("level=WARN") || l.starts_with("level=ERROR"))
        .collect();
    let got = loud.join("\n");
    assert_eq!(
        got,
        r#"level=WARN message=shell: 借りる書き方を断った event="shell_lender_line_refused" text="surface.append a:1" reason="見出しの語と相手の名前が , でなく空白で区切られている"
level=WARN message=shell: 借りる書き方を断った event="shell_lender_line_refused" text="a:kero.1" reason="見出しの番号に側が書かれている"
level=WARN message=shell: 見出しの相手が見つからない event="shell_lender_missing" name="a" file="surfaces.txt" heading="surface.append,a:0-9" searched=["<root>/g/shell", "<root>/shared"] reason="no_shell""#,
        "{got}"
    );
}

/// 組み立ての段と焼く段で見つかる崩れと、読めない設定を持つ相手 `a` を、両側で借りる合成シェル。
/// 合成シェルの 0 番も、`element0` を 2 度書いている。
fn broken_inside() -> (Roots, MemoryDecoder) {
    let a = "surface.append1\n{\nelement9,overlay,p1.png,0,0\n}\n\
             surface1\n{\nelement0,overlay,p1.png,0,0\nelement1,overlay,zero.png,0,0\n\
             element2,overlay,p1.png,0,0,--clipping,10,10,20,20\ncollision3,0,0,1,1,頭\n\
             animation4.interval,random,4\nanimation4.pattern0,overlay,1,0,0,0\n}\n\
             surface1\n{\nelement0,overlay,p1.png,1,1\ncollision3,0,0,2,2,胸\n\
             animation4.interval,random,5\nanimation4.pattern0,overlay,1,0,0,0\n}\n";
    let me = "surface0\n{\nelement0,overlay,me.png,0,0\n}\n\
              surface0\n{\nelement0,overlay,me.png,1,1\n}\n"
        .to_string()
        + &sakura("10,[a:1]")
        + "kero.surface.alias\n{\n10,[a:kero.1]\n}\n";
    let roots = Roots::new(&[("g/shell/a", a), ("g/shell/me", &me)]);
    write(
        &roots,
        "g/shell/a",
        "descript.txt",
        "charset,UTF-8\nseriko.use_self_alpha,maybe\nareka.colorspace,cmyk\nseriko.dpi,big\n\
         sakura.bindgroup010.default,1\nsakura.bindgroup2.name,帽子\n",
    );
    let dec = pictures(
        &roots,
        &[
            ("g/shell/me", "me.png", 4),
            ("g/shell/a", "p1.png", 3),
            ("g/shell/a", "zero.png", 0),
        ],
    );
    (roots, dec)
}

#[test]
fn breakage_found_while_building_names_the_lender_and_its_own_number_at_debug() {
    let (roots, dec) = broken_inside();
    let lines = load(&roots, &dec, display());
    let loud: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("level=WARN") || l.starts_with("level=ERROR"))
        .collect();
    assert_eq!(loud.len(), 1, "{loud:#?}");
    assert!(
        loud[0].contains("element番号の二重定義") && loud[0].contains("surface_id=0 element=0"),
        "{loud:?}"
    );

    let folder = "lender=\"<root>/g/shell/a\"";
    let clip = "clip=ElementClip { left: 10, top: 10, right: 20, bottom: 20 }";
    for (count, words) in [
        (2, &["対象 id が未存在", folder, " id=1"][..]),
        (
            2,
            &["element番号の二重定義", folder, "surface_id=1 element=0"],
        ),
        (
            2,
            &[
                "collision番号の二重定義",
                folder,
                "surface_id=1 collision=3",
            ],
        ),
        (
            2,
            &[
                "animation番号の二重定義",
                folder,
                "surface_id=1 animation_id=4",
            ],
        ),
        (
            2,
            &[
                "画像と重ならない",
                "name=\"a\" surface_id=1 element=2",
                clip,
            ],
        ),
        (1, &["0 寸", "path=<root>/g/shell/a/zero.png"]),
        (
            1,
            &[
                "descript.txt の読めない行",
                "folder=<root>/g/shell/a",
                "\"seriko.use_self_alpha,maybe\"",
                "\"areka.colorspace,cmyk\"",
                "\"seriko.dpi,big\"",
                "\"sakura.bindgroup010.default,1\"",
                "\"sakura.bindgroup2.name,帽子\"",
            ],
        ),
    ] {
        let found = lines.iter().filter(|line| {
            line.starts_with("level=DEBUG") && words.iter().all(|word| line.contains(word))
        });
        assert_eq!(found.count(), count, "{words:?}\n{}", lines.join("\n"));
    }

    assert_eq!(load(&roots, &dec, LoadMode::Measure), Vec::<String>::new());
}

/// 相手 `a` のフォルダと `surfaces.txt` を読む段で捨てるものは、両側で借りても 1 件 1 行。
#[test]
fn what_reading_a_lender_drops_is_one_debug_line_each() {
    let a = "surface1\n{\nelement0,overlay,p1.png,0,0\nelement1,nonsense,p1.png,0,0\n\
             element2,blend-add-glow,p1.png,0,0\nelement3,overlay,300,0,0\n\
             element4,overlay,888,0,0\nanimation1.interval,random,4\n\
             animation1.pattern0,overlay,777,0,0,0\n}\n\
             surface300\n{\nelement0,overlay,p1.png,0,0\n}\n";
    let me = "surface0\n{\nelement0,overlay,me.png,0,0\n}\n".to_string()
        + &sakura("10,[a:1]")
        + "kero.surface.alias\n{\n10,[a:kero.1]\n}\n";
    let roots = Roots::new(&[("g/shell/a", a), ("g/shell/me", &me)]);
    for file in [
        "300.png",
        "surface02.png",
        "surface2.png",
        "surface99999999999.png",
    ] {
        write(&roots, "g/shell/a", file, "");
    }
    let dec = pictures(
        &roots,
        &[("g/shell/me", "me.png", 4), ("g/shell/a", "p1.png", 3)],
    );
    let lines = load(&roots, &dec, display());
    let all = lines.join("\n");
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("level=WARN") || l.starts_with("level=ERROR")),
        "{all}"
    );

    let folder = "folder=<root>/g/shell/a";
    let undrawn = "描けない描画メソッドの element定義";
    for (count, words) in [
        (2, &[undrawn, folder][..]),
        (
            1,
            &[
                undrawn,
                folder,
                "heading=\"surface1\" element=\"1\" method=\"nonsense\"",
            ],
        ),
        (
            1,
            &[
                undrawn,
                folder,
                "heading=\"surface1\" element=\"2\" method=\"blend-add-glow\"",
            ],
        ),
        (
            1,
            &[
                "同じ番号へ解決する面の画像が複数在る",
                folder,
                "surface_id=2 adopted=\"surface02.png\" dropped=[\"surface2.png\"]",
            ],
        ),
        (
            1,
            &["面の番号として大きすぎる", folder, "surface99999999999.png"],
        ),
        (
            1,
            &["サーフェスとして読んだ", folder, "files={\"300.png\"}"],
        ),
        (
            2,
            &["コマの相手の面が", "name=\"a\" surface_id=1 targets={777}"],
        ),
    ] {
        let found = lines.iter().filter(|line| {
            line.starts_with("level=DEBUG") && words.iter().all(|word| line.contains(word))
        });
        assert_eq!(found.count(), count, "{words:?}\n{all}");
    }

    // 語を引く段の 1 行は、借りないシェルの測りの読みでも出る。
    let mut quiet = load(&roots, &dec, LoadMode::Measure);
    quiet.retain(|line| !line.contains("未知の合成メソッド名"));
    assert_eq!(quiet, Vec::<String>::new());
}

#[test]
fn an_own_missing_picture_stays_one_own_error_when_a_lender_borrows_back() {
    let me = "surface0\n{\nelement0,overlay,own_gone.png,0,0\n\
              collisionex1,胸,region,own_nomask.png,255,0,0\n}\n"
        .to_string()
        + &sakura("p/*,[a:*]");
    let a = faces(&[1]) + &sakura("x,[me:0]");
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/me", &me)]);
    let dec = pictures(&roots, &[("g/shell/a", "p1.png", 2)]);
    let lines = load(&roots, &dec, display());
    let count = |words: &str| lines.iter().filter(|line| line.contains(words)).count();
    let all = lines.join("\n");
    assert_eq!(count("shell bake で脱落した element"), 1, "{all}");
    assert_eq!(count("region の画像が読めない"), 1, "{all}");
    assert_eq!(count("shell_lender_picture_unreadable"), 0, "{all}");
}

const EXPECTED: &str = r#"level=WARN message=shell: surfaces.txt の版の宣言（宣言なし（0 として読む））とブレス `surface0` の `animation1.interval,random,4` の書式が食い違うが読んだ
level=WARN message=shell: コマの相手の面が宣言も画像も無い（描かずに続行） surface_id=0 target=555
level=INFO message=shell: 借りる相手を読んだ event="shell_lender_loaded" name="a" borrower="<root>/g/shell/me" folder=<root>/g/shell/a tier=Home surfaces=2 pixels=9
level=WARN message=shell: 借りる相手に無い番号は使わない event="shell_lender_surface_missing" name="a" surfaces={98, 99}
level=WARN message=shell: seriko.dpi が違う相手の絵を原寸で取り込む event="shell_lender_dpi_differs" name="a" own=96 lender=192
level=WARN message=shell: 借りる相手が見つからない event="shell_lender_missing" name="nobody" searched=["<root>/g/shell", "<root>/shared"] reason="no_shell"
level=WARN message=shell: 借りる相手が読めない event="shell_lender_missing" name="u" file=<root>/g/shell/u/descript.txt reason="<os>"
level=WARN message=shell: 借りる書き方を断った event="shell_lender_line_refused" text="5,[a:1]" reason="頭の無い surface.alias の鍵が数字だけ"
level=WARN message=shell: 借りる書き方を断った event="shell_lender_line_refused" text="g/ME:0" reason="相手の名前が借りる側のシェル自身を指す"
level=WARN message=shell: 借りる書き方を断った event="shell_lender_line_refused" text="me:0" reason="相手の名前が借りる側のシェル自身を指す"
level=WARN message=shell: 借りる書き方を断った event="shell_lender_line_refused" text="me:kero.1" reason="相手の名前が借りる側のシェル自身を指す"
level=WARN message=shell: 借りる相手の絵が読めないので描かない event="shell_lender_picture_unreadable" name="a" files={"<root>/g/shell/a/gone.png", "<root>/g/shell/a/nomask.png"}"#;
