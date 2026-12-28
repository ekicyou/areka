//! 借りたサーフェスを 1 つのシェルへ写す段の決定論テスト。

use areka_emo_compose::SurfaceMaster;
use areka_parsers::shell::{Interval, parse_all};

use super::super::overrides::{NoteKind, TOO_MANY};
use super::super::read::read_shell;
use super::super::tests::{Roots, faces, sakura};
use super::*;
use crate::load_records::LoadRecords;

/// 合成シェルの自前の分。
#[derive(Default)]
struct Mine<'a> {
    text: &'a str,
    pictures: &'a [u32],
    binds: BindGroupDefaults,
}

fn mine(text: &str) -> Mine<'_> {
    Mine {
        text,
        ..Mine::default()
    }
}

fn copy_up_to(roots: &Roots, mine: Mine<'_>, limit: usize) -> Copied {
    let traced = roots.trace(mine.text);
    let parsed = parse_all(mine.text);
    let pictures = mine.pictures.iter();
    let own = OwnShell {
        shell: parsed.shell,
        lent: &parsed.lent,
        images: &pictures
            .map(|&id| (id, format!("surface{id}.png")))
            .collect(),
        binds: &mine.binds,
    };
    copy_within(own, &traced, limit)
}

fn copy(roots: &Roots, mine: Mine<'_>) -> Copied {
    copy_up_to(roots, mine, MAX_COPIED_LINES)
}

fn world(shell: &Shell) -> EmoWorld {
    EmoWorld::build_with_images_quiet(shell, &BTreeMap::new())
}

/// 自前の別名の候補（書いた順）。
fn rows(copied: &Copied) -> Vec<(&str, &[u32])> {
    let rows = copied.shell.aliases.iter();
    rows.map(|row| (row.key.as_str(), row.ids.as_slice()))
        .collect()
}

/// 番号 `number` を指すブレスの、並び順の（種類, element の画像, 借り口）。
fn braces(copied: &Copied, number: u32) -> Vec<(&str, Vec<(&str, u32)>)> {
    let shell = &copied.shell;
    let only = |targets: &[AppendTarget]| targets == [AppendTarget::Single(number)];
    shell
        .definitions
        .iter()
        .filter_map(|def| match *def {
            DefRef::Surface(at) => {
                let brace = &shell.surfaces[at];
                only(&brace.targets).then(|| ("surface", paths(&brace.elements)))
            }
            DefRef::Append(at) => {
                let brace = &shell.appends[at];
                only(&brace.targets).then(|| ("append", paths(&brace.elements)))
            }
            _ => None,
        })
        .collect()
}

fn paths(elements: &[Element]) -> Vec<(&str, u32)> {
    let paths = elements.iter().map(|e| &e.path);
    paths.map(|p| (p.as_str(), p.lender().0)).collect()
}

/// 写したサーフェスを、相手の番号と相手だけの書き方へ戻す。写していない番号は 99 へ戻す。
fn as_alone(copied: &Copied, lender: LenderId, mut master: SurfaceMaster) -> SurfaceMaster {
    let back = |number: u32| {
        let mut rows = copied.numbered.numbers.iter();
        let found = rows.find(|&(&(k, _), &n)| k == lender && n == number);
        assert!(!copied.own.contains(&number), "自前の {number} を指す");
        found.map_or(99, |(&(_, id), _)| id)
    };
    master.id = back(master.id);
    for element in &mut master.elements {
        assert_eq!(element.path.lender(), lender);
        if let ElementKind::Surface(number) = element.kind {
            element.kind = ElementKind::Surface(back(number));
            element.path = ElementPath::new(back(number).to_string());
        }
        element.path = ElementPath::new(element.path.as_str().to_string());
    }
    for collision in &mut master.collisions {
        if let CollisionShape::Region(region) = &mut collision.shape {
            assert_eq!(region.file.lender(), lender);
            region.file = ElementPath::new(region.file.as_str().to_string());
        }
    }
    for pattern in master.animations.iter_mut().flat_map(|a| &mut a.patterns) {
        if pattern_word(pattern.method.as_str()) == PatternWord::Draw && pattern.surface_id >= 0 {
            pattern.surface_id = back(pattern.surface_id as u32).into();
        }
    }
    master
}

