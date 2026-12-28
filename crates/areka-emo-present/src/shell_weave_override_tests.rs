//! 借りたサーフェスを置き換える・足す見出しの決定論テスト。

use areka_emo_atlas::{AnimationLimits, MemoryDecoder, SetId};
use areka_emo_compose::{
    BindSet, Composer, ElementKind, EmoWorld, PatternState, PlanItem, SurfaceMaster,
};
use areka_parsers::shell::LenderId;
use log_capture_kit::{LineFormat, capture_lines};

use super::super::tests::{Roots, faces, sakura};
use crate::shell_locator::LoadMode;
use crate::shell_target::test_support::insert_solid;
use crate::shell_target::{ShellTarget, load_shell_target_from};

#[path = "shell_weave_picture_tests.rs"]
mod picture_tests;
#[path = "shell_weave_override_writer_tests.rs"]
mod writer_tests;

struct Loaded {
    target: ShellTarget,
    world: EmoWorld,
    lines: Vec<String>,
}

fn load_as(roots: &Roots, place: &str, dec: &MemoryDecoder, mode: LoadMode) -> Loaded {
    let (mut target, lines) = capture_lines(LineFormat::LevelFields, || {
        roots.with_shell(place, |source| {
            load_shell_target_from(source, dec, mode).expect("読める")
        })
    });
    let world = target.take_world();
    Loaded {
        target,
        world,
        lines,
    }
}

fn load(roots: &Roots, dec: &MemoryDecoder) -> Loaded {
    let mode = LoadMode::Display(AnimationLimits::current());
    load_as(roots, "g/shell/me", dec, mode)
}

/// `g/shell/a` を相手、`me` を合成シェルとする根。
fn two(a: &str, me: &str) -> Roots {
    Roots::new(&[("g/shell/a", a), ("g/shell/me", me)])
}

const BOTH_SIDES: &str =
    "sakura.surface.alias\n{\na/*,[a:*]\n}\nkero.surface.alias\n{\na/*,[a:kero.*]\n}\n";

/// 相手 `k` 番目の `id` 番。
fn number(k: u32, id: u32) -> u32 {
    1_000_000_000 + k * 1_000_000 + id
}

fn surface(loaded: &Loaded, id: u32) -> &SurfaceMaster {
    loaded.world.surface(id).unwrap_or_else(|| panic!("{id}"))
}

/// element の（番号, 画像か番号, 借り口）。
fn elements(loaded: &Loaded, id: u32) -> Vec<(u32, &str, u32)> {
    let elements = surface(loaded, id).elements.iter();
    elements
        .map(|e| (e.layer, e.path.as_str(), e.path.lender().0))
        .collect()
}

fn animations(loaded: &Loaded, id: u32) -> Vec<u32> {
    let animations = surface(loaded, id).animations.iter();
    animations.map(|a| a.id).collect()
}

fn collisions(loaded: &Loaded, id: u32) -> Vec<&str> {
    let collisions = surface(loaded, id).collisions.iter();
    collisions.map(|c| c.name.as_str()).collect()
}

/// `warn!` と `error!` の行。
fn loud(loaded: &Loaded) -> Vec<&str> {
    let lines = loaded.lines.iter().map(String::as_str);
    lines
        .filter(|l| l.starts_with("level=WARN") || l.starts_with("level=ERROR"))
        .collect()
}

fn append(heading: &str, picture: &str) -> String {
    format!("{heading}\n{{\nelement5,overlay,{picture},0,0\n}}\n")
}

fn painted(roots: &Roots, rows: &[(&str, &[&str])]) -> MemoryDecoder {
    let mut dec = MemoryDecoder::new();
    for &(place, names) in rows {
        for name in names {
            insert_solid(&mut dec, &roots.dir(place), name, (4, 4), [1, 2, 3, 255]);
        }
    }
    dec
}

/// 新しい書式の宣言（書かないと、書式の食い違いの `warn!` が 1 行出る）。
const VERSION: &str = "descript\n{\nversion,1\n}\n";

const FACE: &str = "surface3\n{\nelement0,overlay,p3.png,0,0\nelement2,overlay,p9.png,0,0\n\
     collision0,0,0,1,1,相手\nanimation1.interval,always\nanimation1.pattern0,overlay,9,0,0,0\n\
     point.osuwaripos.x,3\n}\n\
     surface3\n{\nelement3,overlay,p9.png,0,0\n}\n\
     surface4\n{\nelement0,overlay,3,0,0\nanimation1.interval,always\n\
     animation1.pattern0,overlay,3,0,0,0\n}\n\
     surface9\n{\nelement0,overlay,p9.png,0,0\n}\n";

