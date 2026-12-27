//! `element` の画像の欄に書いた `シェル:名前` の決定論テスト。

use std::collections::BTreeSet;

use areka_emo_compose::ComposeMode;
use areka_parsers::shell::BLEND_ELEMENT_WORDS;

use super::*;
use crate::OffscreenRenderer;
use crate::gpu_atlas::tests::{assert_within_one, gamma_step};

const SELF_ALPHA: &str = "seriko.use_self_alpha,1\n";

fn descript(roots: &Roots, place: &str, rows: &str) {
    let text = format!("charset,UTF-8\n{rows}");
    std::fs::write(roots.dir(place).join("descript.txt"), text).unwrap();
}

/// 番号 `id` の、`element` を書いた順に重ねるブレス。
fn stack(id: u32, pictures: &[&str]) -> String {
    let rows = pictures.iter().enumerate();
    let rows: String = rows
        .map(|(at, picture)| format!("element{at},overlay,{picture},0,0\n"))
        .collect();
    format!("surface{id}\n{{\n{rows}}}\n")
}

fn pixels(loaded: &Loaded, id: u32) -> Vec<u8> {
    let picture = OffscreenRenderer::warp()
        .expect("WARP の描き手")
        .render(
            &loaded.world,
            loaded.target.atlas(),
            id,
            &BindSet::default(),
            &PatternState::default(),
        )
        .expect("描ける");
    picture.bytes().to_vec()
}

/// 焼いた絵の（組, 名前）。
fn baked(loaded: &Loaded) -> Vec<(u32, String)> {
    let atlas = loaded.target.atlas();
    (0..atlas.len() as u32)
        .map(|n| atlas.key(areka_emo_atlas::ElementId(n)))
        .map(|key| (key.set.0, key.rel_path.to_string()))
        .collect()
}

fn lines_with<'a>(loaded: &'a Loaded, words: &str) -> Vec<&'a str> {
    let lines = loaded.lines.iter().map(String::as_str);
    lines.filter(|line| line.contains(words)).collect()
}

#[test]
fn a_lender_named_only_by_an_element_lends_its_picture_once() {
    let me = VERSION.to_string()
        + &stack(0, &["p0.png", "a:hat.png", "G/A:hat.png"])
        + &stack(1, &["a:hat.png"]);
    let a = FACE.to_string() + &stack(20, &["unused.png"]) + &stack(21, &["e:hat.png"]);
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/e", ""), ("g/shell/me", &me)]);
    let every: &[&str] = &["p0.png", "hat.png", "p3.png", "p9.png", "unused.png"];
    let dec = painted(&roots, &[("g/shell/a", every), ("g/shell/me", every)]);
    let me = load(&roots, &dec);
    assert_eq!(
        elements(&me, 0),
        [(0, "p0.png", 0), (1, "hat.png", 1), (2, "hat.png", 1)]
    );
    assert_eq!(elements(&me, 1), [(0, "hat.png", 1)]);
    assert_eq!(
        baked(&me).into_iter().collect::<BTreeSet<_>>(),
        BTreeSet::from([(0, "p0.png".to_string()), (1, "hat.png".to_string())])
    );
    assert_eq!(baked(&me).len(), 2, "同じ絵は 1 回だけ焼く");
    assert_eq!(me.world.surface_ids().collect::<Vec<_>>(), [0, 1]);
    let facts = me.world.lenders().facts(LenderId(1)).unwrap();
    assert!(facts.direct && facts.key.borrower.1 == 0 && facts.key.lender.1 == 0);
    let read = lines_with(&me, "shell_lender_loaded");
    assert_eq!(
        read.len(),
        1,
        "使わないサーフェスの相手は読まない: {read:?}"
    );
    assert_eq!(loud(&me), Vec::<&str>::new());
}

