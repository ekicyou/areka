//! 読み込みの入口から取り込みを通した絵・計画・当たり判定が、相手を単体で読んだものと同じかを見る。

use std::collections::BTreeSet;

use areka_emo_atlas::{
    AnimationLimits, AtlasTable, DecodedImage, ElementId, MemoryDecoder, UseSelfAlpha,
};
use areka_emo_compose::{
    AssetColorSpace, BindSet, ComposeMethod, ComposeMode, Composer, EmoWorld, KeyAnswer, PathStep,
    PatternFrame, PatternState, PlanItem, shell_bounds,
};
use areka_parsers::shell::{CollisionShape, ElementPath, TooltipBrace};

use super::super::tests::{Roots, faces, sakura};
use super::*;
use crate::OffscreenRenderer;
use crate::gpu_atlas::{LeafTone, LeafTones};
use crate::shell_locator::{LoadMode, ShellSource};
use crate::shell_target::{ShellLoadError, ShellTarget, load_shell_target_from};

/// 着せ替えは、1 枚を重ねる 1・重ね合う 2・絵を取り込む 3・別の着せ替えを差し込む 4・背面の 5。
/// 6 は動いている間だけコマを持ち、7 はいつも絵を取り込む。12 番は画像だけで建ち、
/// `surface.append` で足される。13 番は画像と `element0` の両方を持つ。14 番は無いサーフェスを指す。
const LENDER: &str = r#"animation-sort,ascend
surface0
{
name,通常
element0,overlay,body.png,0,0
element1,overlay,10,3,4
element2,asis,part.png,1,1
element3,asis,hat.png,2,12,--clipping,1,1,3,2
collision0,0,0,20,10,頭
collisionex1,胸,region,mask.png,255,0,0
animation1.interval,bind
animation1.pattern0,overlay,20,0,1,1
animation2.interval,bind
animation2.pattern0,asis,21,0,2,2
animation3.interval,bind
animation3.pattern0,import,dress/hat.png,0,5,6
animation4.interval,bind
animation4.pattern0,insert,1
animation5.interval,bind
animation5.option,background
animation5.pattern0,overlay,21,0,-1,-1
animation6.interval,random,4
animation6.pattern0,overlay,20,100,9,9
animation7.interval,always
animation7.pattern0,import,film.png,0,7,0
}
surface10
{
element0,overlay,part.png,0,0
element1,overlay,11,2,2
collision0,0,0,4,4,目
animation1.interval,bind
animation1.pattern0,overlay,20,0,1,0
}
surface11
{
element0,overlay,dress/hat.png,0,0
}
surface.append12
{
element1,overlay,part.png,16,0
animation1.interval,bind
animation1.pattern0,base,21,0,0,0
}
surface13
{
element0,overlay,part.png,0,0
}
surface14
{
element0,overlay,part.png,0,0
element1,overlay,99,0,0
animation0.interval,always
animation0.pattern0,overlay,98,0,0,0
}
surface20
{
element0,overlay,ribbon.png,0,0
}
surface21
{
element0,overlay,part.png,0,0
}
"#;

const PICTURES: [(&str, (u32, u32)); 9] = [
    ("body.png", (20, 30)),
    ("part.png", (4, 4)),
    ("hat.png", (8, 5)),
    ("dress/hat.png", (8, 5)),
    ("ribbon.png", (6, 3)),
    ("film.png", (3, 7)),
    ("mask.png", (3, 2)),
    ("surface12.png", (16, 9)),
    ("surface13.png", (40, 40)),
];

fn write(roots: &Roots, file: &str, text: &str) {
    std::fs::write(roots.dir(file), text).unwrap();
}

fn descript(roots: &Roots, place: &str, rows: &str) {
    write(
        roots,
        &format!("{place}/descript.txt"),
        &format!("charset,UTF-8\n{rows}"),
    );
}