const LENDER: &str = "\
surface.append7
{
element1,overlay,early.png,1,2
point.osuwaripos.y,8
}
surface.append8,20
{
element2,overlay,early.png,3,4
}
surface0-3,!2,1
{
name,ふつう
element0,overlay,body.png,0,0
element1,overlay,7,5,6
element2,overlay,99,0,0
element3,overlay,99999999999,0,0
element4,interpolate,edge.png,7,8,--clipping,0,0,5,5
collision0,1,2,3,4,Head
collisionex1,Hand,region,mask.png,10,20,30
collisionex2,Foot,circle,5,5,5
animation5.interval,bind
animation5.pattern0,overlay,7,0,1,2
animation5.pattern1,insert,7,0,0,0
animation5.pattern2,import,piece.png,0,3,4
animation5.pattern3,add,99,0,0,0
animation7.interval,random,4
animation7.option,exclusive,(5,7)
animation7.pattern0,overlay,3,10,0,0
animation7.pattern1,move,7,10,3,4
animation7.pattern2,start,7,0,0,0
animation7.pattern3,alternativestart,(5,7),0,0,0
animation7.pattern4,overlay,-1,0,0,0
}
surface1
{
element0,overlay,second.png,0,0
collision0,5,6,7,8,Bust
animation5.interval,always
animation5.pattern0,overlay,3,0,0,0
point.osuwaripos.x,3
}
surface8
{
element0,overlay,drawn.png,0,0
}
surface9
{
element1,overlay,above.png,0,0
}
surface20
{
element0,overlay,late.png,0,0
}
surface.append0-9,!3
{
element5,overlay,1,0,0
animation9.interval,talk,3
animation9.pattern0,base,0,0,0,0
point.osuwaripos.x,12
}
surface.append30
{
element1,overlay,nobody.png,0,0
}
";

#[test]
fn a_copied_surface_is_the_one_the_lender_shows_alone() {
    let roots = Roots::new(&[("g/shell/z", &faces(&[1])), ("g/shell/a", LENDER)]);
    for id in [7, 8, 9, 12] {
        std::fs::write(roots.dir(&format!("g/shell/a/surface{id}.png")), "").unwrap();
    }
    let own = faces(&[7, 99, i32::MAX as u32]) + &sakura("z,[z:1]\np/*,[a:*]");
    let read = read_shell(&roots.dir("g/shell/a"), LoadRecords::Emit).unwrap();
    let alone = EmoWorld::build_with_images_quiet(&read.shell, &read.images);
    let copied = copy(&roots, mine(&own));
    let world = world(&copied.shell);

    let lender = LenderId(2);
    let mut ids = Vec::new();
    for (&(_, id), &number) in copied.numbered.numbers.range((lender, 0)..) {
        assert_eq!(number, 1_001_000_000 + id);
        let copy = as_alone(&copied, lender, world.surface(number).unwrap().clone());
        assert_eq!(&copy, alone.surface(id).unwrap(), "相手の {id}");
        assert_eq!(world.osuwari_point(number), alone.osuwari_point(id), "{id}");
        ids.push(id);
    }
    assert_eq!(ids, [0, 1, 3, 7, 8, 9, 12, 20]);
    assert!(alone.osuwari_point(7).is_some_and(|p| p.y == Some(8)));
    // 自前の 3 つと、写した 9 つ（z の 1 つを含む）だけが在る。
    assert_eq!(world.surface_ids().count(), 12);
    assert_eq!(
        world.surface(7).unwrap().elements[0].path.as_str(),
        "p7.png"
    );
}

#[test]
fn a_reference_to_a_surface_that_was_not_copied_hits_nothing() {
    const MAX: u32 = i32::MAX as u32;
    let roots = Roots::new(&[("g/shell/a", LENDER)]);
    let own = faces(&[99, MAX, MAX - 2]) + &sakura("x,[a:3]");
    let copied = copy(&roots, mine(&own));
    let world = world(&copied.shell);
    assert_eq!(
        world
            .surface(copied.numbered.numbers[&(LenderId(1), 3)])
            .unwrap()
            .elements[2]
            .kind,
        ElementKind::Surface(MAX - 1)
    );
    assert!(world.surface(MAX - 1).is_none());

    let keyed = copy(&roots, mine(&sakura("x,[a:3]\n2147483647,[99]")));
    assert_eq!(keyed.nowhere, MAX - 1, "別名の数字の鍵も避ける");
}

