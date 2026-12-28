//! 小さいファイルから大きい手間が出ないことの決定論テスト。手間は、確保の数と、写した数で数える。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use alloc_count_kit::{AllocSession, AllocTally};
use areka_emo_atlas::{
    AlphaParams, AnimationLimits, AtlasTable, DecodedImage, ElementId, MemoryDecoder, PackConfig,
    PictureKind, SurfaceSet, bake, bake_quiet,
};
use areka_emo_compose::{ElementKind, element_kind};
use areka_parsers::package::BindGroupDefaults;
use areka_parsers::shell::{
    BoxDefinition, Element, Pattern, PatternWord, Surface, parse_all, pattern_word,
};
use log_capture_kit::{LineFormat, capture_lines};

use super::overrides::{NoteKind, TOO_LONG, TOO_MANY, aim_boxes};
use super::sets::{set_of, split_by_set};
use super::tests::{Roots, faces, sakura};
use super::*;
use crate::shell_locator::LoadMode;
use crate::shell_target::load_shell_target_from;
use crate::shell_target::test_support::insert_solid;

const VERSION: &str = "descript\n{\nversion,1\n}\n";
const NO_LIMIT: usize = usize::MAX;

/// `body` を `n` 回、`{}` を 0 からの番号に替えて並べる。
fn times(n: usize, body: &str) -> String {
    (0..n).map(|i| body.replace("{}", &i.to_string())).collect()
}

fn brace(heading: &str, body: &str) -> String {
    format!("{heading}\n{{\n{body}}}\n")
}

/// 0 から `sides` 個の側で、`lender` の同じ側をまとめて借りる行。
fn by_sides(sides: usize, lender: &str) -> String {
    let side = |n| match n {
        0 => String::new(),
        1 => "kero.".to_string(),
        n => format!("char{n}."),
    };
    let rows = (0..sides).map(|n| format!("{lender}{n}/*,[{lender}:{}*]\n", side(n)));
    sakura(&rows.collect::<String>())
}

fn woven(roots: &Roots, own: &str) -> Woven {
    let parsed = parse_all(own);
    let own = OwnShell {
        shell: parsed.shell,
        lent: &parsed.lent,
        images: &BTreeMap::new(),
        binds: &BindGroupDefaults::new(),
    };
    roots.with_source(|source| weave(source, own, UseSelfAlpha::Full, LoadRecords::Emit))
}

fn traced_within(roots: &Roots, own: &str, limits: Limits) -> Traced {
    let own = parse_all(own);
    roots.with_source(|source| {
        trace_within(source, &own.shell, &own.lent, LoadRecords::Emit, limits)
    })
}

fn tally<R>(run: impl FnOnce() -> R) -> AllocTally {
    let session = AllocSession::begin();
    session.window(run).1
}

/// 焼く段へ渡す前の、定義の全部の並び（追記はその範囲）。
fn all_braces(shell: &Shell) -> (Vec<Surface>, Range<usize>) {
    let mut all = shell.surfaces.clone();
    let start = all.len();
    all.extend(shell.appends.iter().map(|append| Surface {
        targets: append.targets.clone(),
        elements: append.elements.clone(),
        collisions: Vec::new(),
        animations: append.animations.clone(),
    }));
    for surface in &mut all {
        let image = |e: &Element| element_kind(&e.path) == ElementKind::Image;
        surface.elements.retain(image);
    }
    let end = all.len();
    (all, start..end)
}

/// 全部の組に全部のブレスとコマを置く、素直な分け方。
fn whole_in_every_set(all: &[Surface], woven: &Woven) -> Vec<Vec<Surface>> {
    let of_set = |set: u32| {
        let mut all = all.to_vec();
        for (at, surface) in all.iter_mut().enumerate() {
            let set_of = |lender| set_of(&woven.lenders, lender).0;
            surface.elements.retain(|e| set_of(e.path.lender()) == set);
            let owned = set_of(woven.writers[at]) == set;
            for animation in &mut surface.animations {
                let import = |p: &Pattern| pattern_word(p.method.as_str()) == PatternWord::Import;
                animation.patterns.retain(|p| owned || !import(p));
            }
        }
        all
    };
    (0..woven.dirs.len() as u32).map(of_set).collect()
}