/// `place` に `without` を除く [`PICTURES`] を入れる。左上と 1 画素おきは `color`、残りは半透明の赤。
fn paint(dec: &mut MemoryDecoder, roots: &Roots, place: &str, color: [u8; 3], without: &[&str]) {
    let pictures = PICTURES.iter().filter(|(name, _)| !without.contains(name));
    for &(name, (width, height)) in pictures {
        let path = roots.dir(place).join(name);
        let picture = |dim: bool| {
            let [b, g, r] = color;
            let red = if dim { 128 } else { 255 };
            let pixels = [[b, g, r, 255], [0, 0, red, 128]];
            (0..width * height)
                .flat_map(|at| pixels[at as usize % 2])
                .collect::<Vec<u8>>()
        };
        dec.insert(&path, width, height, width * 4, picture(true), true);
        dec.insert_unmultiplied(
            &path,
            DecodedImage {
                width,
                height,
                stride: width * 4,
                bgra: picture(false),
                has_alpha: true,
            },
        );
    }
}

struct Loaded {
    target: ShellTarget,
    world: EmoWorld,
}

fn load(roots: &Roots, place: &str, dec: &MemoryDecoder, mode: LoadMode) -> Loaded {
    let read = |source: &ShellSource<'_>| load_shell_target_from(source, dec, mode);
    let mut target = roots.with_shell(place, read).expect("読める");
    let world = target.take_world();
    Loaded { target, world }
}

fn display() -> LoadMode {
    LoadMode::Display(AnimationLimits::current())
}

/// `\s` の鍵の答え。
fn shown(world: &EmoWorld, scope: u32, key: &str) -> u32 {
    match world.alias_snapshot().resolve(Some(scope), key) {
        KeyAnswer::Surface(id) => id,
        other => panic!("{key}: {other:?}"),
    }
}

/// 相手での番号（自前ならそのまま）。
fn origin(world: &EmoWorld, id: u32) -> u32 {
    world.lenders().lent(id).map_or(id, |(_, n)| n)
}

/// 計画の写しと、描いた画素。番号は相手での番号へ、絵はファイル名へ直す。
/// `worn` は相手での着せ替えの番号、`frames` は出しているコマ（アニメーションの番号・サーフェス）。
fn drawn(
    world: &EmoWorld,
    atlas: &AtlasTable,
    id: u32,
    worn: &[u32],
    frames: &[(u32, u32)],
) -> (String, Vec<u8>) {
    let gates = worn.iter().map(|&bind| world.lenders().gate(id, bind));
    let binds = BindSet::from_ids(gates);
    let mut pattern = PatternState::default();
    for &(animation, surface_id) in frames {
        let method = ComposeMethod::Overlay;
        let (x, y) = (9, 9);
        pattern.set(
            animation,
            PatternFrame {
                surface_id,
                method,
                x,
                y,
            },
        );
    }
    let plan = Composer::new()
        .plan(world, atlas, id, &binds, &pattern)
        .expect("計画を組める");
    let base = origin(world, plan.base_surface);
    let mut lines = vec![format!("{:?} base={base}", plan.extent)];
    for (item, &at) in plan.items.iter().zip(&plan.item_origins) {
        let mut line = format!("{item:?}");
        if let PlanItem::Image { element, .. } = item {
            let key = atlas.key(*element);
            let name = format!("{} {:?}", key.rel_path, key.kind);
            line = line.replace(&format!("{element:?}"), &name);
        }
        for step in &plan.path_of(at).steps {
            line += &match step {
                PathStep::Surface { id, nth } => format!(" s{}.{nth}", origin(world, *id)),
                step => format!(" {step:?}"),
            };
        }
        lines.push(line);
    }
    let picture = OffscreenRenderer::warp()
        .expect("WARP の描き手")
        .render(world, atlas, id, &binds, &pattern)
        .expect("描ける");
    (lines.join("\n"), picture.bytes().to_vec())
}