#[test]
fn a_replaced_surface_keeps_nothing_of_the_lender_wherever_it_is_used() {
    let me = VERSION.to_string()
        + &faces(&[0, 3])
        + BOTH_SIDES
        + "surface,a:3\n{\nelement0,overlay,mine.png,0,0\nelement1,overlay,3,0,0\n\
           collision7,0,0,2,2,自前\nanimation2.interval,always\n\
           animation2.pattern0,overlay,0,0,0,0\n}\n";
    let roots = two(FACE, &me);
    std::fs::write(roots.dir("g/shell/a/surface3.png"), "").unwrap();
    for place in ["g/shell/a", "g/shell/me"] {
        // 透過を宣言しないと、1 色の絵は左上の色を抜かれて計画に載らない。
        let descript = "charset,UTF-8\nseriko.use_self_alpha,1\n";
        std::fs::write(roots.dir(place).join("descript.txt"), descript).unwrap();
    }
    let dec = painted(
        &roots,
        &[
            ("g/shell/a", &["p3.png", "p9.png", "surface3.png"]),
            ("g/shell/me", &["p0.png", "p3.png", "mine.png"]),
        ],
    );
    let me = load(&roots, &dec);
    for k in [0, 1] {
        let id = number(k, 3);
        assert_eq!(elements(&me, id), [(0, "mine.png", 0), (1, "3", 0)]);
        assert_eq!(surface(&me, id).elements[1].kind, ElementKind::Surface(3));
        assert_eq!(collisions(&me, id), ["自前"]);
        assert_eq!(animations(&me, id), [2]);
        let pattern = &surface(&me, id).animations[0].patterns[0];
        assert_eq!(pattern.surface_id, 0, "中の番号は自前");
        assert_eq!(me.world.osuwari_point(id), None);
        assert_eq!(me.world.lenders().animation_lender(id, 2), LenderId(0));

        // 相手の 4 番は、置き換えた 3 番を element でもアニメーションでも使う。
        let user = surface(&me, number(k, 4));
        assert_eq!(user.elements[0].kind, ElementKind::Surface(id));
        assert_eq!(user.animations[0].patterns[0].surface_id, i64::from(id));
        let plan = Composer::new()
            .plan(
                &me.world,
                me.target.atlas(),
                number(k, 4),
                &BindSet::default(),
                &PatternState::default(),
            )
            .expect("計画を組める");
        let drawn: Vec<_> = (plan.items.iter())
            .filter_map(|item| match item {
                PlanItem::Image { element, .. } => Some(me.target.atlas().key(*element)),
                _ => None,
            })
            .map(|key| (key.set, key.rel_path.as_str()))
            .collect();
        assert!(drawn.contains(&(SetId(0), "mine.png")), "{drawn:?}");
        assert!(drawn.iter().all(|&(set, _)| set == SetId(0)), "{drawn:?}");
    }
    assert_eq!(elements(&me, 3), [(0, "p3.png", 0)], "自前の 3 番は別");
    assert_eq!(loud(&me), Vec::<&str>::new());

    let mode = LoadMode::Display(AnimationLimits::current());
    let alone = load_as(&roots, "g/shell/a", &dec, mode);
    assert_eq!(
        elements(&alone, 3),
        [(0, "p3.png", 0), (2, "p9.png", 0), (3, "p9.png", 0)]
    );
    assert_eq!(collisions(&alone, 3), ["相手"]);
}

#[test]
fn appended_lines_reach_every_copy_in_the_ranges_and_nothing_else() {
    let me = faces(&[1, 3])
        + BOTH_SIDES
        + &sakura("b/*,[b:*]")
        + &append(
            "surface.append1,a:0-9,b:3,G/A:!3,!3,b:!0-2,4294967295",
            "hat.png",
        )
        + "surface.append,a:3\n{\ncollision0,0,0,1,1,自前\nanimation8.interval,always\n\
           animation8.pattern0,overlay,1,0,0,0\npoint.osuwaripos.y,7\n}\n";
    let faced = faces(&[0, 3]) + &append("surface.append0-9", "own.png") + FACE;
    let roots = Roots::new(&[
        ("g/shell/a", &faced),
        ("g/shell/b", &faces(&[0, 1, 2, 3])),
        ("g/shell/me", &me),
    ]);
    let me = load(&roots, &MemoryDecoder::new());
    let has_hat = |id: u32| elements(&me, id).contains(&(5, "hat.png", 0));
    for k in [0, 1] {
        assert!(has_hat(number(k, 0)) && has_hat(number(k, 4)) && has_hat(number(k, 9)));
        let three = number(k, 3);
        assert!(!has_hat(three), "除外は綴りの違う同じ相手にも効く");
        assert_eq!(collisions(&me, three), ["相手", "自前"]);
        assert_eq!(animations(&me, three), [1, 8]);
        let pattern = &surface(&me, three).animations[1].patterns[0];
        assert_eq!(pattern.surface_id, 1, "中の番号は自前");
        let point = me.world.osuwari_point(three).unwrap();
        assert_eq!((point.x, point.y), (Some(3), Some(7)));
        let lenders = me.world.lenders();
        assert_eq!(lenders.animation_lender(three, 8), LenderId(0));
        assert_eq!(lenders.animation_lender(three, 1), LenderId(k + 1));
    }
    assert!(
        has_hat(1) && !has_hat(3),
        "自前の番号の除外は自前にだけ効く"
    );
    let of_b: Vec<bool> = (0..4).map(|id| has_hat(number(2, id))).collect();
    assert_eq!(of_b, [false, false, false, true], "除外は相手ごと");
}

#[test]
fn an_exclusion_of_own_numbers_does_not_reach_the_copies() {
    let me = faces(&[1, 2]) + BOTH_SIDES + &append("surface.append1-2,!2-4294967295,a:3", "h.png");
    let me = load(&two(FACE, &me), &MemoryDecoder::new());
    let hat = (5, "h.png", 0);
    let has = [1, 2, number(0, 3), number(1, 3)].map(|id| elements(&me, id).contains(&hat));
    assert_eq!(has, [true, false, true, true]);
}

#[test]
fn a_surface_that_is_only_a_picture_takes_overrides_like_an_own_one() {
    let me = BOTH_SIDES.to_string()
        + &append("surface.append,a:5", "add.png")
        + "surface.append,a:6\n{\nelement0,overlay,base.png,0,0\n}\n"
        + "surface,a:7\n{\nelement1,overlay,new.png,0,0\n}\n";
    let roots = two("", &me);
    for id in 5..=8 {
        std::fs::write(roots.dir(&format!("g/shell/a/surface{id}.png")), "").unwrap();
    }
    let me = load(&roots, &MemoryDecoder::new());
    for k in [0, 1] {
        let of = |id| elements(&me, number(k, id));
        assert_eq!(of(5), [(0, "surface5.png", k + 1), (5, "add.png", 0)]);
        assert_eq!(
            of(6),
            [(0, "base.png", 0)],
            "element0 が在れば画像は使わない"
        );
        assert_eq!(of(7), [(1, "new.png", 0)]);
        assert_eq!(of(8), [(0, "surface8.png", k + 1)]);
    }
}