#[test]
fn the_faces_are_moved_to_their_set_and_not_copied_for_each_shell() {
    let long = brace(
        "surface1-20",
        &(times(30, "animation0.pattern{},overlay,1,0,0,0\n") + "element0,overlay,p.png,0,0\n"),
    );
    let small: Vec<(String, String)> = (0..8)
        .map(|i| (format!("g/shell/t{i}"), faces(&[1])))
        .collect();
    let mut shells = vec![("g/shell/c", long.as_str())];
    shells.extend(
        small
            .iter()
            .map(|(place, text)| (place.as_str(), text.as_str())),
    );
    let roots = Roots::new(&shells);
    let woven = woven(
        &roots,
        &sakura(&format!("c/*,[c:*]\n{}", times(8, "t{}/*,[t{}:*]\n"))),
    );
    let (all, appends) = all_braces(&woven.shell);
    let lists = split_by_set(
        all,
        &appends,
        &woven.writers,
        &woven.lenders,
        woven.dirs.len(),
    );
    let sizes: Vec<usize> = lists.iter().map(|list| list.surfaces.len()).collect();
    assert_eq!(sizes, [0, 20, 1, 1, 1, 1, 1, 1, 1, 1]);
    let rows = lists.iter().flat_map(|list| &list.surfaces);
    assert_eq!(rows.flat_map(|s| &s.animations).count(), 0);
}

/// `asis` のコマの指すサーフェスは、絵が 1 枚（組をまたげば組ごとに 1 枚）・2 枚・同じ絵の 2 度書き・
/// 見出しに 2 度書いた番号・在らない番号の全部を通す。
#[test]
fn the_split_bakes_the_same_pictures_as_every_brace_in_every_set() {
    let look = |to: &str| {
        let rows = to.split(' ').enumerate();
        let rows = rows.map(|(i, to)| format!("animation9.pattern{i},asis,{to},0,0,0\n"));
        brace(
            "surface0",
            &("element0,overlay,z.png,0,0\n".to_string() + &rows.collect::<String>()),
        )
    };
    let row = |i: u32, name: &str| format!("element{i},overlay,{name}.png,0,0\n");
    let film = "animation3.interval,always\nanimation3.pattern0,import,f.png,0,1,1\n\
                animation3.pattern1,overlay,1,0,0,0\n";
    let a = look("1 2 3 4 5 6 99")
        + &brace("surface1", &row(0, "one"))
        + &brace("surface2", &(row(0, "two") + &row(1, "p")))
        + &brace("surface3", &(row(0, "q") + &row(1, "q")))
        + &brace("surface4,4", &row(0, "r"))
        + &brace("surface5", &row(0, "s"))
        + &brace("surface.append5-6", &(row(1, "t") + film))
        + &brace("surface7", "element0,asis,u.png,0,0,--clipping,0,0,1,1\n");
    let b = a.clone() + &sakura("a/*,[a:*]") + &brace("surface.append,a:1,a:6", &row(8, "v"));
    let own = VERSION.to_string()
        + &look("1 2")
        + &brace("surface1", &row(0, "one"))
        + &brace(
            "surface2",
            "element0,overlay,w.png,0,0,--clipping,5,5,9,9\n",
        )
        + &sakura("a/*,[a:*]\nb/*,[b:*]\ngone/*,[gone:*]")
        + &brace(
            "surface.append2,a:1",
            &(row(9, "x").replace("0,0\n", "0,0,--clipping,7,7,9,9\n")
                + "element10,overlay,b:one.png,0,0\n"
                + film),
        );
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/b", &b), ("g/shell/me", "")]);
    let woven = woven(&roots, &own);
    let mut dec = MemoryDecoder::new();
    for dir in &woven.dirs {
        // `t.png` は読めない絵にする。
        for name in [
            "z", "one", "two", "p", "q", "r", "s", "u", "v", "w", "x", "f",
        ] {
            let file = format!("{name}.png");
            insert_solid(&mut dec, &dir.dir, &file, (2, 2), [9, 8, 7, 255]);
            let image = DecodedImage {
                width: 2,
                height: 2,
                stride: 8,
                bgra: [9, 8, 7, 255].repeat(4),
                has_alpha: true,
            };
            dec.insert_unmultiplied(dir.dir.join(&file), image);
        }
    }
    let (all, appends) = all_braces(&woven.shell);
    let old = whole_in_every_set(&all, &woven);
    let new = split_by_set(
        all,
        &appends,
        &woven.writers,
        &woven.lenders,
        woven.dirs.len(),
    );
    let baked = |lists: Vec<(&[Surface], Range<usize>)>, emit: bool| {
        let sets: Vec<SurfaceSet> = (lists.into_iter().zip(&woven.dirs))
            .map(|((surfaces, appends), set)| SurfaceSet {
                surfaces,
                base_dir: &set.dir,
                alpha_params: AlphaParams {
                    use_self_alpha: set.use_self_alpha,
                },
                appends,
            })
            .collect();
        let pack = PackConfig::default;
        capture_lines(LineFormat::LevelFields, || match emit {
            true => bake(&sets, &dec, pack()),
            false => bake_quiet(&sets, &dec, pack()),
        })
    };
    for emit in [true, false] {
        let old = old.iter().map(|s| (s.as_slice(), appends.clone()));
        let new = new
            .iter()
            .map(|l| (l.surfaces.as_slice(), l.appends.clone()));
        let (old, old_lines) = baked(old.collect(), emit);
        let (new, new_lines) = baked(new.collect(), emit);
        let written = |table: &AtlasTable| {
            let ids = (0..table.len() as u32).map(ElementId);
            let rows = ids.map(|id| format!("{:?} {:?}", table.key(id), table.entry(id)));
            (rows.collect::<Vec<_>>(), format!("{:?}", table.pages()))
        };
        assert_eq!(written(&new.table), written(&old.table));
        assert_eq!(format!("{:?}", new.errors), format!("{:?}", old.errors));
        assert_eq!(new.error_sets, old.error_sets);
        assert_eq!(new_lines, old_lines);
        assert_eq!(new_lines.is_empty(), !emit);
        assert_eq!(old.errors.len(), 2, "{:?}", old.errors);
        let asis: Vec<String> = (0..old.table.len() as u32)
            .map(|n| old.table.key(ElementId(n)))
            .filter(|key| key.kind == PictureKind::Asis)
            .map(|key| format!("{}{}", key.set.0, key.rel_path))
            .collect();
        assert!(asis.contains(&"1one.png".to_string()), "{asis:?}");
        assert!(!asis.contains(&"1two.png".to_string()), "{asis:?}");
        assert!(!asis.contains(&"1r.png".to_string()), "{asis:?}");
    }
}