/// 当たり判定。`region` の画像の借り口は落とし、マスクの中身を並べる。
fn hits(world: &EmoWorld, id: u32) -> String {
    let masks = world.region_masks().expect("マスクの集まり");
    let shown = |c: &areka_parsers::shell::Collision| {
        let mut c = c.clone();
        let mask = match &mut c.shape {
            CollisionShape::Region(region) => {
                let mask = masks.get(region).cloned();
                region.file = ElementPath::new(region.file.as_str().to_owned());
                mask
            }
            _ => None,
        };
        format!("{c:?} {mask:?}")
    };
    let regions = world.hit_regions(id).expect("在るサーフェス");
    regions.iter().map(shown).collect::<Vec<_>>().join("\n")
}

/// 鍵 `keys` で出る絵が、`lender` を単体で読んだときと、番号を除いて同じかを見る。
fn assert_same_as_alone(
    alone: &Loaded,
    borrowed: &Loaded,
    scope: u32,
    prefix: &str,
    keys: &[&str],
) {
    let atlases = (alone.target.atlas(), borrowed.target.atlas());
    for key in keys {
        let id = shown(&alone.world, scope, key);
        let through = format!("{prefix}/{key}");
        let lent = shown(&borrowed.world, scope, &through);
        assert_ne!(id, lent);
        let sides = [
            (&alone.world, atlases.0, id),
            (&borrowed.world, atlases.1, lent),
        ];
        for worn in [&[][..], &[1], &[1, 2, 3, 5], &[2, 4], &[1, 2, 3, 4, 5]] {
            let [a, b] = sides.map(|(world, atlas, id)| drawn(world, atlas, id, worn, &[]));
            assert_eq!(a.0, b.0, "{through} {worn:?}");
            assert!(a.1 == b.1, "{through} {worn:?}: 画素が違う");
        }
        let [a, b] = sides.map(|(world, _, id)| hits(world, id));
        assert_eq!(a, b, "{through}");
    }
}

/// 借りた絵の失敗が無く、名前が同じ別の組の絵を焼いていない。
fn assert_all_baked(loaded: &Loaded) {
    let errors = loaded.target.bake_errors();
    assert!(errors.is_empty(), "{errors:?}");
}

const DRESSES: &str = "\
sakura.bindgroup1.name,飾り,一\nsakura.bindgroup2.name,飾り,二\nsakura.bindgroup3.name,飾り,三\n\
sakura.bindgroup4.name,飾り,四\nsakura.bindgroup5.name,飾り,五\n\
kero.bindgroup1.name,飾り,一\nkero.bindgroup2.name,飾り,二\nkero.bindgroup3.name,飾り,三\n\
kero.bindgroup4.name,飾り,四\nkero.bindgroup5.name,飾り,五\n";