#[test]
fn braces_for_one_surface_follow_the_written_order() {
    let me = BOTH_SIDES.to_string()
        + &append("surface.append,a:3", "before.png")
        + "surface.append,a:3\n{\nanimation5.interval,always\n}\n"
        + "surface,a:3\n{\nelement0,overlay,first.png,0,0\nanimation5.interval,always\n}\n"
        + "surface,a:3\n{\nelement1,overlay,second.png,0,0\n}\n"
        + &append("surface.append,a:3", "after.png");
    let me = load(&two(FACE, &me), &MemoryDecoder::new());
    let expected = [
        (0, "first.png", 0),
        (1, "second.png", 0),
        (5, "after.png", 0),
    ];
    assert_eq!(elements(&me, number(0, 3)), expected);
    assert_eq!(elements(&me, number(1, 3)), expected);
    let twice = |line: &&str| line.contains("animation番号の二重定義");
    assert_eq!(
        loud(&me).into_iter().find(twice),
        None,
        "消えた追記とは重ならない"
    );
}

#[test]
fn a_shell_borrowed_through_another_is_not_overridden() {
    let me = sakura("m/*,[m:*]\nx,[a:3]") + &append("surface.append,a:3", "hat.png");
    let shells = |me: &str| {
        Roots::new(&[
            ("g/shell/a", FACE),
            ("g/shell/m", &sakura("a/*,[a:*]")),
            ("g/shell/me", me),
        ])
    };
    let both = load(&shells(&me), &MemoryDecoder::new());
    let lenders = both.world.lenders();
    let threes: Vec<_> = (both.world.surface_ids())
        .filter(|&id| lenders.lent(id).is_some_and(|(_, n)| n == 3))
        .map(|id| (id, elements(&both, id).contains(&(5, "hat.png", 0))))
        .collect();
    assert_eq!(threes, [(number(1, 3), true), (number(2, 3), false)]);

    let me = sakura("m/*,[m:*]") + &append("surface.append,a:3,a:!4", "hat.png");
    let through = load(&shells(&me), &MemoryDecoder::new());
    let hats = through.world.surface_ids();
    let hats = hats.filter(|&id| elements(&through, id).contains(&(5, "hat.png", 0)));
    assert_eq!(hats.count(), 0);
    let refused: Vec<_> = (loud(&through).into_iter())
        .filter(|line| line.contains("shell_lender_line_refused"))
        .collect();
    assert_eq!(
        refused,
        [
            "level=WARN message=shell: 借りる書き方を断った event=\"shell_lender_line_refused\" \
          file=\"surfaces.txt\" heading=\"surface.append,a:3,a:!4\" text=\"a:3,a:!4\" \
          reason=\"見出しの相手を、見出しを書いたシェルが直に借りていない\""
        ]
    );
}

#[test]
fn an_override_that_hits_nothing_makes_no_surface_and_is_recorded() {
    let me = faces(&[0])
        + &sakura("x,[a:3]\ny,[gone:1]")
        + "surface,a:3,a:50-51\n{\nelement0,overlay,p0.png,0,0\n}\n"
        + &append("surface.append0,a:9,a:60", "p0.png")
        + &append("surface.append,!a:3,gone:3,me:0", "p0.png")
        + &append("surface.append,!a:4", "p0.png");
    let roots = two(FACE, &me);
    let dec = painted(
        &roots,
        &[
            ("g/shell/me", &["p0.png"]),
            ("g/shell/a", &["p3.png", "p9.png"]),
        ],
    );
    let me = load(&roots, &dec);
    let ids: Vec<u32> = me.world.surface_ids().collect();
    // 9 番を使うのは置き換えられた 3 番だけなので、もう誰も使わない。
    assert_eq!(ids, [0, number(0, 3)]);
    let root = roots.dir("").display().to_string().replace('\\', "\\\\");
    let root = root.trim_end_matches('\\');
    let got: Vec<String> = (loud(&me).into_iter())
        .map(|line| line.replace(root, "<root>").replace("\\\\", "/"))
        .collect();
    let missing = "level=WARN message=shell: 借りる相手に無い番号は上書きしない \
                   event=\"shell_lender_surface_missing\" name=\"a\" file=\"surfaces.txt\"";
    assert_eq!(
        got,
        [
            "level=WARN message=shell: 借りる相手が見つからない event=\"shell_lender_missing\" \
             name=\"gone\" searched=[\"<root>/g/shell\", \"<root>/shared\"] reason=\"no_shell\""
                .to_string(),
            format!("{missing} heading=\"surface,a:3,a:50-51\" surfaces={{50, 51}}"),
            format!("{missing} heading=\"surface.append0,a:9,a:60\" surfaces={{60}}"),
            "level=WARN message=shell: 見出しの相手が見つからない event=\"shell_lender_missing\" \
             name=\"!a\" file=\"surfaces.txt\" heading=\"surface.append,!a:3,gone:3,me:0\" \
             searched=[\"<root>/g/shell\", \"<root>/shared\"] reason=\"no_shell\""
                .to_string(),
            "level=WARN message=shell: 借りる書き方を断った event=\"shell_lender_line_refused\" \
             file=\"surfaces.txt\" heading=\"surface.append,!a:3,gone:3,me:0\" text=\"me:0\" \
             reason=\"相手の名前が借りる側のシェル自身を指す\""
                .to_string(),
        ],
        "{got:#?}"
    );

    let quiet = load_as(&roots, "g/shell/me", &dec, LoadMode::Measure);
    assert_eq!(quiet.lines, Vec::<String>::new());
    assert_eq!(quiet.world.surface_ids().collect::<Vec<_>>(), ids);
}