/// 相手の見出しに並べた、見つからない `names` 個の名前。
fn long_heading(names: usize) -> String {
    let items = times(names, ",z{}:1");
    brace(
        &format!("surface.append9{items}"),
        "element0,overlay,p.png,0,0\n",
    )
}

#[test]
fn the_notes_of_a_heading_share_it_and_do_not_repeat_for_each_side() {
    let b = faces(&[1]) + &long_heading(300);
    let roots = Roots::new(&[("g/shell/b", &b)]);
    let notes = |sides| roots.trace(&by_sides(sides, "b")).lent_notes;
    let (one, many) = (notes(1), notes(12));
    assert_eq!((one.len(), many.len()), (300, 300));
    let heading = &many[0].heading;
    assert!(many.iter().all(|note| Rc::ptr_eq(&note.heading, heading)));
    assert!(heading.starts_with("surface.append9,z0:1,z1:1,"));
    assert_eq!(
        (heading.chars().count(), heading.ends_with('…')),
        (1_001, true)
    );
    let written = |note: &OverrideNote| (note.name.clone(), format!("{:?}", note.kind));
    let texts = |notes: &[OverrideNote]| notes.iter().map(written).collect::<Vec<_>>();
    assert_eq!(texts(&one), texts(&many));
    // 同じ見出しでも、書いたシェルが違えば別の記録。
    let roots = Roots::new(&[("g/shell/b", &b), ("g/shell/c", &b)]);
    let both = sakura("b/*,[b:*]\nc/*,[c:*]");
    assert_eq!(roots.trace(&both).lent_notes.len(), 600);
}