#[test]
fn a_number_is_a_surface_first_then_a_picture_of_that_name() {
    let a = stack(5, &["p5.png", "6"])
        + "surface6\n{\nelement0,overlay,p6.png,1,1\nanimation1.interval,bind\n\
           animation1.pattern0,overlay,5,0,0,0\n}\n"
        + "surface100\n{\nelement0,overlay,5,2,3\n}\n";
    let me = VERSION.to_string()
        + "surface100\n{\nelement0,overlay,a:5,2,3\n}\n"
        + &stack(1, &["a:7", "a:99999999999", "a:p5.png"])
        + &stack(2, &["a:8"])
        + &stack(3, &["a:88888888888"]);
    let roots = two(&a, &me);
    let names = ["p5.png", "p6.png", "5.png", "7.png", "99999999999.png"];
    for name in names {
        std::fs::write(roots.dir("g/shell/a").join(name), "").unwrap();
    }
    let dec = painted(&roots, &[("g/shell/a", &names), ("g/shell/me", &names)]);
    let me = load(&roots, &dec);
    let alone = load_place(&roots, "g/shell/a", &dec);
    assert_eq!(portrait(&me, "me", 100), portrait(&alone, "a", 100));
    assert_eq!(
        surface(&me, 100).elements[0].kind,
        ElementKind::Surface(number(0, 5))
    );
    assert_eq!(animations(&me, number(0, 6)), [1]);
    assert_eq!(
        elements(&me, 1),
        [(0, "7.png", 1), (1, "99999999999.png", 1), (2, "p5.png", 1)]
    );
    assert!(!baked(&me).contains(&(1, "5.png".to_string())));
    let loud = loud(&me);
    assert_eq!(loud.len(), 2, "{loud:?}");
    assert!(
        loud.iter()
            .any(|l| l.contains("shell_lender_surface_missing")
                && l.contains("name=\"a\"")
                && l.contains("{8}"))
    );
    assert!(
        loud.iter()
            .any(|l| l.contains("shell_lender_line_refused") && l.contains("a:88888888888"))
    );
}

#[test]
fn a_name_outside_the_folder_of_the_lender_is_refused() {
    let refused = [
        "a:../x.png",
        "a:sub/../../x.png",
        "G/A:/x.png",
        "../a:x.png",
        "me:x.png",
    ];
    let me = VERSION.to_string() + &stack(0, &["p0.png"]) + &stack(1, &refused);
    let roots = two("", &me);
    let mut dec = painted(&roots, &[("g/shell/me", &["p0.png"])]);
    for place in ["g/shell/a", "g/shell/me", "g/shell", "g"] {
        for name in refused
            .iter()
            .copied()
            .chain(["x.png", "../x.png", "/x.png"])
        {
            insert_solid(&mut dec, &roots.dir(place), name, (4, 4), [1, 2, 3, 255]);
        }
    }
    let me = load(&roots, &dec);
    assert_eq!(baked(&me), [(0, "p0.png".to_string())]);
    let loud = loud(&me);
    assert_eq!(loud.len(), refused.len(), "{loud:#?}");
    for text in refused {
        let words = format!("text=\"{text}\"");
        let is = |l: &&&str| l.contains("shell_lender_line_refused") && l.contains(&words);
        assert_eq!(loud.iter().filter(is).count(), 1, "{text}: {loud:#?}");
    }
}

#[test]
fn a_drive_path_after_the_colon_is_neither_drawn_nor_silent() {
    let me = VERSION.to_string() + &stack(0, &["p0.png"]) + &stack(1, &["a:C:/x.png"]);
    let roots = two("", &me);
    let mut dec = painted(&roots, &[("g/shell/me", &["p0.png"])]);
    insert_solid(
        &mut dec,
        std::path::Path::new("C:/"),
        "x.png",
        (4, 4),
        [1; 4],
    );
    let me = load(&roots, &dec);
    assert_eq!(baked(&me), [(0, "p0.png".to_string())]);
    assert_eq!(loud(&me).len(), 1, "{:?}", loud(&me));
    assert!(loud(&me)[0].contains("C:/x.png"));
}