#[test]
fn an_existing_surface_nobody_borrows_is_left_out_at_debug() {
    let me = sakura("x,[a:9]") + &append("surface.append,a:0-9", "hat.png");
    let me = load(&two(FACE, &me), &MemoryDecoder::new());
    assert_eq!(me.world.surface_ids().collect::<Vec<_>>(), [number(0, 9)]);
    let unused: Vec<_> = (me.lines.iter())
        .filter(|line| line.contains("shell_lender_override_unused"))
        .collect();
    assert_eq!(unused.len(), 1, "{:#?}", me.lines);
    assert!(
        unused[0].starts_with("level=DEBUG") && unused[0].ends_with("surfaces={3, 4}"),
        "{unused:?}"
    );
}

#[test]
fn on_the_same_animation_number_the_lender_stays_with_one_warning() {
    let me = VERSION.to_string()
        + &faces(&[0])
        + BOTH_SIDES
        + "surface.append,a:3-4,a:9\n{\nanimation1.interval,always\n\
           animation1.pattern0,overlay,0,0,0,0\nanimation6.interval,bind\n\
           animation6.pattern0,overlay,0,0,0,0\n}\n";
    let roots = two(FACE, &me);
    std::fs::write(
        roots.dir("g/shell/a/descript.txt"),
        "charset,UTF-8\nsakura.bindgroup1.name,服,赤\nsakura.bindgroup6.name,服,青\n",
    )
    .unwrap();
    let dec = painted(
        &roots,
        &[
            ("g/shell/me", &["p0.png"]),
            ("g/shell/a", &["p3.png", "p9.png"]),
        ],
    );
    let me = load(&roots, &dec);
    let lenders = me.world.lenders();
    for k in [0, 1] {
        for id in [3, 4].map(|id| number(k, id)) {
            assert_eq!(animations(&me, id), [1, 6]);
            let kept = surface(&me, id).animations[0].patterns[0].surface_id;
            assert_eq!(
                lenders.lent(kept as u32).map(|(l, _)| l),
                Some(LenderId(k + 1))
            );
            assert_eq!(lenders.animation_lender(id, 1), LenderId(k + 1));
            assert_ne!(lenders.gate(id, 1), 1, "自前の着せ替えで点かない");
            assert_eq!(lenders.animation_lender(id, 6), LenderId(0));
            assert_eq!(
                (lenders.gate(id, 6), lenders.animation_of(id, 6)),
                (6, Some(6))
            );
        }
        let nine = number(k, 9);
        assert_eq!(lenders.animation_lender(nine, 1), LenderId(0));
        assert_eq!(animations(&me, nine), [1, 6]);
    }
    assert_eq!(
        loud(&me),
        [
            "level=WARN message=shell: animation番号の二重定義: 先に在る方を残し、後の行を捨てる \
             event=\"shell_lender_animation_duplicate\" name=\"a\" file=\"surfaces.txt\" \
             heading=\"surface.append,a:3-4,a:9\" surfaces={3, 4} animations={1}"
        ]
    );
}

/// 自前の `import` の行は、番号が相手と重なって捨てられる行も、割り当てた番号を直に書いた行も、
/// 相手のフォルダを開かない。
#[test]
fn own_import_rows_never_open_the_folder_of_the_lender() {
    let import = |heading: &str, id: u32, name: &str| {
        format!(
            "{heading}\n{{\nanimation{id}.interval,always\nanimation{id}.pattern0,import,{name},0,0,0\n}}\n"
        )
    };
    let me = BOTH_SIDES.to_string()
        + &import("surface.append,a:3", 7, "new.png")
        + &import("surface.append,a:3", 1, "clash.png")
        + &import("surface.append,a:3-4", 1, "../secret.png")
        + &import("surface.append1000000009", 1, "direct.png")
        + &import("surface.append1000000003", 1, "../direct.png")
        + &import("surface,a:9", 2, "replaced.png");
    let a = FACE.to_string() + &import("surface.append3", 20, "theirs.png");
    let roots = two(&a, &me);
    let names = [
        "new.png",
        "clash.png",
        "../secret.png",
        "direct.png",
        "../direct.png",
        "replaced.png",
    ];
    let all = |own: &[&'static str]| [own, &["theirs.png", "p3.png", "p9.png"]].concat();
    let dec = painted(
        &roots,
        &[("g/shell/me", &all(&names)), ("g/shell/a", &all(&names))],
    );
    let loaded = load(&roots, &dec);
    let atlas = loaded.target.atlas();
    for name in names {
        assert!(atlas.resolve(SetId(0), name).is_some(), "{name}");
        assert!(atlas.resolve(SetId(1), name).is_none(), "{name}");
    }
    assert!(atlas.resolve(SetId(1), "theirs.png").is_some());
    assert!(atlas.resolve(SetId(0), "theirs.png").is_none());
    let import_at = |id, animation| {
        let key = areka_emo_compose::ImportKey {
            surface: id,
            animation,
            position: 0,
        };
        loaded.world.import_table().row(key)
    };
    let own = |name| {
        let picture = atlas.resolve(SetId(0), name).unwrap();
        Some(areka_emo_compose::ImportUse::Sheet(picture.0))
    };
    assert_eq!(import_at(number(0, 3), 7), own("new.png"));
    assert_eq!(import_at(number(1, 3), 7), own("new.png"));
    assert_eq!(import_at(number(0, 9), 2), own("replaced.png"));
    let lenders = loaded.world.lenders();
    assert_eq!(lenders.animation_lender(number(0, 3), 1), LenderId(1));
}

#[test]
fn boxes_in_an_override_are_placed_on_the_copies() {
    let boxed = |heading: &str, x: u32| format!("{heading}\n{{\nelement1,balloon,b,{x},0\n}}\n");
    let me = "balloon.b\n{\nsize,20,10\n}\n".to_string()
        + BOTH_SIDES
        + &boxed("surface.append,a:9", 1)
        + &boxed("surface,a:3", 2)
        + &boxed("surface.append,a:3,a:4", 3)
        + &boxed("surface0", 4)
        + &boxed("surface.append0,a:0", 5);
    let roots = two(&(faces(&[0]) + FACE), &me);
    let dec = painted(&roots, &[("g/shell/a", &["p0.png", "p3.png", "p9.png"])]);
    let me = load(&roots, &dec);
    let placed = |id: u32| -> Vec<i64> {
        let placements = me.target.boxes().placements(id).iter();
        placements.map(|p| p.x).collect()
    };
    for k in [0, 1] {
        let at = [0, 3, 4, 9].map(|id| placed(number(k, id)));
        assert_eq!(at, [vec![5], vec![2], vec![3], vec![1]]);
    }
    assert_eq!(placed(0), [4]);
}

/// 上書きの中の `name` は、どの番号も指せないので断る。
#[test]
fn a_name_row_that_points_at_no_own_surface_is_refused() {
    let me = sakura("x,[a:3]") + "surface,a:3\n{\nname,困り顔\n}\nsurface5,a:9\n{\nname,自前\n}\n";
    let me = load(&two(FACE, &me), &MemoryDecoder::new());
    let refused: Vec<_> = (loud(&me).into_iter())
        .filter(|line| line.contains("shell_lender_line_refused"))
        .collect();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].contains("text=\"surface,a:3 name,困り顔\""),
        "{refused:?}"
    );
}