/// 側ごとに違う理由は、側の数だけ残る。
#[test]
fn a_note_that_differs_by_side_is_kept_for_each_side() {
    let rows =
        |side: &str, id: u32| brace(&format!("{side}.surface.alias"), &format!("x,[d:{id}]\n"));
    let b = faces(&[1])
        + &rows("sakura", 1)
        + &rows("kero", 2)
        + &brace("surface.append,d:1-3,d:8", "");
    let roots = Roots::new(&[("g/shell/b", &b), ("g/shell/d", &faces(&[1, 2, 3]))]);
    let notes = roots.trace(&by_sides(2, "b")).lent_notes;
    let kinds: Vec<_> = notes.iter().map(|note| &*note.kind).collect();
    let set = |ids: &[u32]| ids.iter().copied().collect::<BTreeSet<u32>>();
    assert_eq!(
        kinds,
        [
            &NoteKind::Missing(set(&[8])),
            &NoteKind::Unused(set(&[2, 3])),
            &NoteKind::Unused(set(&[1, 3])),
        ]
    );
}

#[test]
fn the_text_of_a_long_heading_is_not_written_out_for_each_name() {
    let c = brace("surface1-3000", "element0,overlay,p.png,0,0\n");
    let logged = |own: &str, b: &str| -> usize {
        let roots = Roots::new(&[("g/shell/b", b), ("g/shell/c", &c), ("g/shell/me", own)]);
        let mode = LoadMode::Display(AnimationLimits::current());
        let dec = MemoryDecoder::new();
        let load = |source: &ShellSource<'_>| load_shell_target_from(source, &dec, mode).is_ok();
        let (ok, lines) = capture_lines(LineFormat::LevelFields, || roots.with_source(load));
        assert!(ok, "{:?}", &lines[..lines.len().min(5)]);
        let lines = lines.iter().filter(|line| line.contains("heading="));
        lines.map(String::len).max().expect("見出しの記録")
    };
    let b = faces(&[1]);
    assert!(
        logged(
            &(VERSION.to_string() + &faces(&[0]) + &long_heading(2_000)),
            &b
        ) < 2_000
    );
    let own = VERSION.to_string() + &faces(&[0]) + &by_sides(1, "b");
    assert!(logged(&own, &(b.clone() + &long_heading(2_000))) < 2_000);
    // 使っていない番号の並びも、相手の見出しの記録では切る。
    let unused = b + &sakura("x,[c:1]") + &brace("surface.append,c:5-3000", "");
    assert!(logged(&own, &unused) < 3_000);
}

/// 上書きの行の指す先は、当たったサーフェスの数だけたどり直さない。
#[test]
fn the_lines_of_an_override_are_walked_once_for_each_side() {
    let c = brace("surface1-200", "element0,overlay,p.png,0,0\n");
    let with = |lines: usize| {
        let body = times(lines, "element{},overlay,c:p{}.png,0,0\n");
        let b = faces(&[1]) + &sakura("c/*,[c:*]") + &brace("surface.append,c:1-200", &body);
        let roots = Roots::new(&[("g/shell/b", &b), ("g/shell/c", &c)]);
        tally(|| roots.trace(&by_sides(1, "b"))).allocs
    };
    let added = with(201) - with(1);
    assert!(
        added < 200 * 100,
        "200 行を足して {added} 回。サーフェスごとなら 4 万回を超える"
    );
}

/// 欄ごとに全部の欄を見直さない。確保するバイト数は、欄の数に比べて増える。
#[test]
fn the_image_fields_are_gathered_once_for_each_load() {
    let bytes = |clips: usize| {
        let body = times(clips, "element{},overlay,c:{},0,0,--clipping,0,0,1,1\n")
            + &times(clips, "element9999{},overlay,c:p{}.png,0,0\n");
        let own = VERSION.to_string() + &brace("surface0", &body) + &by_sides(1, "b");
        let roots = Roots::new(&[
            ("g/shell/b", &brace("surface1", &body)),
            ("g/shell/c", &faces(&[1])),
            ("g/shell/me", &own),
        ]);
        let dec = MemoryDecoder::new();
        let load = |source: &ShellSource<'_>| {
            load_shell_target_from(source, &dec, LoadMode::Measure).is_ok()
        };
        tally(|| assert!(roots.with_source(load))).bytes_allocated
    };
    let (small, large) = (bytes(400), bytes(1_600));
    assert!(large < 6 * small, "{small} {large}");
}

const OPEN: Limits = Limits {
    entries: NO_LIMIT,
    rows: NO_LIMIT,
    lines: NO_LIMIT,
};