#[test]
fn a_missing_picture_or_lender_is_one_line_with_the_name_of_the_lender() {
    let me = VERSION.to_string()
        + &stack(0, &["p0.png", "a:none.png", "a:hat.png"])
        + &stack(1, &["gone:hat.png", "Gone:5", "gone:hat.png", "p0.png"]);
    let roots = two("", &me);
    let dec = painted(
        &roots,
        &[
            ("g/shell/me", &["p0.png", "hat.png"]),
            ("g/shell/a", &["hat.png"]),
        ],
    );
    let me = load(&roots, &dec);
    assert_eq!(baked(&me).len(), 2, "{:?}", baked(&me));
    for id in [0, 1] {
        assert_eq!(pixels(&me, id).len(), 4 * 4 * 4, "残りは描く");
    }
    let loud = loud(&me);
    assert_eq!(loud.len(), 2, "{loud:#?}");
    assert!(
        loud.iter()
            .any(|l| l.contains("shell_lender_missing") && l.contains("name=\"gone\""))
    );
    assert!(
        loud.iter()
            .any(|l| l.contains("shell_lender_picture_unreadable")
                && l.contains("name=\"a\"")
                && l.contains("none.png"))
    );
}

#[test]
fn a_brace_for_a_lender_can_use_pictures_of_a_third_shell() {
    let me = VERSION.to_string()
        + &faces(&[0])
        + BOTH_SIDES
        + "surface,a:3\n{\nelement0,overlay,b:hat.png,0,0\nelement1,overlay,a:9,0,0\n}\n"
        + &append("surface.append0,a:4", "b:1");
    let roots = Roots::new(&[
        ("g/shell/a", FACE),
        ("g/shell/b", &faces(&[1])),
        ("g/shell/me", &me),
    ]);
    let dec = painted(
        &roots,
        &[
            ("g/shell/me", &["p0.png"]),
            ("g/shell/a", &["p3.png", "p9.png"]),
            ("g/shell/b", &["p1.png", "hat.png"]),
        ],
    );
    let me = load(&roots, &dec);
    let nine = number(0, 9).to_string();
    let one = number(2, 1).to_string();
    for k in [0, 1] {
        let replaced = elements(&me, number(k, 3));
        assert_eq!(replaced, [(0, "hat.png", 3), (1, nine.as_str(), 0)]);
        assert!(elements(&me, number(k, 4)).contains(&(5, one.as_str(), 0)));
    }
    assert!(elements(&me, 0).contains(&(5, one.as_str(), 0)));
    assert_eq!(loud(&me), Vec::<&str>::new());
}

/// `c` と `d` の絵とサーフェスを、サーフェスでも `c` への上書きでも使う相手。
fn b_with_pictures() -> String {
    VERSION.to_string()
        + &stack(
            3,
            &["p3.png", "c:hat.png", "c:9", "c:../x.png", "gone:x.png"],
        )
        + &stack(5, &["p5.png"])
        + "surface4\n{\nelement0,overlay,3,0,0\nelement1,overlay,c:3,1,1\n}\n"
        + "surface.append,c:3\n{\nelement5,overlay,d:hat.png,0,0\nelement6,overlay,c:4,0,0\n\
           element7,overlay,5,0,0\n}\n"
}

