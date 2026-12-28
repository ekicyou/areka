//! 借り口ごとの合成: 絵の組・着せ替えの鍵・重なりの順を、鍵と番号の違う手組みの表で確かめる。
//!
//! 自前・相手 A・相手 B が、番号だけ 0・100・200 ずらした同じ文面と同じ名前の絵を持つ。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use areka_emo_atlas::{
    AlphaParams, AnimationLimits, AtlasTable, MemoryDecoder, PackConfig, SetId, SurfaceSet,
    UseSelfAlpha, bake_with_limits,
};
use areka_parsers::package::ScopeBinds;
use areka_parsers::shell::{AppendTarget, ElementPath, LenderId, Shell, SortOrder, Surface, parse};

use super::{LenderFacts, LenderKey, Lenders};
use crate::atlas_bind::asis_picture;
use crate::bind::BindSet;
use crate::import::ImportKey;
use crate::lent_keys::LentKeys;
use crate::log_capture::capture_logs;
use crate::pattern::PatternState;
use crate::plan_test_support::{errors, frame, insert_stills, ops, solid, visible_parts_of};
use crate::world::{AssetColorSpace, EmoWorld};

/// 3 つの面を並べて置く自前の面。
const ALL: u32 = 0;
/// 文面の中の、着せ替えを持つ面。
const FACE: u32 = 10;
const FILES: [&str; 8] = [
    "body.png",
    "p1.png",
    "p2.png",
    "p3.png",
    "p4.png",
    "p5.png",
    "p6.png",
    "solid.png",
];
const FOLDERS: [&str; 3] = ["home", "a", "b"];

/// 持ち主 `owner`（0 は自前）の面の番号。
fn at(owner: u32, number: u32) -> u32 {
    owner * 100 + number
}

/// 持ち主 `owner` の着せ替え `number` の鍵。
fn gate(owner: u32, number: u32) -> u32 {
    owner * 1000 + number
}

fn worn(owner: u32, numbers: &[u32]) -> BindSet {
    BindSet::from_ids(numbers.iter().map(|&n| gate(owner, n)))
}

/// 着せ替え 1 は 2 を差し込む。3 は `bind+random`・4 は `bind+always`・5 は `import`・7 と 8 は `base`。
fn faces(owner: u32) -> String {
    let n = |number| at(owner, number);
    let parts: String = (1..=5)
        .map(|i| format!("surface{}\n{{\nelement0,overlay,p{i}.png,0,0\n}}\n", n(i)))
        .collect();
    format!(
        "{parts}surface{face}
{{
element0,overlay,body.png,0,0
animation1.interval,bind
animation1.pattern0,overlay,{p1},0,0,0
animation1.pattern1,insert,2
animation1.pattern2,overlay,{p3},0,0,0
animation2.interval,bind
animation2.pattern0,overlay,{p2},0,0,0
animation3.interval,bind+random,2
animation3.pattern0,overlay,{p4},50,0,0
animation4.interval,bind+always
animation4.pattern0,overlay,{p5},0,0,0
animation5.interval,bind
animation5.pattern0,import,p6.png,0,0,0
animation7.interval,bind
animation7.pattern0,base,{p1},0,0,0
animation8.interval,bind
animation8.pattern0,base,{p3},0,0,0
}}
surface{solid}
{{
element0,asis,solid.png,0,0
}}
",
        face = n(FACE),
        p1 = n(1),
        p2 = n(2),
        p3 = n(3),
        p4 = n(4),
        p5 = n(5),
        solid = n(11),
    )
}

fn owner_of(surface: &Surface) -> usize {
    match surface.targets[..] {
        [AppendTarget::Single(id)] => (id / 100) as usize,
        ref other => panic!("番号 1 つの見出しのはず: {other:?}"),
    }
}

fn lenders(sorts: [Option<SortOrder>; 2]) -> Lenders {
    let facts = sorts
        .into_iter()
        .zip(1..)
        .map(|(animation_sort, set)| LenderFacts {
            key: LenderKey {
                borrower: ("home".into(), 0),
                lender: (FOLDERS[set as usize].into(), 0),
            },
            set: SetId(set),
            asset_space: AssetColorSpace::Srgb,
            animation_sort,
            binds: ScopeBinds::default(),
            direct: true,
        })
        .collect();
    let numbers = |list: &[u32]| -> Vec<(LenderId, u32)> {
        (1..=2)
            .flat_map(|owner| list.iter().map(move |&n| (LenderId(owner), n)))
            .collect()
    };
    Lenders::new(
        "home".into(),
        facts,
        numbers(&[1, 2, 3, 4, 5, FACE, 11])
            .into_iter()
            .map(|(lender, n)| (at(lender.0, n), (lender, n)))
            .collect(),
        numbers(&[1, 2, 3, 4, 5, 7, 8])
            .into_iter()
            .map(|(lender, n)| ((lender, n), gate(lender.0, n)))
            .collect(),
    )
}

