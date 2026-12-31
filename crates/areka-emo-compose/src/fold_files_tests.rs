//! 分けた複数のファイルにまたがる、同じサーフェス番号の重なりと `surface.append`。
//!
//! 文面の列を `parse_files` に渡して面の表を組む。ファイル名と座標はテストのための作り物。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use areka_emo_atlas::{AtlasTable, SetId};
use areka_parsers::shell::{DefRef, Interval, LenderId, Shell, SortOrder, parse_files};

use crate::bind::BindSet;
use crate::keyframe::{CopiedBraces, KeyframeFault, KeyframeReading, KeyframeSource};
use crate::log_capture::capture_logs;
use crate::pattern::PatternState;
use crate::plan_test_support::{bake_atlas, bound_world, id_to_path, ops, ops_to_paths};
use crate::world::{AssetColorSpace, EmoWorld};
use crate::{LenderFacts, LenderKey, Lenders, LentKeys};

/// 渡した順の文面を読んで面の表を組み、そのときの記録も返す。
fn build(texts: &[&str], images: &[(u32, &str)]) -> (EmoWorld, String) {
    let shell = parse_files(texts.iter().copied()).shell;
    let images: BTreeMap<u32, String> = images
        .iter()
        .map(|&(id, name)| (id, name.to_string()))
        .collect();
    let mut built = None;
    let logs = capture_logs(|| built = Some(EmoWorld::build_with_images(&shell, &images)));
    (built.expect("面の表"), logs)
}

fn elements(world: &EmoWorld, id: u32) -> Vec<(u32, &str)> {
    world
        .surface(id)
        .unwrap_or_else(|| panic!("面 {id} が在る"))
        .elements
        .iter()
        .map(|e| (e.layer, e.path.as_str()))
        .collect()
}

fn collisions(world: &EmoWorld, id: u32) -> Vec<(u32, &str)> {
    world
        .surface(id)
        .unwrap_or_else(|| panic!("面 {id} が在る"))
        .collisions
        .iter()
        .map(|c| (c.index, c.name.as_str()))
        .collect()
}

fn animations(world: &EmoWorld, id: u32) -> Vec<(u32, Interval)> {
    world
        .surface(id)
        .unwrap_or_else(|| panic!("面 {id} が在る"))
        .animations
        .iter()
        .map(|a| (a.id, a.interval.clone()))
        .collect()
}

const DEFINES_10: &str = "\
surface10
{
element0,overlay,a0.png,0,0
collision0,0,0,10,10,Old
animation1.interval,random,3
animation1.pattern0,overlay,100,50,0,0
}
";

#[test]
fn two_definitions_in_two_files_add_up_and_the_first_animation_wins() {
    let second = "\
surface10
{
element0,overlay,b0.png,0,0
collision0,0,0,30,30,New
animation1.interval,bind
animation1.pattern0,overlay,200,50,0,0
animation2.interval,bind
animation2.pattern0,overlay,201,50,0,0
}
";
    let (world, _) = build(&[DEFINES_10, second], &[]);

    assert_eq!(elements(&world, 10), vec![(0, "a0.png"), (0, "b0.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old"), (0, "New")]);
    assert_eq!(
        animations(&world, 10),
        vec![(1, Interval::Random { k: 3 }), (2, Interval::Bind)]
    );
}

#[test]
fn append_in_a_later_file_reaches_a_surface_of_an_earlier_file() {
    let second = "\
surface.append10
{
element1,overlay,b1.png,0,0
collision1,0,0,30,30,Added
animation2.interval,bind
animation2.pattern0,overlay,201,50,0,0
}
";
    let (world, logs) = build(&[DEFINES_10, second], &[]);

    assert_eq!(elements(&world, 10), vec![(0, "a0.png"), (1, "b1.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old"), (1, "Added")]);
    assert_eq!(
        animations(&world, 10),
        vec![(1, Interval::Random { k: 3 }), (2, Interval::Bind)]
    );
    assert!(!logs.contains("level=WARN"), "{logs}");
}

#[test]
fn append_in_a_later_file_reaches_an_image_only_surface() {
    let second = "\
surface.append7
{
element1,overlay,b1.png,0,0
collision0,0,0,30,30,Added
}
";
    let (world, logs) = build(&["charset,UTF-8\n", second], &[(7, "surface7.png")]);

    assert_eq!(
        elements(&world, 7),
        vec![(0, "surface7.png"), (1, "b1.png")]
    );
    assert_eq!(collisions(&world, 7), vec![(0, "Added")]);
    assert!(!logs.contains("level=WARN"), "{logs}");
}