#[test]
fn pictures_a_lender_borrows_look_the_same_as_when_the_lender_is_used_alone() {
    for (rows, ids) in [("b/*,[b:*]", &[3, 4, 5][..]), ("x,[b:4]", &[3, 4])] {
        let me = VERSION.to_string() + &faces(&[0]) + &sakura(rows) + &stack(1, &["c:hat.png"]);
        let (roots, dec) = dressed(&[
            ("g/shell/c", FACE),
            ("g/shell/d", ""),
            ("g/shell/b", &b_with_pictures()),
            ("g/shell/me", &me),
        ]);
        let me = load(&roots, &dec);
        let alone = load_place(&roots, "g/shell/b", &dec);
        for &id in ids {
            let through = at(&me, ("me", 0), ("b", 0), id);
            assert_eq!(
                portrait(&me, "me", through),
                portrait(&alone, "b", id),
                "{id}"
            );
            assert!(pixels(&me, through) == pixels(&alone, id), "{id}");
        }
        let through = at(&me, ("b", 0), ("c", 0), 3);
        let lent = portrait(&me, "me", through);
        assert_eq!(
            lent,
            portrait(&alone, "b", at(&alone, ("b", 0), ("c", 0), 3))
        );
        for words in [
            "element5 d:hat.png",
            "element6 (\"c\", 4)",
            "element7 (\"b\", 5)",
        ] {
            assert!(lent.iter().any(|l| l.contains(words)), "{words}: {lent:#?}");
        }
        let hats = baked(&me).into_iter().filter(|(_, name)| name == "hat.png");
        assert_eq!(hats.count(), 2, "c と d を 1 枚ずつ");
        let refused = lines_with(&me, "c:../x.png");
        assert!(refused.len() == 1 && refused[0].starts_with("level=DEBUG"));
        let loud = loud(&me);
        assert!(
            loud.len() == 1 && loud[0].contains("shell_lender_missing"),
            "{loud:?}"
        );
    }
}

#[test]
fn a_lender_in_another_ghost_looks_for_its_pictures_from_its_own_place() {
    let me = VERSION.to_string() + &stack(0, &["h/b:3"]);
    let roots = Roots::new(&[
        ("h/shell/b", &stack(3, &["c:hat.png"])),
        ("h/shell/c", ""),
        ("g/shell/c", ""),
        ("g/shell/me", &me),
    ]);
    let dec = painted(&roots, &[("h/shell/c", &["hat.png"])]);
    let me = load(&roots, &dec);
    assert_eq!(baked(&me), [(2, "hat.png".to_string())]);
    assert_eq!(loud(&me), Vec::<&str>::new());
}

/// 幅 2 の絵。`[b, g, r]` と不透明度を画素ごとに書く。
fn insert_two(dec: &mut MemoryDecoder, dir: &std::path::Path, name: &str, pixels: [[u8; 4]; 2]) {
    let premultiplied = pixels.map(|[b, g, r, a]| {
        let scale = |v: u8| ((u32::from(v) * u32::from(a) + 127) / 255) as u8;
        [scale(b), scale(g), scale(r), a]
    });
    dec.insert(dir.join(name), 2, 1, 8, premultiplied.concat(), true);
    dec.insert_unmultiplied(
        dir.join(name),
        areka_emo_atlas::DecodedImage {
            width: 2,
            height: 1,
            stride: 8,
            bgra: pixels.concat(),
            has_alpha: true,
        },
    );
}