const BORROWS_BOTH_SIDES: &str = "animation-sort,descend
sakura.surface.alias
{
a/*,[a:*]
}
kero.surface.alias
{
a/*,[a:kero.*]
}
";

/// 相手 `g/shell/a` が [`LENDER`]、自前が `own` の根。
fn one_lender(own: &str) -> (Roots, MemoryDecoder) {
    let roots = Roots::new(&[("g/shell/a", LENDER), ("g/shell/me", own)]);
    descript(
        &roots,
        "g/shell/a",
        &format!("seriko.use_self_alpha,1\nseriko.dpi,192\n{DRESSES}"),
    );
    for name in ["surface12.png", "surface13.png"] {
        write(&roots, &format!("g/shell/a/{name}"), "");
    }
    let mut dec = MemoryDecoder::new();
    paint(&mut dec, &roots, "g/shell/a", [200, 40, 0], &[]);
    paint(&mut dec, &roots, "g/shell/me", [0, 0, 255], &[]);
    (roots, dec)
}

const KEYS: [&str; 8] = ["通常", "0", "10", "11", "12", "13", "14", "21"];

#[test]
fn a_borrowed_surface_is_planned_and_drawn_as_the_lender_alone() {
    let (roots, dec) = one_lender(BORROWS_BOTH_SIDES);
    let alone = load(&roots, "g/shell/a", &dec, display());
    let borrowed = load(&roots, "g/shell/me", &dec, display());
    assert_all_baked(&borrowed);
    let sizes = |l: &Loaded| shell_bounds(&l.world, l.target.atlas());
    assert_eq!(sizes(&alone), sizes(&borrowed));
    for scope in [0, 1] {
        assert_same_as_alone(&alone, &borrowed, scope, "a", &KEYS);
        let frame = |l: &Loaded, prefix: &str| {
            let [at, part] = ["0", "20"].map(|n| shown(&l.world, scope, &format!("{prefix}{n}")));
            drawn(&l.world, l.target.atlas(), at, &[1], &[(6, part)])
        };
        assert!(frame(&alone, "") == frame(&borrowed, "a/"));
    }
    let used: BTreeSet<_> = (0..borrowed.target.atlas().len() as u32)
        .map(|n| borrowed.target.atlas().key(ElementId(n)).set.0)
        .collect();
    assert_eq!(used, BTreeSet::from([1]));
}

#[test]
fn the_sample_tells_the_stacking_order_and_the_pictures_apart() {
    let (roots, dec) = one_lender(BORROWS_BOTH_SIDES);
    let borrowed = load(&roots, "g/shell/me", &dec, display());
    let id = shown(&borrowed.world, 0, "a/0");
    let draw = |worn: &[u32]| drawn(&borrowed.world, borrowed.target.atlas(), id, worn, &[]);
    let (plan, _) = draw(&[1, 2, 3, 5]);
    for part in ["dress/hat.png", "film.png", "Asis", "ribbon.png"] {
        assert!(plan.contains(part), "{part}: {plan}");
    }
    let place = |name: &str| plan.find(name).unwrap();
    assert!(place("ribbon.png") > place("dress/hat.png"), "{plan}");
    assert_ne!(draw(&[1]).1, draw(&[2]).1);
    assert!(hits(&borrowed.world, id).contains("true"));
}

#[test]
fn a_lender_of_a_lender_is_drawn_as_the_middle_shell_shows_it() {
    let middle = faces(&[1]) + &sakura("d/*,[deep:*]\n顔,[deep:0]");
    let roots = Roots::new(&[
        ("h/shell/deep", LENDER),
        ("h/shell/middle", &middle),
        ("g/shell/me", &sakura("m/*,[h/middle:*]")),
    ]);
    for place in ["h/shell/deep", "h/shell/middle", "g/shell/me"] {
        descript(
            &roots,
            place,
            &format!("seriko.use_self_alpha,1\n{DRESSES}"),
        );
    }
    write(&roots, "h/shell/deep/surface12.png", "");
    write(&roots, "h/shell/deep/surface13.png", "");
    let mut dec = MemoryDecoder::new();
    paint(&mut dec, &roots, "h/shell/deep", [0, 90, 0], &[]);
    dec.insert(
        roots.dir("h/shell/middle").join("p1.png"),
        1,
        1,
        4,
        vec![9, 8, 7, 255],
        true,
    );
    let alone = load(&roots, "h/shell/middle", &dec, display());
    let borrowed = load(&roots, "g/shell/me", &dec, display());
    assert_all_baked(&borrowed);
    let keys = KEYS.map(|key| format!("d/{key}"));
    let keys: Vec<&str> = keys.iter().map(String::as_str).chain(["顔", "1"]).collect();
    let atlas = (alone.target.atlas(), borrowed.target.atlas());
    for key in keys {
        let id = shown(&alone.world, 0, key);
        let lent = shown(&borrowed.world, 0, &format!("m/{key}"));
        for worn in [&[][..], &[1, 2, 3, 5]] {
            let a = drawn(&alone.world, atlas.0, id, worn, &[]);
            let b = drawn(&borrowed.world, atlas.1, lent, worn, &[]);
            assert_eq!(a.0, b.0, "{key} {worn:?}");
            assert!(a.1 == b.1, "{key} {worn:?}: 画素が違う");
        }
        assert_eq!(hits(&alone.world, id), hits(&borrowed.world, lent), "{key}");
    }
}

/// 同じ名前の絵を持つ 2 つの相手が、透過の設定と色空間をそれぞれの値で受ける。
#[test]
fn each_lender_keeps_its_own_transparency_and_colour_space() {
    let own = LENDER.to_owned() + &sakura("a/*,[a:*]\nb/*,[b:*]");
    let roots = Roots::new(&[
        ("g/shell/a", LENDER),
        ("g/shell/b", LENDER),
        ("g/shell/me", &own),
    ]);
    let mut dec = MemoryDecoder::new();
    for (place, rows, color) in [
        ("g/shell/me", "seriko.use_self_alpha,1\n", [0, 0, 255]),
        (
            "g/shell/a",
            "seriko.use_self_alpha,1\nareka.colorspace,linear\n",
            [200, 40, 90],
        ),
        ("g/shell/b", "seriko.use_self_alpha,0\n", [200, 40, 90]),
    ] {
        descript(&roots, place, &format!("{rows}{DRESSES}"));
        for name in ["surface12.png", "surface13.png"] {
            write(&roots, &format!("{place}/{name}"), "");
        }
        paint(&mut dec, &roots, place, color, &[]);
    }
    let both = load(&roots, "g/shell/me", &dec, display());
    assert_all_baked(&both);
    assert_eq!(both.target.use_self_alpha(), UseSelfAlpha::On);
    assert_eq!(both.target.asset_space(), AssetColorSpace::Srgb);
    let mut pictures = Vec::new();
    for (lender, tone) in [("a", LeafTone::Regamma), ("b", LeafTone::AsIs)] {
        let alone = load(&roots, &format!("g/shell/{lender}"), &dec, display());
        assert_same_as_alone(&alone, &both, 0, lender, &KEYS);
        let id = shown(&both.world, 0, &format!("{lender}/11"));
        pictures.push(drawn(&both.world, both.target.atlas(), id, &[], &[]).1);
        let set = SetId(pictures.len() as u32);
        let element = both
            .target
            .atlas()
            .resolve(set, "body.png")
            .expect("焼いた絵");
        let tones = LeafTones::of(&both.world);
        assert_eq!(tones.tone(both.target.atlas(), element), tone);
    }
    assert_ne!(pictures[0], pictures[1]);
    assert_eq!(pictures[1][3], 0, "左上の色を抜く");
    assert_eq!(pictures[0][3], 255);
}

#[test]
fn measuring_gives_the_same_size_and_the_same_pictures_as_showing() {
    let (roots, dec) = one_lender(&(LENDER.to_owned() + BORROWS_BOTH_SIDES));
    for name in ["surface12.png", "surface13.png"] {
        write(&roots, &format!("g/shell/me/{name}"), "");
    }
    let [display, measure] =
        [display(), LoadMode::Measure].map(|mode| load(&roots, "g/shell/me", &dec, mode));
    let ids: Vec<u32> = display.world.surface_ids().collect();
    assert_eq!(ids, measure.world.surface_ids().collect::<Vec<_>>());
    assert_eq!(ids.len(), 8 * 3);
    let look = |l: &Loaded, id| drawn(&l.world, l.target.atlas(), id, &[1, 3], &[]);
    for &id in &ids {
        assert!(look(&display, id) == look(&measure, id), "{id}");
    }
    let sizes = |l: &Loaded| shell_bounds(&l.world, l.target.atlas());
    assert_eq!(sizes(&display), sizes(&measure));
}

/// 後から組む面の表も、最初に渡す面の表と同じ借り口・鍵・絵を持つ。
#[test]
fn every_world_built_from_the_load_carries_the_lenders() {
    let (roots, dec) = one_lender(BORROWS_BOTH_SIDES);
    let mut first = load(&roots, "g/shell/me", &dec, display());
    first.target.set_compose_mode(ComposeMode::U8);
    let again = first.target.build_world();
    assert_eq!(first.world.lenders(), again.lenders());
    assert_eq!(first.world.alias_snapshot(), again.alias_snapshot());
    let id = shown(&again, 1, "a/0");
    let look = |world: &EmoWorld| drawn(world, first.target.atlas(), id, &[1, 3], &[]);
    assert!(look(&first.world) == look(&again));
}

#[test]
fn a_composite_shell_without_any_surface_loads_as_an_empty_table() {
    let roots = Roots::new(&[("g/shell/me", &sakura("x,[gone:1]\nm/*,[gone:*]"))]);
    for mode in [display(), LoadMode::Measure] {
        let empty = load(&roots, "g/shell/me", &MemoryDecoder::new(), mode);
        assert_eq!(empty.world.surface_ids().count(), 0);
        assert!(empty.target.atlas().is_empty());
        assert!(empty.world.lenders().is_composite());
    }

    let roots = Roots::new(&[("g/shell/me", &sakura("x,[1]"))]);
    let dec = MemoryDecoder::new();
    let read = |source: &ShellSource<'_>| load_shell_target_from(source, &dec, LoadMode::Measure);
    let error = roots.with_shell("g/shell/me", read).unwrap_err();
    assert!(matches!(error, ShellLoadError::Empty { .. }), "{error:?}");
}

#[test]
fn a_missing_lender_or_picture_leaves_the_rest_working() {
    let gone = sakura("x,[gone:1,0]\ny/*,[gone:*]\nkept/*,[a:*]");
    let (roots, _) = one_lender(&(LENDER.to_owned() + &gone));
    let mut dec = MemoryDecoder::new();
    let broken = ["ribbon.png", "mask.png"];
    paint(&mut dec, &roots, "g/shell/me", [0, 0, 255], &[]);
    paint(&mut dec, &roots, "g/shell/a", [200, 40, 0], &broken);
    let me = load(&roots, "g/shell/me", &dec, display());
    let atlas = me.target.atlas();
    assert_eq!(shown(&me.world, 0, "x"), 0);
    let own = drawn(&me.world, atlas, 0, &[1, 3], &[]);
    let kept = shown(&me.world, 0, "kept/0");
    let lent = drawn(&me.world, atlas, kept, &[1, 3], &[]);
    let masks = [0, kept].map(|id| hits(&me.world, id).contains("Some(RegionMask"));
    assert_eq!(masks, [true, false]);
    assert!(own.0.contains("ribbon.png") && !lent.0.contains("ribbon.png"));
    assert!(lent.0.contains("dress/hat.png"));

    write(
        &roots,
        "g/shell/me/surfaces.txt",
        &format!("charset,UTF-8\n{LENDER}"),
    );
    let plain = load(&roots, "g/shell/me", &dec, display());
    assert!(!plain.world.lenders().is_composite());
    assert!(own == drawn(&plain.world, plain.target.atlas(), 0, &[1, 3], &[]));
    assert_eq!(hits(&me.world, 0), hits(&plain.world, 0));
}

#[test]
fn a_lenders_tooltip_braces_do_not_reach_the_borrower() {
    let tooltips = |heading: &str, row: &str| format!("{heading}\n{{\n{row}\n}}\n");
    let lender = faces(&[1])
        + &tooltips("sakura.tooltips", "Head,貸す側")
        + &tooltips("x.tooltips", "読めない");
    let own = sakura("x,[a:1]") + &tooltips("kero.tooltips", "Bust,借りる側 , です");
    let roots = Roots::new(&[("g/shell/a", &lender), ("g/shell/me", &own)]);
    let dec = MemoryDecoder::new();
    let load = |source: &ShellSource<'_>| load_shell_target_from(source, &dec, LoadMode::Measure);
    let target = roots.with_source(load).expect("読める");
    assert!(
        target.build_world().surface(1_000_000_001).is_some(),
        "相手から借りている"
    );
    assert_eq!(
        target.tooltip_braces(),
        [TooltipBrace {
            heading: "kero.tooltips".to_string(),
            lines: vec!["Bust,借りる側 , です".to_string()],
        }]
    );
}