/// `c` を両側で借りて上書きする相手 `b` の `surfaces.txt`。
fn b_on_c() -> String {
    faces(&[1, 3])
        + "sakura.surface.alias\n{\nc/*,[c:*]\n}\nkero.surface.alias\n{\nc/*,[c:kero.*]\n}\n\
           surface.append1,c:3\n{\nelement5,overlay,hat.png,0,0\nelement6,overlay,1,0,0\n\
           collision8,0,0,1,1,帽子\nanimation1.interval,always\n\
           animation1.pattern0,import,clash.png,0,0,0\nanimation20.interval,bind\n\
           animation20.pattern0,overlay,3,0,0,0\nanimation21.interval,always\n\
           animation21.pattern0,import,film.png,0,0,0\npoint.osuwaripos.y,7\n}\n\
           surface.append,c:4\n{\nelement7,overlay,early.png,0,0\npoint.osuwaripos.x,1\n}\n\
           surface,c:4\n{\nelement0,overlay,new.png,0,0\nanimation22.interval,always\n\
           animation22.pattern0,overlay,1,0,0,0\n}\n\
           surface.append,c:4\n{\nelement1,overlay,hat.png,1,1\n}\n\
           surface,c:5\n{\nelement1,overlay,hat.png,1,1\n}\n\
           surface.append,c:8\n{\nelement1,overlay,hat.png,1,1\n}\n"
}

/// 着せ替えの表と絵をひと通り持つ根。
fn dressed(shells: &[(&str, &str)]) -> (Roots, MemoryDecoder) {
    let roots = Roots::new(shells);
    let mut rows: Vec<(&str, &[&str])> = Vec::new();
    for &(place, _) in shells {
        let descript = "charset,UTF-8\nseriko.use_self_alpha,1\n\
                        sakura.bindgroup20.name,帽子,赤\nkero.bindgroup20.name,帽子,赤\n";
        std::fs::write(roots.dir(place).join("descript.txt"), descript).unwrap();
        rows.push((
            place,
            &[
                "p0.png",
                "p1.png",
                "p3.png",
                "p5.png",
                "p9.png",
                "hat.png",
                "early.png",
                "new.png",
                "surface4.png",
                "surface5.png",
                "surface8.png",
                "clash.png",
                "film.png",
                "mine.png",
            ],
        ));
    }
    let dec = painted(&roots, &rows);
    (roots, dec)
}

/// サーフェスのフォルダと、そのフォルダでの番号。`place` は読んだシェル。
fn origin(loaded: &Loaded, place: &str, id: u32) -> (String, u32) {
    let lenders = loaded.world.lenders();
    match lenders.lent(id) {
        Some((lender, n)) => (folder_of(loaded, place, lender), n),
        None => (place.to_string(), id),
    }
}

fn folder_of(loaded: &Loaded, place: &str, lender: LenderId) -> String {
    let facts = loaded.world.lenders().facts(lender);
    facts.map_or(place.to_string(), |facts| {
        let folder = facts.key.lender.0.rsplit('/').next();
        folder.expect("フォルダ").to_string()
    })
}

fn picture_of(loaded: &Loaded, place: &str, picture: areka_emo_atlas::ElementId) -> String {
    let key = loaded.target.atlas().key(picture);
    let lenders = loaded.world.lenders();
    let mut all = (1..)
        .map(LenderId)
        .take_while(|&k| lenders.facts(k).is_some());
    let lender = all.find(|&k| lenders.facts(k).unwrap().set == key.set);
    let folder = folder_of(loaded, place, lender.unwrap_or_default());
    format!("{folder}:{}:{:?}", key.rel_path, key.kind)
}