/// 色空間の違う絵の重なりは、相手の絵を先に自前の色空間へ直して描いた自前だけのシェルと同じになる。
#[test]
fn own_and_lent_pictures_in_one_surface_are_read_in_their_own_colour_space() {
    let under = [[200, 40, 90, 255], [30, 220, 120, 160]];
    let over = [[60, 100, 180, 128], [120, 50, 20, 200]];
    let converted = over.map(|[b, g, r, a]| [gamma_step(b), gamma_step(g), gamma_step(r), a]);
    let order = |under: &str, over: &str| stack(0, &[under, over]) + &stack(1, &[over, under]);
    let me = VERSION.to_string() + &order("under.png", "a:over.png");
    let plain = VERSION.to_string() + &order("under.png", "over.png");
    let roots = Roots::new(&[
        ("g/shell/a", ""),
        ("g/shell/plain", &plain),
        ("g/shell/me", &me),
    ]);
    let mut dec = MemoryDecoder::new();
    let linear = format!("{SELF_ALPHA}areka.colorspace,linear\n");
    descript(&roots, "g/shell/a", &linear);
    insert_two(&mut dec, &roots.dir("g/shell/a"), "over.png", over);
    for place in ["g/shell/me", "g/shell/plain"] {
        descript(&roots, place, SELF_ALPHA);
        insert_two(&mut dec, &roots.dir(place), "under.png", under);
        insert_two(&mut dec, &roots.dir(place), "over.png", converted);
    }
    let same_values = {
        descript(&roots, "g/shell/a", SELF_ALPHA);
        let same = pixels(&load(&roots, &dec), 0);
        descript(&roots, "g/shell/a", &linear);
        same
    };
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let [mixed, plain] = ["g/shell/me", "g/shell/plain"].map(|place| {
            let mut loaded = load_place(&roots, place, &dec);
            loaded.target.set_compose_mode(mode);
            loaded.world = loaded.target.build_world();
            loaded
        });
        for id in [0, 1] {
            let (got, want) = (pixels(&mixed, id), pixels(&plain, id));
            assert_within_one(&got, &want, &format!("{mode:?} {id}"));
        }
    }
    let mixed = pixels(&load(&roots, &dec), 0);
    let far = |(a, b): (&u8, &u8)| a.abs_diff(*b) > 10;
    assert!(
        mixed.iter().zip(&same_values).any(far),
        "色空間の宣言が効く: {mixed:?} {same_values:?}"
    );
}

#[test]
fn a_lent_picture_follows_the_transparency_of_the_lender() {
    let me = VERSION.to_string() + &stack(0, &["a:p.png"]) + &stack(1, &["p.png"]);
    let roots = two("", &me);
    let picture = [[10, 20, 30, 255], [200, 100, 50, 255]];
    let mut dec = MemoryDecoder::new();
    for (place, rows) in [
        ("g/shell/a", "seriko.use_self_alpha,0\n"),
        ("g/shell/me", SELF_ALPHA),
    ] {
        descript(&roots, place, rows);
        insert_two(&mut dec, &roots.dir(place), "p.png", picture);
    }
    let me = load(&roots, &dec);
    let alpha = |id| [pixels(&me, id)[3], pixels(&me, id)[7]];
    assert_eq!(alpha(0), [0, 255], "左上の色を抜く");
    assert_eq!(alpha(1), [255, 255]);
}

#[test]
fn every_method_and_option_draws_a_lent_picture_like_an_own_one() {
    let methods = BLEND_ELEMENT_WORDS.iter().copied();
    let methods = methods.chain([
        "overlay",
        "asis",
        "overlayfast",
        "replace",
        "interpolate",
        "reduce",
    ]);
    let options = ["", ",--clipping,0,0,1,1", ",--clipping,1,0,2,1"];
    let rows: Vec<(String, &str)> = methods
        .flat_map(|method| options.map(|option| (method.to_string(), option)))
        .collect();
    let text = |picture: &str| {
        let braces = rows.iter().enumerate().map(|(id, (method, option))| {
            format!(
                "surface{id}\n{{\nelement0,overlay,under.png,0,0\n\
                 element1,{method},{picture},0,0{option}\n}}\n"
            )
        });
        VERSION.to_string() + &braces.collect::<String>()
    };
    let roots = Roots::new(&[
        ("g/shell/a", ""),
        ("g/shell/plain", &text("over.png")),
        ("g/shell/me", &text("a:over.png")),
    ]);
    let mut dec = MemoryDecoder::new();
    for place in ["g/shell/a", "g/shell/plain", "g/shell/me"] {
        descript(&roots, place, SELF_ALPHA);
        let dir = roots.dir(place);
        insert_two(
            &mut dec,
            &dir,
            "under.png",
            [[200, 40, 90, 255], [30, 220, 120, 160]],
        );
        if place != "g/shell/me" {
            insert_two(
                &mut dec,
                &dir,
                "over.png",
                [[60, 100, 180, 128], [120, 50, 20, 200]],
            );
        }
    }
    let me = load(&roots, &dec);
    let plain = load_place(&roots, "g/shell/plain", &dec);
    for (id, row) in rows.iter().enumerate() {
        let id = id as u32;
        assert!(pixels(&me, id) == pixels(&plain, id), "{row:?}");
    }
    assert_ne!(pixels(&me, 0), pixels(&me, 1), "切り抜きが効く");
    assert_eq!(loud(&me).len(), loud(&plain).len());
}