/// 持ち主ごとのフォルダを別の組に焼いて束縛した面の表。
fn build(
    own_sort: Option<SortOrder>,
    lent_sorts: [Option<SortOrder>; 2],
) -> (EmoWorld, AtlasTable) {
    let all = "surface0\n{\nelement0,overlay,10,0,0\nelement1,overlay,110,0,0\nelement2,overlay,210,0,0\n}\n";
    let text = format!("{all}{}{}{}", faces(0), faces(1), faces(2));
    let mut shell: Shell = parse(&text);
    shell.animation_sort = own_sort;
    let mut surfaces: [Vec<Surface>; 3] = Default::default();
    // 先頭の面は番号だけを置き、焼く絵を持たない。
    for surface in &mut shell.surfaces[1..] {
        let owner = owner_of(surface);
        for element in &mut surface.elements {
            let name = element.path.as_str().to_string();
            element.path = ElementPath::lent(name, LenderId(owner as u32));
        }
        surfaces[owner].push(surface.clone());
    }
    let mut decoder = MemoryDecoder::new();
    for folder in FOLDERS {
        insert_stills(&mut decoder, Path::new(folder), FILES.map(|f| (f, 2, 2)));
        decoder.insert_unmultiplied(Path::new(folder).join("solid.png"), solid(2, 2, 9));
    }
    let sets: Vec<SurfaceSet> = FOLDERS
        .iter()
        .zip(&surfaces)
        .map(|(folder, surfaces)| SurfaceSet {
            appends: 0..0,
            surfaces,
            base_dir: Path::new(folder),
            alpha_params: AlphaParams {
                use_self_alpha: UseSelfAlpha::On,
            },
        })
        .collect();
    let baked = bake_with_limits(
        &sets,
        &decoder,
        PackConfig::default(),
        AnimationLimits::default(),
    );
    assert!(baked.errors.is_empty(), "{:?}", baked.errors);
    let mut world = EmoWorld::build(&shell);
    world.set_lenders(Arc::new(lenders(lent_sorts)), LentKeys::default());
    world.bind_atlas(&baked.table, SetId(0));
    (world, baked.table)
}

/// `top` の計画の絵を (組の番号, ファイル名) の列で返す。
fn pictures(
    (world, atlas): &(EmoWorld, AtlasTable),
    top: u32,
    binds: &BindSet,
    pattern: &PatternState,
) -> Vec<(u32, String)> {
    ops(world, atlas, top, binds, pattern)
        .iter()
        .map(|op| {
            let key = atlas.key(op.element);
            (key.set.0, key.rel_path.trim_end_matches(".png").to_string())
        })
        .collect()
}

fn named(owner: u32, names: &[&str]) -> Vec<(u32, String)> {
    names.iter().map(|n| (owner, n.to_string())).collect()
}

/// 持ち主 `owner` の着せ替え `dress` だけを着けると、一番上でも部品でも `owner` の面だけが `expected` になり、
/// ほかの持ち主の同じ番号は点かない。`parts` は見える部品に足される面。
fn only_the_owner_changes(dress: &[u32], expected: &[&str], parts: &[u32], framed: bool) {
    let built = build(None, [None, None]);
    let table = built.0.nest_table();
    for owner in 0..3 {
        let binds = worn(owner, dress);
        let (mut on_top, mut inside) = (PatternState::default(), PatternState::default());
        if framed {
            for o in 0..3 {
                inside.set_part(at(o, FACE), 3, frame(at(o, 4), 0, 0));
            }
        }
        let mut all = Vec::new();
        let mut seen: Vec<u32> = (0..3).map(|o| at(o, FACE)).collect();
        for o in 0..3 {
            if framed {
                on_top.set(3, frame(at(o, 4), 0, 0));
            }
            let lit = o == owner;
            let face = named(o, if lit { expected } else { &["body"] });
            let lit_parts: Vec<u32> = parts.iter().filter(|_| lit).map(|&p| at(o, p)).collect();
            let top = at(o, FACE);
            assert_eq!(
                pictures(&built, top, &binds, &on_top),
                face,
                "面 {top}・持ち主 {owner} の {dress:?}"
            );
            assert_eq!(visible_parts_of(&table, top, &binds, &on_top), lit_parts);
            all.extend(face);
            seen.extend(lit_parts);
        }
        seen.sort_unstable();
        assert_eq!(
            pictures(&built, ALL, &binds, &inside),
            all,
            "部品として・持ち主 {owner} の {dress:?}"
        );
        assert_eq!(visible_parts_of(&table, ALL, &binds, &inside), seen);
    }
}