/// サーフェス 1 つの定義と描く絵。番号は書いたフォルダでの番号に直すので、読んだシェルによらず比べられる。
fn portrait(loaded: &Loaded, place: &str, id: u32) -> Vec<String> {
    let lenders = loaded.world.lenders();
    let master = surface(loaded, id);
    let mut out = Vec::new();
    for e in &master.elements {
        let path = match e.kind {
            ElementKind::Surface(child) => format!("{:?}", origin(loaded, place, child)),
            _ => folder_of(loaded, place, e.path.lender()) + ":" + e.path.as_str(),
        };
        out.push(format!("element{} {path} {:?}", e.layer, e.transform));
    }
    out.push(format!("{:?}", master.collisions));
    out.push(format!("{:?}", loaded.world.osuwari_point(id)));
    for a in &master.animations {
        let writer = folder_of(loaded, place, lenders.animation_lender(id, a.id));
        out.push(format!("animation{} {writer} {:?}", a.id, a.interval));
        for (position, p) in a.patterns.iter().enumerate() {
            let target = match p.method.as_str() {
                "import" => {
                    let key = areka_emo_compose::ImportKey {
                        surface: id,
                        animation: a.id,
                        position,
                    };
                    match loaded.world.import_table().row(key) {
                        Some(areka_emo_compose::ImportUse::Sheet(picture)) => {
                            picture_of(loaded, place, areka_emo_atlas::ElementId(picture))
                        }
                        other => format!("{other:?}"),
                    }
                }
                _ => format!("{:?}", origin(loaded, place, p.surface_id as u32)),
            };
            out.push(format!("  {:?} {target}", p.method));
        }
    }
    for dress in [None, Some(20)] {
        let gates = dress.map(|dress| lenders.gate(id, dress));
        let binds = BindSet::from_ids(gates);
        let state = PatternState::default();
        let plan = Composer::new()
            .plan(&loaded.world, loaded.target.atlas(), id, &binds, &state)
            .expect("計画を組める");
        for item in &plan.items {
            out.push(match item {
                PlanItem::Image {
                    element, transform, ..
                } => format!(
                    "{dress:?} {} {transform:?}",
                    picture_of(loaded, place, *element)
                ),
                other => format!("{dress:?} {other:?}"),
            });
        }
    }
    out
}

/// サーフェスの割り当てた番号。借りる側と相手を（フォルダ, 側）で指す。
fn at(loaded: &Loaded, borrower: (&str, u32), lender: (&str, u32), id: u32) -> u32 {
    let lenders = loaded.world.lenders();
    let is = |(folder, side): &(String, u32), (name, wanted): (&str, u32)| {
        folder.ends_with(&format!("/{name}")) && *side == wanted
    };
    let found: Vec<u32> = (loaded.world.surface_ids())
        .filter(|&number| {
            lenders.lent(number).is_some_and(|(k, n)| {
                let key = &lenders.facts(k).unwrap().key;
                n == id && is(&key.borrower, borrower) && is(&key.lender, lender)
            })
        })
        .collect();
    assert_eq!(found.len(), 1, "{borrower:?} {lender:?} {id}");
    found[0]
}

fn load_place(roots: &Roots, place: &str, dec: &MemoryDecoder) -> Loaded {
    let mode = LoadMode::Display(AnimationLimits::current());
    load_as(roots, place, dec, mode)
}

#[test]
fn what_a_lender_overrides_looks_the_same_as_when_the_lender_is_used_alone() {
    let me = VERSION.to_string() + &faces(&[0, 1, 3]) + &sakura("b/*,[b:*]\nc/*,[c:*]");
    let (roots, dec) = dressed(&[
        ("g/shell/c", FACE),
        ("g/shell/b", &b_on_c()),
        ("g/shell/me", &me),
    ]);
    // 絵だけの 8 番と、置き換えると使わなくなる 4・5 番の絵。
    for file in ["surface4.png", "surface5.png", "surface8.png"] {
        std::fs::write(roots.dir("g/shell/c").join(file), "").unwrap();
    }
    let me = load(&roots, &dec);
    let alone = load_place(&roots, "g/shell/b", &dec);
    let c_alone = load_place(&roots, "g/shell/c", &dec);
    for id in [3, 4, 5, 8, 9] {
        let through = at(&me, ("b", 0), ("c", 0), id);
        let expected = portrait(&alone, "b", at(&alone, ("b", 0), ("c", 0), id));
        assert_eq!(portrait(&me, "me", through), expected, "c:{id}");
    }
    for id in [3, 4, 5, 8, 9] {
        // 合成シェルが直に借りた `c` には当たらない。
        let direct = at(&me, ("me", 0), ("c", 0), id);
        assert_eq!(portrait(&me, "me", direct), portrait(&c_alone, "c", id));
    }

    let through = at(&me, ("b", 0), ("c", 0), 3);
    let written = portrait(&me, "me", through);
    for words in [
        "element5 b:hat.png",
        "element6 (\"b\", 1)",
        "animation1 c ",
        "animation20 b ",
        "b:film.png",
        "Some(20) b:p3.png",
    ] {
        assert!(
            written.iter().any(|l| l.contains(words)),
            "{words}: {written:#?}"
        );
    }
    assert_eq!(animations(&me, through), [1, 20, 21]);
    let replaced = elements(&me, at(&me, ("b", 0), ("c", 0), 4));
    let replaced: Vec<_> = replaced
        .iter()
        .map(|&(layer, path, _)| (layer, path))
        .collect();
    assert_eq!(replaced, [(0, "new.png"), (1, "hat.png")]);
    let five = elements(&me, at(&me, ("b", 0), ("c", 0), 5));
    let five: Vec<u32> = five.iter().map(|row| row.0).collect();
    assert_eq!(five, [1], "置き換えた相手の絵は残らない");
    let atlas = me.target.atlas();
    let baked = |name: &str| {
        let sets = (0..4)
            .map(SetId)
            .filter(|&set| atlas.resolve(set, name).is_some());
        sets.map(|set| set.0).collect::<Vec<_>>()
    };
    // 相手の番号と重なって捨てられる行も、書いた `b` のフォルダから焼く。
    assert_eq!(baked("clash.png"), [1], "b の組");
    assert_eq!(baked("film.png"), [1]);
    assert_eq!(loud(&me), Vec::<&str>::new(), "相手の作者の問題は騒がない");
}