#[test]
fn append_does_not_reach_a_surface_first_defined_in_a_later_file() {
    let appends = "\
surface.append10
{
element1,overlay,add.png,0,0
collision1,0,0,30,30,Added
}
";
    let (world, logs) = build(&[appends, DEFINES_10], &[]);

    assert_eq!(elements(&world, 10), vec![(0, "a0.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old")]);
    let warned: Vec<&str> = logs.lines().filter(|l| l.contains("level=WARN")).collect();
    assert_eq!(warned.len(), 1, "{logs}");
    assert!(warned[0].contains("未存在"), "{logs}");
    assert!(warned[0].contains("id=10"), "{logs}");

    // 順を入れ替えれば、同じ追記が効いて記録は出ない。
    let (world, logs) = build(&[DEFINES_10, appends], &[]);
    assert_eq!(elements(&world, 10), vec![(0, "a0.png"), (1, "add.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old"), (1, "Added")]);
    assert!(!logs.contains("level=WARN"), "{logs}");
}

/// 渡した順の文面のキーフレームの記録の（文面の番号, 行の番号, 種類）。
fn keyframe_faults(texts: &[&str]) -> Vec<(usize, usize, KeyframeFault)> {
    let text = parse_files(texts.iter().copied());
    let source = KeyframeSource {
        text: &text.keyframes,
        shell: &text.shell,
    };
    let reading = KeyframeReading::new(&[source], CopiedBraces::default());
    let (_, issues) = EmoWorld::build_with_keyframes(
        &text.shell,
        &BTreeMap::new(),
        Arc::default(),
        Default::default(),
        reading,
        false,
    );
    let issues = issues.into_iter();
    issues
        .map(|issue| (issue.row.file, issue.row.line, issue.fault))
        .collect()
}

#[test]
fn the_same_name_on_the_same_line_of_two_files_is_taken_once_per_file() {
    let named = "surface0\n{\nelement0,overlay,a.png,0,0,--name,身\n}\n";
    let taken = || KeyframeFault::NameTaken("身".into());

    assert_eq!(keyframe_faults(&[named]), []);
    assert_eq!(keyframe_faults(&[named, named]), [(1, 3, taken())]);
    assert_eq!(
        keyframe_faults(&[named, named, named]),
        [(1, 3, taken()), (2, 3, taken())]
    );
}

/// 行を読む段の記録と、割り当てた後の記録が同じ種類でも、違うファイルの行なら 1 件にまとめない。
#[test]
fn faults_on_the_same_line_of_two_files_stay_apart() {
    let once = "surface0\n{\nkeyframe,hop\n}\n";
    let twice = "surface0\n{\nkeyframe,hop,hop\n}\n";
    let fault = || KeyframeFault::AppliedTwice(vec!["hop".into()]);

    assert_eq!(keyframe_faults(&[twice]), [(0, 3, fault())]);
    assert_eq!(
        keyframe_faults(&[once, twice]),
        [(0, 3, fault()), (1, 3, fault())]
    );
}

#[test]
fn keyframe_faults_are_listed_by_file_then_line() {
    let late = "\n\n\nkeyframe.\n{\n}\n";
    let early = "surface0\n{\nkeyframe\n}\nkeyframe.\n{\n}\n";
    let places: Vec<_> = (keyframe_faults(&[late, early]).into_iter())
        .map(|(file, line, _)| (file, line))
        .collect();
    assert_eq!(places, [(0, 4), (1, 3), (1, 5)]);
}

const PICTURES: [&str; 6] = [
    "body.png",
    "r.png",
    "g.png",
    "b.png",
    "y.png",
    "surface7.png",
];

/// 面 1〜4 は 1 色の部品。
const PARTS: &str = "\
surface1
{
element0,overlay,r.png,0,0
}
surface2
{
element0,overlay,g.png,0,0
}
surface3
{
element0,overlay,b.png,0,0
}
surface4
{
element0,overlay,y.png,0,0
}
";

/// アニメーション `n` が部品 `n` を重ねる行。
fn stacked(numbers: &[u32]) -> String {
    let line =
        |n: &u32| format!("animation{n}.interval,bind\nanimation{n}.pattern0,overlay,{n},0,0,0\n");
    numbers.iter().map(line).collect()
}

fn brace(heading: &str, body: bool, rows: &str) -> String {
    let body = if body {
        "element0,overlay,body.png,0,0\n"
    } else {
        ""
    };
    format!("{heading}\n{{\n{body}{rows}}}\n")
}

fn declared(value: Option<&str>) -> String {
    value.map_or_else(String::new, |value| {
        format!("descript\n{{\nanimation-sort,{value}\n}}\n")
    })
}

/// 着せ替え 1〜5 を全部着けた面 `top` の絵の名前（下から）。
fn stacking(world: &EmoWorld, atlas: &AtlasTable, top: u32) -> Vec<String> {
    let binds = BindSet::from_ids(1..=5);
    let ops = ops(world, atlas, top, &binds, &PatternState::default());
    ops_to_paths(&ops, &id_to_path(atlas, &PICTURES))
}

/// 土台の `body.png` の上に、`ascend` なら大きい番号から順に色を重ねた列。
fn colours(ascend: bool) -> Vec<&'static str> {
    let mut colours = vec!["r.png", "g.png", "b.png", "y.png"];
    if ascend {
        colours.reverse();
    }
    [vec!["body.png"], colours].concat()
}