#[test]
fn a_picture_comes_before_the_braces_of_the_lender() {
    let lender = "surface.append5\n{\nelement1,overlay,a.png,0,0\n}\n\
                  surface.append6\n{\nelement1,overlay,b.png,0,0\n}\n\
                  surface6,7\n{\nelement0,overlay,c.png,0,0\n}\n";
    let roots = Roots::new(&[("g/shell/a", lender)]);
    for id in [4, 5, 6, 7] {
        std::fs::write(roots.dir(&format!("g/shell/a/surface{id}.png")), "").unwrap();
    }
    let copied = copy(
        &roots,
        mine("surface5\n{\n}\nsakura.surface.alias\n{\np/*,[a:*]\n}\n"),
    );
    let of = |id: u32| braces(&copied, 1_000_000_000 + id);
    assert_eq!(of(4), [("surface", vec![("surface4.png", 1)])]);
    assert_eq!(
        of(5),
        [
            ("surface", vec![("surface5.png", 1)]),
            ("append", vec![("a.png", 1)]),
        ]
    );
    assert_eq!(
        of(6),
        [
            ("surface", vec![]),
            ("append", vec![("b.png", 1)]),
            ("surface", vec![("c.png", 1)]),
        ],
        "element0 が在れば画像は使わない"
    );
    assert_eq!(of(7), [("surface", vec![("c.png", 1)])]);
    let own = copied.shell.definitions.iter().position(
        |def| matches!(def, DefRef::Surface(at) if copied.shell.surfaces[*at].targets == [AppendTarget::Single(5)]),
    );
    assert_eq!(own, Some(7), "自前の定義は、写したブレスの後ろ");
}

#[test]
fn animation_numbers_and_the_numbers_they_name_stay() {
    let roots = Roots::new(&[("g/shell/a", LENDER)]);
    let copied = copy(&roots, mine(&sakura("x,[a:1]")));
    let world = world(&copied.shell);
    let face = world.surface(1_000_000_001).unwrap();
    let ids: Vec<_> = face.animations.iter().map(|a| a.id).collect();
    assert_eq!(ids, [5, 7, 9]);
    assert_eq!(face.animations[0].interval, Interval::Bind);
    let of = |at: usize| -> Vec<(i64, &str)> {
        let patterns = face.animations[at].patterns.iter();
        patterns
            .map(|p| (p.surface_id, p.target.as_str()))
            .collect()
    };
    assert_eq!(of(0)[1..3], [(7, "7"), (0, "piece.png")]);
    assert_eq!(of(1)[0].0, 1_000_000_003);
    assert_eq!(of(1)[2..], [(7, "7"), (0, "(5,7)"), (-1, "-1")]);
}

#[test]
fn cursors_tooltips_and_boxes_are_not_copied() {
    let extra = "sakura.cursor\n{\nmouseup0,Head,a.cur\n}\nsakura.tooltips\n{\nHead,あたま\n}\n\
                 balloon.b\n{\nsize,20,10\n}\n";
    let with =
        extra.to_string() + "surface1\n{\nelement0,overlay,a.png,0,0\nelement1,balloon,b,0,0\n}\n";
    let roots = Roots::new(&[("g/shell/a", &with), ("g/shell/b", &faces(&[1]))]);
    let copied = copy(&roots, mine(&sakura("x,[a:1]")));
    assert_eq!(
        braces(&copied, 1_000_000_001),
        [("surface", vec![("a.png", 1)])]
    );
    assert_eq!(copied.shell.surfaces.len(), 1);
    assert_eq!(copied.shell.appends.len(), 0);
}