#[test]
fn the_composite_overrides_a_lender_that_overrides_another() {
    let own = "surface.append,b:3\n{\nelement8,overlay,mine.png,0,0\n}\n\
               surface.append,c:3\n{\nelement9,overlay,mine.png,0,0\n}\n";
    let me = VERSION.to_string() + &faces(&[0]) + &sakura("b/*,[b:*]\nc/*,[c:*]") + own;
    // `b` の 3 番も、`c` に足した行から使われる。
    let (roots, dec) = dressed(&[
        ("g/shell/c", FACE),
        ("g/shell/b", &b_on_c()),
        ("g/shell/me", &me),
    ]);
    let me = load(&roots, &dec);
    let layers = |id| -> Vec<(u32, String)> {
        let rows = elements(&me, id).into_iter();
        rows.map(|(layer, path, k)| {
            let folder = folder_of(&me, "me", LenderId(k));
            (layer, format!("{folder}:{path}"))
        })
        .collect()
    };
    let b3 = at(&me, ("me", 0), ("b", 0), 3);
    assert_eq!(
        layers(b3),
        [(0, "b:p3.png".to_string()), (8, "me:mine.png".to_string())]
    );
    let through = at(&me, ("b", 0), ("c", 0), 3);
    let numbers: Vec<u32> = layers(through).iter().map(|row| row.0).collect();
    assert_eq!(numbers, [0, 2, 3, 5, 6], "合成シェルの c:3 は届かない");
    let direct = at(&me, ("me", 0), ("c", 0), 3);
    let numbers: Vec<u32> = layers(direct).iter().map(|row| row.0).collect();
    assert_eq!(numbers, [0, 2, 3, 9], "b の c:3 は届かない");
    // `b` が `c` に足した行は `b` の写しの外なので、合成シェルが上書きした 3 番でなく `b` のままの 3 番を描く。
    let worn = portrait(&me, "me", through);
    let draws = |picture: &str| worn.iter().any(|l| l.contains(picture));
    assert!(
        draws("Some(20) b:p3.png") && !draws("me:mine.png"),
        "{worn:#?}"
    );
    assert_eq!(loud(&me), Vec::<&str>::new());
}

/// 互いに借りて上書きし合う 2 つと、合成シェルを借り返す相手。
#[test]
fn shells_that_override_each_other_end_and_keep_to_their_own_copies() {
    let side = |to: &str, name: &str| {
        faces(&[3])
            + &sakura(&format!("n/*,[{to}:*]"))
            + &append(&format!("surface.append,{to}:3"), name)
    };
    let me = VERSION.to_string()
        + &faces(&[3])
        + &sakura("a/*,[a:*]")
        + &append("surface.append,a:3", "mine.png");
    let shells = |b: &str| {
        dressed(&[
            ("g/shell/a", &side("b", "hat.png")),
            ("g/shell/b", b),
            ("g/shell/me", &me),
        ])
    };
    let (roots, dec) = shells(&side("a", "new.png"));
    let looped = load(&roots, &dec);
    let top = |loaded: &Loaded, id: u32| {
        let rows: Vec<String> = (elements(loaded, id).into_iter())
            .filter(|row| row.0 == 5)
            .map(|(_, path, k)| folder_of(loaded, "me", LenderId(k)) + ":" + path)
            .collect();
        rows
    };
    let of = |borrower, lender| top(&looped, at(&looped, (borrower, 0), (lender, 0), 3));
    assert_eq!(of("me", "a"), ["me:mine.png"]);
    assert_eq!(of("a", "b"), ["a:hat.png"]);
    assert_eq!(of("b", "a"), ["b:new.png"]);

    // 借り返された合成シェルの上書きは、直に借りた写しに 1 度だけ当たる。
    let (roots, dec) = shells(&side("me", "new.png"));
    let back = load(&roots, &dec);
    let of = |borrower, lender| top(&back, at(&back, (borrower, 0), (lender, 0), 3));
    assert_eq!(of("me", "a"), ["me:mine.png"]);
    assert_eq!(of("b", "me"), ["b:new.png"]);
}