/// 相手の定義の行と、指す先の数は、上限までしかたどらない。
#[test]
fn the_lines_read_and_the_targets_followed_stop_at_their_limit() {
    // 1 面につき、コマ 4 つとアニメーション 1 つの 5 行。どの面も 1-4 を指す。
    let c = brace(
        "surface1-4",
        &times(4, "animation0.pattern{},overlay,{},0,0,0\n").replace(",0,0,0,0", ",4,0,0,0"),
    );
    let roots = Roots::new(&[("g/shell/c", &c), ("g/shell/d", &c), ("g/shell/e", &c)]);
    let at = |own: &str, lines| {
        let traced = traced_within(&roots, own, Limits { lines, ..OPEN });
        let limit = traced
            .crowded
            .as_ref()
            .map(|c| (c.name.shell().to_string(), c.limit));
        (traced.lenders.len(), limit)
    };
    let full = |name: &str| Some((name.to_string(), "相手の定義の行の数"));
    // まとめ書きは、もう全部を使っているので、指す先をたどらない。
    let bulk = sakura("c/*,[c:*]\nd/*,[d:*]\ne/*,[e:*]");
    assert_eq!(at(&bulk, 60), (3, None));
    assert_eq!(at(&bulk, 59), (2, full("e")));
    assert_eq!(at(&bulk, 39), (1, full("d")));
    // 番号で借りた面は、使う面ごとに 4 つの指す先を数える。
    let one = sakura("c,[c:1]");
    assert_eq!(at(&one, 20 + 4 * 4), (1, None));
    assert_eq!(at(&one, 20 + 4 * 4 - 1), (1, full("c")));
}

/// 側ごとの別名は、その側の借り口だけが数える。
#[test]
fn the_rows_of_the_other_sides_are_not_counted() {
    let aliases = |heading: &str, n| brace(heading, &times(n, "k{},[1]\n"));
    let b = faces(&[1])
        + &aliases("sakura.surface.alias", 10)
        + &aliases("kero.surface.alias", 20)
        + &aliases("surface.alias", 3);
    let roots = Roots::new(&[("g/shell/b", &b)]);
    let fits = |rows| {
        let traced = traced_within(&roots, &by_sides(2, "b"), Limits { rows, ..OPEN });
        traced.crowded.is_none()
    };
    let all = 2 * (1 + 2 * 3) + 2 * 10 + 2 * 20;
    assert_eq!((fits(all), fits(all - 1)), (true, false));
}

#[test]
fn fifty_shells_with_thousands_of_aliases_on_both_sides_fit_with_room() {
    let aliases = |heading: &str| brace(heading, &times(5_000, "k{},[1]\n"));
    let b = faces(&[1]) + &aliases("sakura.surface.alias") + &aliases("kero.surface.alias");
    let roots = Roots::new(&[("g/shell/b", &b)]);
    let traced = roots.trace(&by_sides(2, "b"));
    let rows = [0, 1].map(|side| traced.shells[0].rows(side));
    assert_eq!(rows, [1 + 2 * 5_000; 2]);
    assert!(50 * (rows[0] + rows[1]) * 2 < LIMITS.rows + 1_000);
}

/// 畳み込みが行の数で捨てる見出しは、番号ごとに見ない。
#[test]
fn a_heading_the_fold_refuses_leaves_no_animations() {
    let roots = Roots::new(&[(
        "g/shell/c",
        &brace("surface1-1100", "element0,overlay,p.png,0,0\n"),
    )]);
    let writers = |lines: usize| {
        let body = times(lines, "animation{}.interval,never\n");
        let own = sakura("c/*,[c:*]") + &brace("surface.append,c:1-1100", &body);
        let lenders = woven(&roots, &own).lenders;
        lenders.animation_lender(1_000_000_001, 0)
    };
    assert_eq!(writers(1), LenderId(0));
    assert_eq!(writers(1_000), LenderId(1));
}

/// 相手の見出しの番号の並びは、写すサーフェスごとには写さない。
#[test]
fn the_heading_of_a_lender_is_not_copied_with_each_surface() {
    let items = (2..=1_000).map(|id| format!(",{id}")).collect::<String>();
    let of = |heading: &str| {
        let roots = Roots::new(&[("g/shell/c", &brace(heading, "element0,overlay,p.png,0,0\n"))]);
        tally(|| woven(&roots, &sakura("c/*,[c:*]"))).bytes_allocated
    };
    let (listed, ranged) = (of(&format!("surface1{items}")), of("surface1-1000"));
    assert!(listed < ranged + 1_000_000, "{listed} {ranged}");
}