fn clipped(heading: &str, picture: &str, clip: &str) -> String {
    format!("{heading}\n{{\nelement0,overlay,{picture},0,0,--clipping,{clip}\n}}\n")
}

#[test]
fn a_clip_that_cannot_work_on_what_the_lender_has_is_recorded() {
    let me = VERSION.to_string()
        + &sakura("x,[a:9]")
        + &clipped("surface1", "a:7", "0,0,2,2")
        + &clipped("surface2", "a:3", "0,0,2,2")
        + &clipped("surface3", "a:hat.png", "50,50,52,52")
        + &clipped("surface4", "a:7", "0,0,0,0")
        + &clipped("surface,a:9", "a:hat.png", "60,60,62,62");
    let roots = two(FACE, &me);
    std::fs::write(roots.dir("g/shell/a/7.png"), "").unwrap();
    let pictures: &[&str] = &["7.png", "hat.png", "p3.png", "p9.png"];
    let me = load(&roots, &painted(&roots, &[("g/shell/a", pictures)]));
    assert!(surface(&me, 1).elements[0].clip.is_some());
    assert_eq!(surface(&me, 2).elements[0].clip, None);
    let loud = loud(&me);
    assert_eq!(loud.len(), 4, "{loud:#?}");
    for words in ["surface2", "surface3", "surface4", "surface,a:9"] {
        let lines = loud.iter().filter(|l| l.contains(words));
        assert_eq!(lines.count(), 1, "{words}: {loud:#?}");
    }
    let off = loud.iter().find(|l| l.contains("surface3")).unwrap();
    assert!(
        off.contains("name=\"a\"") && off.contains("hat.png"),
        "{off}"
    );
    assert_eq!(
        lines_with(&me, "重ならない").len(),
        2,
        "同じ行を 2 回出さない"
    );
}

#[test]
fn a_clip_a_lender_wrote_on_a_number_is_judged_by_what_its_own_lender_has() {
    let b = VERSION.to_string()
        + &clipped("surface1", "c:7", "0,0,2,2")
        + &clipped("surface2", "c:3", "0,0,2,2");
    let me = VERSION.to_string() + &sakura("b/*,[b:*]");
    let roots = Roots::new(&[("g/shell/c", FACE), ("g/shell/b", &b), ("g/shell/me", &me)]);
    std::fs::write(roots.dir("g/shell/c/7.png"), "").unwrap();
    let dec = painted(&roots, &[("g/shell/c", &["7.png", "p3.png", "p9.png"])]);
    let me = load(&roots, &dec);
    let lines = lines_with(&me, "--clipping");
    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert!(lines[0].starts_with("level=DEBUG") && lines[0].contains("surface2"));
    assert_eq!(loud(&me), Vec::<&str>::new());
}

#[test]
fn adding_a_picture_of_another_shell_moves_no_number() {
    let me = |picture: &str| {
        VERSION.to_string() + &stack(0, &["p0.png", picture]) + &sakura("a/*,[a:*]\nb/*,[b:kero.*]")
    };
    let load_with = |picture: &str| {
        let roots = Roots::new(&[
            ("g/shell/a", &(FACE.to_string() + &sakura("d/*,[d:*]"))),
            ("g/shell/b", &faces(&[1, 2])),
            ("g/shell/c", &faces(&[4])),
            ("g/shell/d", &faces(&[6])),
            ("g/shell/me", &me(picture)),
        ]);
        let loaded = load(&roots, &MemoryDecoder::new());
        let lenders = loaded.world.lenders();
        let ids = loaded.world.surface_ids();
        ids.map(|id| {
            let lent = lenders.lent(id).map(|(k, n)| {
                let key = &lenders.facts(k).unwrap().key;
                let name =
                    |side: &(String, u32)| (side.0.rsplit('/').next().unwrap().to_string(), side.1);
                (name(&key.borrower), name(&key.lender), n)
            });
            (id, lent)
        })
        .collect::<BTreeSet<_>>()
    };
    let before = load_with("p0.png");
    assert!(before.len() > 6);
    assert_eq!(load_with("c:hat.png"), before);
    let after = load_with("c:4");
    assert!(after.is_superset(&before));
    assert_eq!(after.len(), before.len() + 1);
}