#[test]
fn every_surface_is_stacked_by_the_animation_sort_of_the_last_file_that_writes_it() {
    let all = stacked(&[1, 2, 3, 4]);
    let first = [
        PARTS.to_owned(),
        brace("surface10", true, &all),
        brace("surface12", true, &stacked(&[1, 3])),
        // 部品として 11 番を置く面。
        brace(
            "surface13",
            true,
            "animation5.interval,bind\nanimation5.pattern0,overlay,11,0,0,0\n",
        ),
        // `base` は描く順の最後のものが勝つ。
        brace(
            "surface14",
            true,
            "animation1.interval,bind\nanimation1.pattern0,base,11,0,0,0\n\
             animation2.interval,bind\nanimation2.pattern0,base,1,0,0,0\n",
        ),
        brace(
            "surface15",
            true,
            "animation1.interval,bind\nanimation1.pattern0,base,11,0,0,0\n",
        ),
    ]
    .concat();
    let second = [
        brace("surface11", true, &all),
        brace("surface.append12", false, &stacked(&[2, 4])),
        brace("surface.append7", false, &all),
    ]
    .concat();
    let atlas = bake_atlas(Path::new("shell/master"), &PICTURES);

    for (one, two, ascend) in [
        (Some("descend"), Some("ascend"), true),
        (Some("ascend"), Some("descend"), false),
        (Some("ascend"), None, true),
        (None, Some("ascend"), true),
    ] {
        let first = declared(one) + &first;
        let second = declared(two) + &second;
        let shell = parse_files([first.as_str(), second.as_str()]).shell;
        let world = bound_world(&shell, &[(7, "surface7.png")], &atlas);
        let got = |top| stacking(&world, &atlas, top);
        let case = format!("{one:?}／{two:?}");

        for top in [10, 11, 12, 15] {
            assert_eq!(got(top), colours(ascend), "{case} 面 {top}");
        }
        let mut image_only = colours(ascend);
        image_only[0] = "surface7.png";
        assert_eq!(got(7), image_only, "{case}");
        assert_eq!(
            got(13),
            [vec!["body.png"], colours(ascend)].concat(),
            "{case}"
        );
        let base = if ascend { colours(true) } else { vec!["r.png"] };
        assert_eq!(got(14), base, "{case}");
    }
}

/// 相手の 0 番を 100 番として借りた面の表。`own` は自前の文面で、借りた面への追記は番号を直に書く。
fn borrowing(own: [&str; 2], lender: &Shell, atlas: &AtlasTable) -> EmoWorld {
    let mut shell = parse_files(own).shell;
    let mut lent = lender.surfaces[0].clone();
    lent.targets = vec![areka_parsers::shell::AppendTarget::Single(100)];
    shell
        .definitions
        .insert(0, DefRef::Surface(shell.surfaces.len()));
    shell.surfaces.push(lent);
    let facts = LenderFacts {
        key: LenderKey {
            borrower: ("home".into(), 0),
            lender: ("lender".into(), 0),
        },
        set: SetId(0),
        asset_space: AssetColorSpace::Srgb,
        animation_sort: lender.animation_sort.clone(),
        binds: Default::default(),
        direct: true,
    };
    let lenders = Lenders::new(
        "home".into(),
        vec![facts],
        BTreeMap::from([(100, (LenderId(1), 0))]),
        (1..=5).map(|n| ((LenderId(1), n), n)).collect(),
    );
    let mut world = EmoWorld::build(&shell);
    world.set_lenders(Arc::new(lenders), LentKeys::default());
    world.bind_atlas(atlas, SetId(0));
    world
}

#[test]
fn a_borrowed_surface_keeps_the_animation_sort_of_its_lender() {
    use SortOrder::{Ascend, Descend};
    let atlas = bake_atlas(Path::new("shell/master"), &PICTURES);
    let lent_text = brace("surface0", true, &stacked(&[1, 2]));
    let lender_of = |one, two| {
        let first = declared(one) + &lent_text;
        let second = declared(two);
        parse_files([first.as_str(), second.as_str()]).shell
    };
    let added = brace("surface.append100", false, &stacked(&[3, 4]));

    for (lender, sort, own, ascend) in [
        (
            lender_of(Some("descend"), Some("ascend")),
            Some(Ascend),
            "descend",
            true,
        ),
        (
            lender_of(Some("ascend"), Some("descend")),
            Some(Descend),
            "ascend",
            false,
        ),
        (lender_of(None, None), None, "ascend", false),
        (
            lender_of(Some("ascend"), Some("sideways")),
            Some(SortOrder::Other("sideways".into())),
            "sideways",
            false,
        ),
    ] {
        assert_eq!(lender.animation_sort, sort);
        let first = PARTS.to_owned() + &brace("surface10", true, &stacked(&[1, 2, 3, 4]));
        let second = declared(Some(own)) + &added;
        let world = borrowing([&first, &second], &lender, &atlas);
        assert_eq!(
            stacking(&world, &atlas, 100),
            colours(ascend),
            "{sort:?}／{own}"
        );
        assert_eq!(
            stacking(&world, &atlas, 10),
            colours(own == "ascend"),
            "自前の面 {own}"
        );
    }
}