#[test]
fn only_the_candidates_that_exist_remain_in_the_written_order() {
    let roots = Roots::new(&[("g/shell/a", &(faces(&[1, 2]) + &sakura("deep,[a:1]")))]);
    let own = faces(&[5])
        + "surface5\n{\nname,なまえ\n}\n"
        + &sakura("own,[77,6,5]\nmix,[gone:1,a:2,5,a:77,me:5,A:1,78]\nnone,[a:77]\nempty,[77]")
        + "kero.surface.alias\n{\n10,[a:1]\n}\nsurface.alias\n{\ns/x,[a:kero.1,5]\n}\n";
    let copied = copy(
        &roots,
        Mine {
            pictures: &[6],
            ..mine(&own)
        },
    );
    assert_eq!(
        rows(&copied),
        [
            ("なまえ", &[5][..]),
            ("own", &[6, 5]),
            ("mix", &[1_001_000_002, 5, 1_001_000_001]),
            ("none", &[]),
            ("empty", &[]),
            ("10", &[1_001_000_001]),
            ("s/x", &[1_002_000_001, 5]),
        ]
    );
}

#[test]
fn no_assigned_number_can_be_called_as_something_else() {
    let n = |k: u32| 1_000_000_000 + k;
    let b = faces(&[n(5)])
        + &sakura(&format!("{},[{}]\n*,[c:*]\nx/*,[d:*]", n(6), n(5)))
        + &format!("kero.surface.alias\n{{\n{},[{}]\n}}\n", n(7), n(5))
        + &format!("surface{}\n{{\nname,{}\n}}\n", n(5), n(8));
    let roots = Roots::new(&[
        ("g/shell/a", &faces(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, n(10)])),
        ("g/shell/b", &b),
        ("g/shell/c", &faces(&[n(9)])),
        ("g/shell/d", &faces(&[n(10)])),
    ]);
    let own = faces(&[n(1)])
        + &format!("surface3\n{{\nname,{}\n}}\n", n(4))
        + &sakura("p/*,[a:*]")
        + &format!("kero.surface.alias\n{{\n{},[3]\n*,[b:*]\n}}\n", n(3));
    let copied = copy(
        &roots,
        Mine {
            pictures: &[n(2)],
            ..mine(&own)
        },
    );
    let of_a: Vec<_> = (1..=10)
        .map(|id| copied.numbered.numbers[&(LenderId(1), id)])
        .collect();
    let spilled = |k: u32| 2_000_000_000 + k;
    assert_eq!(
        of_a,
        [
            spilled(0),
            spilled(1),
            spilled(2),
            spilled(3),
            spilled(4),
            spilled(5),
            n(7),
            spilled(6),
            spilled(7),
            n(10),
        ],
        "b の kero の別名と、`x/` を付けて呼ぶ d の番号だけは、数字だけでは呼べない"
    );
    let assigned: BTreeSet<_> = copied.numbered.numbers.values().copied().collect();
    let callable = [1, 2, 3, 4, 5, 6, 8, 9].map(n);
    assert!(callable.iter().all(|number| !assigned.contains(number)));
    assert!(copied.own.is_disjoint(&assigned) && copied.own.contains(&n(2)));
}

/// 畳み込みに入らなかった自前のブレスの番号も、割り当てに使わない。
#[test]
fn a_number_of_an_own_brace_the_fold_dropped_is_not_assigned() {
    let roots = Roots::new(&[("g/shell/a", &faces(&[1]))]);
    let own = faces(&[1_000_000_001]);
    let traced = roots.trace(&own);
    let parsed = parse_all(&own);
    let forbidden = forbidden_numbers(&BTreeSet::new(), &parsed.shell, &parsed.lent, &traced);
    assert_eq!(forbidden, BTreeSet::from([1_000_000_001]));
}

#[test]
fn keys_avoid_the_dress_up_and_animation_numbers_of_the_composite_shell() {
    let roots = Roots::new(&[("g/shell/a", &faces(&[1]))]);
    std::fs::write(
        roots.dir("g/shell/a/descript.txt"),
        "charset,UTF-8\nsakura.bindgroup20.name,服,赤\nkero.bindgroup10.name,帽子,赤\n\
         kero.bindgroup11.default,1\nkero.bindgroup12.hover,Head\n",
    )
    .unwrap();
    let own = "surface1\n{\nanimation3000000000.interval,bind\n}\n\
               surface.append1\n{\nanimation3000000001.interval,never\n}\n"
        .to_string()
        + &sakura("x,[a:kero.1]");
    let binds = ScopeBinds {
        default_on: vec![3_000_000_002],
        ..ScopeBinds::default()
    };
    let copied = copy(
        &roots,
        Mine {
            binds: BindGroupDefaults::from([(4, binds)]),
            ..mine(&own)
        },
    );
    let gate = |bindgroup, gate| ((LenderId(1), bindgroup), gate);
    assert_eq!(
        copied.numbered.gates,
        BTreeMap::from([
            gate(10, 3_000_000_003),
            gate(11, 3_000_000_004),
            gate(12, 3_000_000_005),
        ])
    );
}