/// 長い名前は、行の数が少なくても写す量の上限に数える。
#[test]
fn long_names_are_counted_against_the_copied_lines() {
    let long = "n".repeat(20_000);
    let line = |name: &str| format!("element1,overlay,{name},0,0\n");
    let c = |name: &str| brace("surface1-5000", &line(name));
    let copied = |c: &str, own: &str| {
        let roots = Roots::new(&[("g/shell/c", c)]);
        let woven = woven(&roots, &(sakura("c/*,[c:*]") + own));
        let notes = woven.override_notes.iter().map(|note| match &*note.kind {
            NoteKind::Refused { reason, .. } => *reason,
            _ => "ほかの理由",
        });
        let kept = 5_000 - woven.over_lines.len();
        (kept, notes.collect::<Vec<_>>())
    };
    assert_eq!(copied(&c("p.png"), ""), (5_000, vec![]));
    // 1 面につき (20,000 字 − 目安の字) / 64 ＋ 1 行ほど。
    let (kept, notes) = copied(&c(&long), "");
    assert!((3_000..4_000).contains(&kept), "{kept}");
    assert_eq!(notes, [""; 0]);

    let own = |name: &str| brace("surface.append,c:1-5000", &line(name));
    assert_eq!(copied(&c("p.png"), &own("p.png")), (5_000, vec![]));
    let refused = vec![super::overrides::TOO_LONG];
    assert_eq!(copied(&c("p.png"), &own(&long)), (5_000, refused));
}

/// 相手の絵 `theirs.png` が残るサーフェスの数と、見出しを断った理由。
fn theirs_left(roots: &Roots, own: &str) -> (usize, Vec<&'static str>) {
    let woven = woven(roots, &(sakura("c/*,[c:*]") + own));
    let theirs = |s: &&Surface| s.elements.iter().any(|e| e.path.as_str() == "theirs.png");
    let notes = woven.override_notes.iter().map(|note| match &*note.kind {
        NoteKind::Refused { reason, .. } => *reason,
        _ => "ほかの理由",
    });
    let left = woven.shell.surfaces.iter().filter(theirs).count();
    (left, notes.collect())
}

/// 断った `surface` の見出しは、相手のサーフェスを置き換えない。
#[test]
fn a_refused_replacing_heading_leaves_the_surfaces_of_the_lender() {
    let c = brace("surface1-5000", "element0,overlay,theirs.png,0,0\n");
    let roots = Roots::new(&[("g/shell/c", &c)]);
    let own = |heading: &str, name: &str| {
        let body = format!("element1,overlay,{name},0,0\n");
        theirs_left(&roots, &brace(heading, &body))
    };
    let long = "n".repeat(20_000);
    assert_eq!(own("surface,c:1-5000", "p.png"), (0, vec![]));
    assert_eq!(own("surface,c:1-5000", &long), (5_000, vec![TOO_LONG]));
    assert_eq!(
        own("surface.append,c:1-5000", &long),
        (5_000, vec![TOO_LONG])
    );
}