#[test]
fn measuring_reads_the_same_surfaces_without_records() {
    let me = VERSION.to_string() + &stack(0, &["a:hat.png", "a:3", "a:../x.png", "gone:x.png"]);
    let roots = two(FACE, &me);
    let dec = painted(&roots, &[("g/shell/a", &["hat.png", "p3.png", "p9.png"])]);
    let shown = load(&roots, &dec);
    let measured = load_as(&roots, "g/shell/me", &dec, LoadMode::Measure);
    assert_eq!(measured.lines, Vec::<String>::new());
    let ids = |l: &Loaded| l.world.surface_ids().collect::<Vec<_>>();
    assert_eq!(ids(&measured), ids(&shown));
    assert_eq!(elements(&measured, 0), elements(&shown, 0));
    assert_eq!(baked(&measured), baked(&shown));
}

#[test]
fn shells_that_use_each_other_stop_at_the_way_back() {
    let me = VERSION.to_string() + &stack(0, &["p0.png", "a:1"]);
    let roots = two(&stack(1, &["p1.png", "me:0"]), &me);
    let dec = painted(
        &roots,
        &[("g/shell/a", &["p1.png"]), ("g/shell/me", &["p0.png"])],
    );
    let me = load(&roots, &dec);
    assert_eq!(me.world.surface_ids().count(), 3);
    assert_eq!(pixels(&me, 0).len(), 4 * 4 * 4);
    let loud = loud(&me);
    assert_eq!(loud.len(), 1, "{loud:?}");
    assert!(
        loud[0].contains("shell_lender_cycle") && loud[0].contains("a → me → a"),
        "{loud:?}"
    );
}

#[test]
fn bulk_lines_that_no_key_reaches_make_no_loop() {
    let back = |to: &str, picture: &str| stack(1, &[picture]) + &sakura(&format!("*,[{to}:*]"));
    let me = VERSION.to_string() + &sakura("x,[b:1]");
    let roots = Roots::new(&[
        ("g/shell/b", &back("c", "c:1")),
        ("g/shell/c", &back("b", "b:p1.png")),
        ("g/shell/me", &me),
    ]);
    let dec = painted(&roots, &[("g/shell/b", &["p1.png"])]);
    assert_eq!(loud(&load(&roots, &dec)), Vec::<&str>::new());
}

#[test]
fn overrides_and_lent_pictures_write_nothing_under_the_lenders() {
    let me = VERSION.to_string()
        + "sakura.surface.alias\n{\n*,[a:*]\n}\n"
        + "surface,a:3\n{\nelement0,overlay,own.png,0,0\n}\n"
        + &append("surface.append,a:9", "own.png")
        + &stack(0, &["a:p3.png", "h/b:hat.png", "h/b:none.png"]);
    let roots = Roots::new(&[("g/shell/a", FACE), ("h/shell/b", ""), ("g/shell/me", &me)]);
    let dec = painted(
        &roots,
        &[
            ("g/shell/a", &["p3.png", "p9.png"]),
            ("h/shell/b", &["hat.png"]),
            ("g/shell/me", &["own.png"]),
        ],
    );
    let before = roots.listing();
    let loaded = load(&roots, &dec);
    assert_eq!(
        elements(&loaded, number(0, 3)),
        [(0, "own.png", 0)],
        "上書きが当たる"
    );
    assert_eq!(roots.listing(), before);
}