/// `lines` 行を写すサーフェス。
fn lines(id: u32, lines: u32) -> String {
    let elements: String = (0..lines)
        .map(|n| format!("element{n},overlay,p.png,0,0\n"))
        .collect();
    format!("surface{id}\n{{\n{elements}}}\n")
}

#[test]
fn the_own_lines_are_reserved_and_a_surface_that_does_not_fit_is_refused_whole() {
    let a = lines(1, 1)
        + "surface.append1\n{\nelement5,overlay,2,0,0\n}\n"
        + &lines(2, 3)
        + &lines(3, 1);
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/b", &lines(1, 1))]);
    std::fs::write(roots.dir("g/shell/b/surface2.png"), "").unwrap();
    // 自前は 2 行ずつの番号 2 つで 4 行。13 行のブレスは上限を超えるので、もともと捨てられる。
    let own = lines(0, 13)
        + "surface5-6\n{\nelement0,overlay,p.png,0,0\ncollision0,0,0,1,1,H\n}\n"
        + &sakura("p,[a:2,a:1]\nq/*,[a:*]\nr/*,[b:*]");
    let copied = copy_up_to(&roots, mine(&own), 8);
    let at = |k, id| (LenderId(k), id);
    assert_eq!(copied.over_lines, [at(1, 2), at(2, 2)]);
    let kept: Vec<_> = copied.numbered.numbers.keys().copied().collect();
    assert_eq!(kept, [at(1, 1), at(1, 3), at(2, 1)]);
    assert_eq!(rows(&copied), [("p", &[1_000_000_001][..])]);
    assert_eq!(
        braces(&copied, 1_000_000_001)[1],
        ("append", vec![("2147483647", 1)]),
        "断ったサーフェスは指さない"
    );
    assert!(copied.shell.surfaces.iter().all(|s| s.elements.len() != 3));

    let short_by_one = copy_up_to(&roots, mine(&own), 11);
    assert_eq!(short_by_one.over_lines, [at(2, 2)]);
    assert!(copy_up_to(&roots, mine(&own), 12).over_lines.is_empty());
}

#[test]
fn overrides_are_counted_with_the_own_lines_and_do_not_name_a_refused_surface() {
    let roots = Roots::new(&[("g/shell/a", &(lines(1, 5) + &lines(2, 3) + &lines(3, 4)))]);
    // 追記は 1 番と 3 番に 2 行ずつ、置き換えは 2 番に 1 行で、自前は 5 行。
    let own = sakura("x/*,[a:*]")
        + "surface.append,a:1,a:3\n{\nelement7,overlay,7.png,0,0\nelement8,overlay,8.png,0,0\n}\n"
        + "surface,a:2\n{\nelement0,overlay,new.png,0,0\n}\n";
    let whole = copy_up_to(&roots, mine(&own), 14);
    assert!(whole.over_lines.is_empty());
    let short = copy_up_to(&roots, mine(&own), 13);
    let numbers = |id: u32| 1_000_000_000 + id;
    assert_eq!(short.over_lines, [(LenderId(1), 3)]);
    let world = world(&short.shell);
    let ids: Vec<_> = world.surface_ids().collect();
    assert_eq!(ids, [numbers(1), numbers(2)]);
    assert_eq!(world.surface(numbers(1)).unwrap().elements.len(), 7);
    let named = short.shell.appends[0].targets.clone();
    assert_eq!(named, [AppendTarget::Single(numbers(1))]);

    // 置き換えられて写さない相手の行は数えない。
    let roots = Roots::new(&[("g/shell/a", &faces(&[1]))]);
    let huge = "surface,a:1\n{\nelement0,overlay,a.png,0,0\n}\n";
    let copied = copy_up_to(&roots, mine(&(sakura("x,[a:1]") + huge)), 1);
    assert!(copied.over_lines.is_empty());
}