/// 同じ番号を並べた見出しは、番号と側の組を全部は並べずに断る。
#[test]
fn a_heading_that_repeats_one_number_is_refused_before_it_is_spread_over_the_sides() {
    const SIDES: usize = 90;
    let side = |n| match n {
        0 => "sakura".to_string(),
        1 => "kero".to_string(),
        n => format!("char{n}"),
    };
    let aliases = (0..SIDES).map(|n| brace(&format!("{}.surface.alias", side(n)), "a,[1]\n"));
    let c = brace("surface1", "element0,overlay,theirs.png,0,0\n") + &aliases.collect::<String>();
    let roots = Roots::new(&[("g/shell/c", &c)]);
    let spread_of = |items: usize, headings: usize, body: &str| {
        let heading = format!("surface.append{}", ",c:1".repeat(items));
        let own = by_sides(SIDES, "c") + &times(headings, &brace(&heading, body));
        let traced = tally(|| drop(roots.trace(&own))).bytes_allocated;
        let mut made = None;
        let bytes = tally(|| made = Some(woven(&roots, &own))).bytes_allocated;
        let woven = made.expect("織った結果");
        let targets: Vec<_> = woven
            .shell
            .appends
            .iter()
            .map(|a| a.targets.len())
            .collect();
        let refused = woven.override_notes.iter().filter(
            |note| matches!(&*note.kind, NoteKind::Refused { reason, .. } if *reason == TOO_MANY),
        );
        (targets, refused.count(), bytes - traced)
    };
    let spread = |items, headings| spread_of(items, headings, "element1,overlay,p.png,0,0\n");
    let (targets, refused, _) = spread(1, 1);
    assert_eq!((targets, refused), (vec![SIDES], 0));
    // 1,048,576 行に入る間は、書いた数だけ当たる。
    let (targets, refused, _) = spread(5_000, 2);
    assert_eq!((targets, refused), (vec![5_000 * SIDES; 2], 0));
    let (targets, refused, _) = spread(5_000, 3);
    assert_eq!(
        (targets, refused),
        (vec![5_000 * SIDES, 5_000 * SIDES, 0], 1)
    );
    let (targets, refused, bytes) = spread(100_000, 1);
    assert_eq!((targets, refused), (vec![0], 1));
    // 空のブレスは行の数に入らないので、並べた数で断る。
    let (targets, refused, _) = spread_of(12_000, 1, "");
    assert_eq!((targets, refused), (vec![0], 1));
    // 断るまでに並べるのは上限の数まで。組の全部（900 万）を並べると 1 億バイトを超える。
    assert!(bytes < 32_000_000, "{bytes}");
}

#[test]
fn ordinary_lines_are_not_counted_as_long() {
    let body = "element0,overlay,表情/ほほえみ/とても長い名前の絵のファイル_その1.png,-10,-20,--clipping,100,100,200,200\n\
                collisionex0,あたま,polygon,10,10,20,10,20,20,10,20\n\
                collisionex1,region,region,当たり.png,255,255,255\n\
                animation0.interval,bind+random,4\nanimation0.option,exclusive+background\n\
                animation0.pattern0,overlay,1000,100-200,-10,-20\n\
                animation0.pattern1,alternativestart,(1,2,3)\n";
    let shell = parse_all(&brace("surface0", body)).shell;
    assert_eq!(super::copy::long_lines(&shell, DefRef::Surface(0)), 0);
}

#[test]
fn a_box_with_a_long_name_is_dropped_only_when_it_is_copied_too_often() {
    let left = |sides: u32, name: usize| {
        let ids = (1..=sides).map(|id| format!(",{id}")).collect::<String>();
        let row = format!("element0,balloon,{},0,0\n", "n".repeat(name));
        let parsed = parse_all(&brace(&format!("surface0{ids}"), &row));
        let mut boxes = parsed.boxes;
        let braces = (parsed.shell.surfaces.len(), 0);
        let dropped = aim_boxes(&mut boxes, &parsed.shell, braces);
        let rows = boxes.iter().map(|b| match b {
            BoxDefinition::Surface(lines) => lines.elements.len(),
            _ => 0,
        });
        (dropped, rows.sum::<usize>())
    };
    assert_eq!(left(5_000, 10), (0, 1));
    assert_eq!(left(1_000, 20_000), (0, 1));
    assert_eq!(left(5_000, 20_000), (1, 0));
}

/// 同じシェルの組を通る輪は、側の数によらず 1 行。
#[test]
fn a_loop_between_two_shells_is_one_warning_for_all_sides() {
    let back = |to: &str| {
        let bulk = |side: usize| {
            brace(
                &format!("char1{side}.surface.alias"),
                &times(4, &format!("*,[{to}:char1{{}}.*]\n")),
            )
        };
        faces(&[1]) + &(0..4).map(bulk).collect::<String>()
    };
    let own = VERSION.to_string() + &faces(&[0]) + &sakura("p/*,[b:char10.*]");
    let roots = Roots::new(&[
        ("g/shell/b", &back("c")),
        ("g/shell/c", &back("b")),
        ("g/shell/me", &own),
    ]);
    let dec = MemoryDecoder::new();
    let mode = LoadMode::Display(AnimationLimits::current());
    let load = |source: &ShellSource<'_>| load_shell_target_from(source, &dec, mode).is_ok();
    let (_, lines) = capture_lines(LineFormat::LevelFields, || roots.with_source(load));
    let loops = lines
        .iter()
        .filter(|line| line.contains("shell_lender_cycle"));
    assert_eq!(loops.count(), 1);
}