/// 相手の上書きの誤りは相手の作者の問題なので `debug!` に留め、絵は単体と同じく描かない。
#[test]
fn mistakes_in_the_overrides_of_a_lender_stay_at_debug() {
    let b = faces(&[1])
        + &sakura("c/*,[c:*]")
        + "surface.append,c:3,c:77,gone:1,d:1,b:1\n{\nelement5,overlay,888,0,0\n\
           animation1.interval,always\nanimation1.pattern0,overlay,777,0,0,0\n\
           animation20.interval,always\nanimation20.pattern0,overlay,777,0,0,0\n}\n";
    let me = VERSION.to_string() + &faces(&[0]) + &sakura("b/*,[b:*]");
    let (roots, dec) = dressed(&[
        ("g/shell/c", FACE),
        ("g/shell/d", ""),
        ("g/shell/b", &b),
        ("g/shell/me", &me),
    ]);
    let me = load(&roots, &dec);
    assert_eq!(loud(&me), Vec::<&str>::new());
    let has = |words: &[&str]| {
        let mut lines = me.lines.iter();
        lines.any(|l| l.starts_with("level=DEBUG") && words.iter().all(|w| l.contains(w)))
    };
    let heading = "heading=\"surface.append,c:3,c:77,gone:1,d:1,b:1\"";
    for words in [
        &["shell_lender_surface_missing", heading, "77", r"shell\b "][..],
        &[
            "shell_lender_missing",
            heading,
            "name=\"gone\"",
            r"shell\b ",
        ],
        &[
            "shell_lender_line_refused",
            heading,
            "name=\"d\"",
            r"shell\b ",
        ],
        &[
            "shell_lender_line_refused",
            heading,
            "name=\"b\"",
            r"shell\b ",
        ],
        &[
            "コマの相手の面が",
            "name=\"c\" surface_id=3 animation_id=20",
        ],
        &["指したサーフェスが無い", "name=\"c\" surface=3 element=5"],
    ] {
        assert!(has(words), "{words:?}\n{}", me.lines.join("\n"));
    }
    let quiet = load_as(&roots, "g/shell/me", &dec, LoadMode::Measure);
    assert_eq!(quiet.lines, Vec::<String>::new());
}

/// 上書きの中の誤りは合成シェルの作者のものなので、書いた見出しの読みで（`a` の 3 番として）1 度騒ぐ。
#[test]
fn mistakes_the_author_wrote_in_an_override_are_warnings_in_the_written_numbers() {
    let me = VERSION.to_string()
        + &faces(&[0])
        + "balloon.b\n{\nsize,20,10\n}\n"
        + BOTH_SIDES
        + "surface.append,a:3\n{\nelement5,overlay,888,0,0\nelement6,balloon,none,0,0\n\
           element7,balloon,b,0,0\n\
           animation20.interval,always\nanimation20.pattern0,overlay,777,0,0,0\n\
           animation21.interval,always\nanimation21.pattern0,auto,0,0,0,0\n\
           animation22.interval,always\nanimation22.pattern0,overlay,1000000003,0,0,0\n}\n";
    let (roots, dec) = dressed(&[("g/shell/a", FACE), ("g/shell/me", &me)]);
    let me = load(&roots, &dec);
    let target = "level=WARN message=shell: ";
    let expected = [
        "コマの相手の面が宣言も画像も無い（描かずに続行） shell=\"a\" surface_id=3 animation_id=20 target=777",
        "element定義が指したサーフェスが無いので置かない shell=\"a\" surface=3 element=5 target=\"888\"",
        "pattern の参照が循環するので、先祖へ戻る参照を置かない shell=\"a\" surface_id=3 animation_id=22 pattern=0 target=1000000003",
        "areka が描けない描画メソッドの pattern を描かない shell=\"a\" surface_id=3 animation_id=21 pattern=0 method=\"auto\"",
        "名前の balloon.*ブレスが無い箱の element定義を読み捨てた shell=\"a\" surface=3 element=6 name=\"none\"",
        "子として置かれたサーフェスの箱は親の中に置かない shell=\"a\" child_shell=\"a\" parent=4 child=3 name=\"b\"",
    ];
    let mut expected: Vec<String> = expected.iter().map(|l| format!("{target}{l}")).collect();
    let mut got: Vec<String> = loud(&me).into_iter().map(str::to_string).collect();
    expected.sort();
    got.sort();
    assert_eq!(got, expected, "{got:#?}");
    let twice = me.lines.iter().filter(|l| {
        l.starts_with("level=DEBUG") && (l.contains("コマの相手の面が") || l.contains("置かない"))
    });
    assert_eq!(twice.count(), 0, "同じ誤りを相手の崩れとして重ねて書かない");
}

#[test]
fn a_clip_outside_the_picture_in_an_override_is_one_warning() {
    let me = VERSION.to_string()
        + &faces(&[0])
        + BOTH_SIDES
        + "surface.append,a:3\n{\nelement5,overlay,mine.png,0,0,--clipping,50,50,60,60\n}\n";
    let (roots, dec) = dressed(&[("g/shell/a", FACE), ("g/shell/me", &me)]);
    let me = load(&roots, &dec);
    let clip: Vec<&String> = (me.lines.iter())
        .filter(|line| line.contains("画像と重ならない"))
        .collect();
    assert_eq!(clip.len(), 1, "{clip:#?}");
    assert!(clip[0].starts_with("level=WARN") && clip[0].contains("element=5"));
}

/// 番号のブレスより前の追記は当たらないので、そこのアニメーションとは番号が重ならない。
#[test]
fn an_append_the_lender_wrote_too_early_does_not_keep_the_number() {
    let six = "\n{\nanimation6.interval,always\nanimation6.pattern0,overlay,1,0,0,0\n}\n";
    let c = format!("surface.append3{six}") + FACE;
    let b = faces(&[1]) + &sakura("c/*,[c:*]") + "surface.append,c:3" + six;
    let me = VERSION.to_string()
        + &faces(&[1])
        + &sakura("b/*,[b:*]\nc/*,[c:*]")
        + "surface.append,c:3"
        + six;
    let (roots, dec) = dressed(&[("g/shell/c", &c), ("g/shell/b", &b), ("g/shell/me", &me)]);
    let me = load(&roots, &dec);
    for (borrower, writer) in [("me", "me"), ("b", "b")] {
        let id = at(&me, (borrower, 0), ("c", 0), 3);
        let lender = me.world.lenders().animation_lender(id, 6);
        assert_eq!(animations(&me, id), [1, 6]);
        assert_eq!(folder_of(&me, "me", lender), writer);
    }
    assert_eq!(loud(&me), Vec::<&str>::new());
}