/// 中身の無いブレスも、番号ごとに 1 つ写るので 1 行に数える。
#[test]
fn an_empty_brace_counts_as_one_line() {
    let a = lines(1, 1) + &"surface.append1-3\n{\n}\n".repeat(4);
    let roots = Roots::new(&[("g/shell/a", &a)]);
    let over = |limit| copy_up_to(&roots, mine(&sakura("x,[a:1]")), limit).over_lines;
    assert_eq!(over(5), []);
    assert_eq!(over(4), [(LenderId(1), 1)]);
}

#[test]
fn another_lender_does_not_change_the_copies_of_the_first() {
    let roots = Roots::new(&[("g/shell/a", LENDER), ("g/shell/b", LENDER)]);
    let of_a = |own: &str, k: u32| {
        let copied = copy(&roots, mine(own));
        let world = world(&copied.shell);
        let mut masters = Vec::new();
        for (&(lender, _), &number) in &copied.numbered.numbers {
            if lender == LenderId(k) {
                let master = world.surface(number).unwrap().clone();
                masters.push((number, as_alone(&copied, lender, master)));
            }
        }
        masters
    };
    let first = of_a(&sakura("p/*,[a:*]"), 1);
    assert_eq!(first.len(), 6);
    assert_eq!(
        of_a(&sakura("p/*,[a:*]\nq/*,[b:*]\nr/*,[a:kero.*]"), 1),
        first
    );
    let second = of_a(&sakura("q/*,[b:*]\np/*,[a:*]"), 2);
    let shown = |rows: &[(u32, SurfaceMaster)]| -> Vec<_> {
        rows.iter().map(|(_, master)| master.clone()).collect()
    };
    assert_eq!(shown(&second), shown(&first));
}

/// 相手 `b` が `c` に足した行も、写す行に数える。置き換えた元の行は数えない。
#[test]
fn rows_a_lender_wrote_on_its_lender_are_counted_too() {
    let face = |id: u32, rows: u32| {
        let rows: String = (0..rows)
            .map(|n| format!("element{n},overlay,p.png,0,0\n"))
            .collect();
        format!("surface{id}\n{{\n{rows}}}\n")
    };
    let b = sakura("c/*,[c:*]")
        + "surface.append,c:1\n{\nelement8,overlay,h.png,0,0\nelement9,overlay,h.png,0,0\n}\n\
           surface.append,c:2\n{\nelement7,overlay,h.png,0,0\n}\n\
           surface,c:2\n{\nelement0,overlay,h.png,0,0\n}\n";
    let roots = Roots::new(&[
        ("g/shell/c", &(face(1, 1) + &face(2, 5))),
        ("g/shell/b", &b),
    ]);
    let over = |limit| {
        let copied = copy_up_to(&roots, mine(&sakura("b/*,[b:*]")), limit);
        copied
            .over_lines
            .iter()
            .map(|&(_, id)| id)
            .collect::<Vec<_>>()
    };
    assert_eq!(over(4), Vec::<u32>::new());
    assert_eq!(over(3), [2]);
    assert_eq!(over(2), [1]);
}

/// 前の自前のブレスで行の上限が埋まり、畳み込みが捨てる `surface` の見出しは、相手のサーフェスを置き換えない。
#[test]
fn a_replacing_heading_the_fold_drops_leaves_the_surfaces_of_the_lender() {
    let roots = Roots::new(&[("g/shell/c", &faces(&[1, 2, 3]))]);
    let body = "{\nelement1,overlay,a.png,0,0\nelement2,overlay,b.png,0,0\n}\n";
    let left = |limit: usize| {
        let own = sakura("c/*,[c:*]") + &format!("surface90-92\n{body}surface,c:1-3\n{body}");
        let copied = copy_up_to(&roots, mine(&own), limit);
        let theirs = |number: &&u32| !braces(&copied, **number).is_empty();
        let kept = copied.numbered.numbers.values().filter(theirs).count();
        let notes = copied.override_notes.iter().map(|note| match &*note.kind {
            NoteKind::Refused { reason, .. } => *reason,
            _ => "ほかの理由",
        });
        (kept, notes.collect::<Vec<_>>())
    };
    // 自前の 6 行と見出しの 6 行が入れば置き換え、相手のブレスは写さない。
    assert_eq!(left(12), (0, vec![]));
    assert_eq!(left(11), (3, vec![TOO_MANY]));
}