#[test]
fn undressed_faces_use_the_picture_set_of_their_owner() {
    only_the_owner_changes(&[], &["body"], &[], false);
}

#[test]
fn same_number_does_not_light_another_owner() {
    only_the_owner_changes(&[2], &["body", "p2"], &[2], false);
}

/// 着ている着せ替えが、着ている別の着せ替えを差し込む位置（2 の絵は 1 の 2 枚の間）。
#[test]
fn worn_dress_is_inserted_into_another_worn_dress() {
    only_the_owner_changes(&[1, 2], &["body", "p1", "p2", "p3"], &[1, 2, 3], false);
    only_the_owner_changes(&[1], &["body", "p1", "p3"], &[1, 3], false);
}

#[test]
fn held_frame_of_a_dress_combination_needs_its_own_key() {
    only_the_owner_changes(&[3], &["body", "p4"], &[4], true);
}

#[test]
fn dressed_always_animation_needs_its_own_key() {
    only_the_owner_changes(&[4], &["body", "p5"], &[5], false);
}

#[test]
fn imported_picture_comes_from_the_owner_and_is_visible_by_its_own_key() {
    only_the_owner_changes(&[5], &["body", "p6"], &[], false);
    let (world, _) = build(None, [None, None]);
    let table = world.nest_table();
    let faces = [0, 1, 2].map(|o| at(o, FACE));
    for owner in 0..3 {
        let mut out = Vec::new();
        table.visible_imports(
            ALL,
            &faces,
            &worn(owner, &[5]),
            &PatternState::default(),
            &mut out,
        );
        let expected = ImportKey {
            surface: at(owner, FACE),
            animation: 5,
            position: 0,
        };
        assert_eq!(out, [expected], "持ち主 {owner}");
    }
}

#[test]
fn asis_picture_comes_from_the_set_of_the_owner() {
    let (world, atlas) = build(None, [None, None]);
    for set in (0..3).map(SetId) {
        let normal = atlas.resolve(set, "solid.png").expect("焼いてある");
        let asis = atlas.resolve_asis(set, "solid.png");
        assert!(asis.is_some());
        assert_eq!(asis_picture(world.world(), normal), asis, "{set:?}");
    }
}

/// 書かれていない相手の順は既定になり、自前の値に引きずられない。`base` の勝ち負けも同じ順で決まる。
#[test]
fn layer_order_follows_the_owner_of_each_surface() {
    use SortOrder::{Ascend, Descend};
    for (own, lent) in [
        (Some(Ascend), [None, Some(Ascend)]),
        (None, [Some(Ascend), Some(Descend)]),
        (Some(Descend), [Some(Ascend), None]),
    ] {
        let built = build(own.clone(), lent.clone());
        let [a, b] = lent;
        let dressed = |numbers: &[u32]| {
            BindSet::from_ids((0..3).flat_map(|o| numbers.iter().map(move |&n| gate(o, n))))
        };
        let (dress, bases) = (dressed(&[2, 5]), dressed(&[7, 8]));
        let still = PatternState::default();
        let mut all = Vec::new();
        for (owner, sort) in (0..).zip([own, a, b]) {
            let ascend = sort == Some(Ascend);
            let face = named(
                owner,
                if ascend {
                    &["body", "p6", "p2"]
                } else {
                    &["body", "p2", "p6"]
                },
            );
            let top = at(owner, FACE);
            assert_eq!(pictures(&built, top, &dress, &still), face, "面 {top}");
            assert_eq!(
                built.0.current_base_surface(top, &bases, &still),
                at(owner, if ascend { 1 } else { 3 }),
                "面 {top} の土台"
            );
            all.extend(face);
        }
        assert_eq!(pictures(&built, ALL, &dress, &still), all);
    }
}

#[test]
fn table_rows_keep_the_key_beside_the_number_only_for_lent_surfaces() {
    let (world, _) = build(None, [None, None]);
    let table = world.nest_table();
    for owner in 0..3 {
        let row = table.parts(at(owner, FACE)).expect("行が在る");
        assert_eq!(row.bind_targets[0], (1, at(owner, 1)));
        assert_eq!(row.gate(1), gate(owner, 1));
        assert_eq!(row.gates.is_empty(), owner == 0);
    }
}

/// 表に無い借り口の絵は、同じ名前の自前の絵へ束縛せず `error!` を残す。
#[test]
fn picture_of_an_unknown_lender_is_not_taken_from_the_own_set() {
    let empty = Lenders::new("home".into(), vec![], BTreeMap::new(), BTreeMap::new());
    let logs = capture_logs(|| {
        assert_eq!(empty.set_of(LenderId(0), SetId(4)), Some(SetId(4)));
        assert_eq!(empty.set_of(LenderId(1), SetId(4)), None);
    });
    assert_eq!(errors(&logs, "lender=1"), 1, "{logs}");
}