/// 畳み込みと同じ数え方で、`limit` に入りきらず捨てられるブレスの数。
fn dropped_by_the_fold(shell: &Shell, limit: usize) -> usize {
    let mut left = LinesLeft(limit);
    let mut dropped = 0;
    for &def in &shell.definitions {
        let ids = expand_targets(targets_of(shell, def));
        if !left.takes(ids.len(), lines_of(shell, def)) {
            dropped += 1;
        }
    }
    dropped
}

fn rows_under(heading: &str, rows: u32) -> String {
    let rows: String = (1..=rows)
        .map(|n| format!("element{n},overlay,p.png,0,0\n"))
        .collect();
    format!("{heading}\n{{\n{rows}}}\n")
}

/// 行の上限で相手のサーフェスを断ると、それを指す見出しから番号が減る。入りきらなかった自前のブレスを残すと、
/// 畳み込みがその空きに入れ、後ろの置き換える見出しを捨てて、借りたサーフェスが消える。
#[test]
fn an_own_brace_that_does_not_fit_is_refused_with_its_numbers() {
    let roots = Roots::new(&[("g/shell/c", &faces(&[1, 2, 3]))]);
    let own = sakura("c/*,[c:*]")
        + &rows_under("surface.append,c:1", 6)
        + &rows_under("surface60", 7)
        + &rows_under("surface,c:2", 4);
    let copied = copy_up_to(&roots, mine(&own), 10);
    assert_eq!(copied.over_lines, [(LenderId(1), 1), (LenderId(1), 3)]);
    assert_eq!(dropped_by_the_fold(&copied.shell, 10), 0);
    let world = world(&copied.shell);
    let ids: Vec<_> = world.surface_ids().collect();
    assert_eq!(ids, [1_000_000_002], "置き換えた 2 番だけが在る");
    assert_eq!(world.surface(ids[0]).unwrap().elements.len(), 4);
    assert_eq!(copied.own, BTreeSet::new(), "断ったブレスの番号は残らない");
    let notes = copied.override_notes.iter();
    let notes: Vec<_> = notes.map(|note| (&*note.heading, &*note.kind)).collect();
    let refused = NoteKind::Refused {
        text: "surface60".to_string(),
        reason: TOO_MANY,
    };
    assert_eq!(notes, [("surface60", &refused)]);

    // 断った見出しの自前の番号も、ほかのブレスに無ければ残らない。
    let own =
        sakura("c/*,[c:*]") + &rows_under("surface71", 1) + &rows_under("surface70-71,c:1", 2);
    let own_has = |limit| {
        let own = copy_up_to(&roots, mine(&own), limit).own;
        [70, 71].map(|id| own.contains(&id))
    };
    assert_eq!(own_has(6), [false, true]);
    assert_eq!(own_has(7), [true, true]);
}

/// 数えた後で見出しの番号が減っても、取り込みが残したブレスは、どの上限でも畳み込みに全部入る。
#[test]
fn the_fold_drops_no_brace_that_the_copy_kept() {
    let roots = Roots::new(&[("g/shell/c", &faces(&[1, 2, 3]))]);
    let reserved = rows_under("surface.append,c:1", 6)
        + &rows_under("surface60", 7)
        + &rows_under("surface,c:2", 4);
    let mixed = rows_under("surface80-81", 2)
        + &rows_under("surface.append,c:1-3", 2)
        + &rows_under("surface82", 3)
        + &rows_under("surface83,c:2", 2)
        + &rows_under("surface.append84,c:3,c:1", 1)
        + &rows_under("surface85", 1);
    for braces in [reserved, mixed] {
        let own = sakura("c/*,[c:*]") + &braces;
        for limit in 0..=24 {
            let copied = copy_up_to(&roots, mine(&own), limit);
            assert_eq!(dropped_by_the_fold(&copied.shell, limit), 0, "上限 {limit}");
        }
    }
}
