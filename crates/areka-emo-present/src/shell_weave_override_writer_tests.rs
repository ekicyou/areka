//! 相手が書いた上書きの持ち主と、置き換えたサーフェスの絵の決定論テスト。

use super::*;

const HAT_ON: &str = "sakura.bindgroup7.name,帽子,赤\nsakura.bindgroup7.default,1\n";
const HAT_OFF: &str = "sakura.bindgroup7.name,帽子,赤\n";

/// `c` の 3 番に、自分の 3 番と着せ替え 20 を足す相手 `b`。使わない 5 番も持つ。
fn b_with_hat() -> String {
    faces(&[1, 5])
        + "surface3\n{\nelement0,overlay,p3.png,0,0\nelement1,overlay,1,0,0\n}\n"
        + &sakura("c/*,[c:*]")
        + "surface.append,c:3\n{\nelement6,overlay,3,0,0\nanimation20.interval,bind\n\
           animation20.pattern0,overlay,3,0,0,0\n}\n"
}

/// `b` をまとめて借りる `m1`（帽子を初めから着せる）と `m2`（着せない）と、合成シェル `me`。
fn through(me: &str) -> (Roots, MemoryDecoder) {
    let m = VERSION.to_string() + &faces(&[0]) + &sakura("b/*,[b:*]");
    let (roots, dec) = dressed(&[
        ("g/shell/c", FACE),
        ("g/shell/b", &b_with_hat()),
        ("g/shell/m1", &m),
        ("g/shell/m2", &m),
        ("g/shell/me", me),
    ]);
    for (place, hat) in [("m1", HAT_ON), ("m2", HAT_OFF)] {
        let descript = format!("charset,UTF-8\nseriko.use_self_alpha,1\n{hat}");
        let dir = roots.dir("g/shell").join(place);
        std::fs::write(dir.join("descript.txt"), descript).unwrap();
    }
    (roots, dec)
}

/// `b` が `c` の 3 番に足した着せ替えの、持ち主の（借りる側, 相手, 直に借りたか, 初めから着る番号）。
fn hat_owner(loaded: &Loaded) -> ((String, u32), (String, u32), bool, Vec<u32>) {
    let id = at(loaded, ("b", 0), ("c", 0), 3);
    let lenders = loaded.world.lenders();
    let owner = lenders.facts(lenders.animation_lender(id, 20)).unwrap();
    let key = owner.key.clone();
    let on = owner.binds.default_on.clone();
    (key.borrower, key.lender, owner.direct, on)
}

#[test]
fn what_a_lender_wrote_on_another_does_not_depend_on_who_else_borrows_it() {
    let hats = "surface.append,b:3\n{\nelement8,overlay,mine.png,0,0\n}\n";
    for rows in [
        "m1/*,[m1:*]",
        "m1/*,[m1:*]\nb/*,[b:*]",
        "b/*,[b:*]\nm1/*,[m1:*]",
        "m2/*,[m2:*]\nm1/*,[m1:*]",
        "m1/*,[m1:*]\nm2/*,[m2:*]",
        "x,[b:3]\nm1/*,[m1:*]\nb/*,[b:*]",
    ] {
        for own in ["", hats] {
            let own = if rows.contains("[b:") { own } else { "" };
            let me = VERSION.to_string() + &faces(&[0]) + &sakura(rows) + own;
            let (roots, dec) = through(&me);
            let me = load(&roots, &dec);
            let id = at(&me, ("b", 0), ("c", 0), 3);
            let got = (portrait(&me, "me", id), hat_owner(&me));
            for m in ["m1", "m2"] {
                let alone = load_place(&roots, &format!("g/shell/{m}"), &dec);
                let id = at(&alone, ("b", 0), ("c", 0), 3);
                let expected = (portrait(&alone, m, id), hat_owner(&alone));
                assert_eq!(got, expected, "{rows}\n{own}{m}");
            }
            let (borrower, lender, direct, _) = got.1;
            assert_eq!((borrower, direct), (lender, false), "{rows}");
            assert_eq!(loud(&me), Vec::<&str>::new());
        }
    }
}

/// 同じ名前を 2 つの番号に書いた相手でも、既定は相手の `descript.txt` のとおり。
#[test]
fn the_owner_of_the_rows_keeps_the_dress_table_of_its_shell_as_written() {
    let me = VERSION.to_string() + &faces(&[0]) + &sakura("b/*,[b:*]");
    let (roots, dec) = through(&me);
    let twice = "charset,UTF-8\nsakura.bindgroup20.name,帽子,赤\nsakura.bindgroup20.default,1\n\
                 sakura.bindgroup21.name,帽子,赤\n";
    std::fs::write(roots.dir("g/shell/b/descript.txt"), twice).unwrap();
    assert_eq!(hat_owner(&load(&roots, &dec)).3, [20]);
}

/// `borrower` が `lender` から取り込んだ番号。
fn taken(loaded: &Loaded, borrower: &str, lender: &str) -> Vec<u32> {
    let lenders = loaded.world.lenders();
    let ends = |(folder, _): &(String, u32), name: &str| folder.ends_with(&format!("/{name}"));
    let rows = loaded.world.surface_ids().filter_map(|id| lenders.lent(id));
    rows.filter(|&(k, _)| {
        let key = &lenders.facts(k).unwrap().key;
        ends(&key.borrower, borrower) && ends(&key.lender, lender)
    })
    .map(|(_, n)| n)
    .collect()
}

#[test]
fn the_owner_of_the_rows_holds_only_the_surfaces_they_use() {
    let me = VERSION.to_string() + &faces(&[0]) + &sakura("b/*,[b:*]");
    let (roots, dec) = through(&me);
    assert_eq!(taken(&load(&roots, &dec), "b", "b"), [1, 3]);

    let plain = faces(&[1, 3]) + &sakura("c/*,[c:*]") + &append("surface.append,c:77", "hat.png");
    let (roots, dec) = dressed(&[
        ("g/shell/c", FACE),
        ("g/shell/b", &plain),
        ("g/shell/me", &me),
    ]);
    let me = load(&roots, &dec);
    let lenders = me.world.lenders();
    assert!(lenders.facts(LenderId(2)).is_some() && lenders.facts(LenderId(3)).is_none());
}

/// 互いに借りて自分の番号を足し合う 2 つは、どちらから借りても単体と同じに見える。
#[test]
fn shells_that_write_their_own_numbers_on_each_other_look_like_themselves() {
    let side = |to: &str, name: &str| {
        VERSION.to_string()
            + &format!("surface3\n{{\nelement0,overlay,{name},0,0\n}}\n")
            + &sakura(&format!("n/*,[{to}:*]"))
            + &format!(
                "surface.append,{to}:3\n{{\nelement6,overlay,3,0,0\nanimation20.interval,bind\n\
                 animation20.pattern0,overlay,3,0,0,0\n}}\n"
            )
    };
    for rows in ["a/*,[a:*]", "a/*,[a:*]\nb/*,[b:*]", "b/*,[b:*]\na/*,[a:*]"] {
        let me = VERSION.to_string() + &faces(&[0]) + &sakura(rows);
        let (roots, dec) = dressed(&[
            ("g/shell/a", &side("b", "hat.png")),
            ("g/shell/b", &side("a", "new.png")),
            ("g/shell/me", &me),
        ]);
        let me = load(&roots, &dec);
        for (one, other) in [("a", "b"), ("b", "a")] {
            let alone = load_place(&roots, &format!("g/shell/{one}"), &dec);
            let id = at(&alone, (one, 0), (other, 0), 3);
            let expected = portrait(&alone, one, id);
            let id = at(&me, (one, 0), (other, 0), 3);
            assert_eq!(portrait(&me, "me", id), expected, "{rows}: {one}");
        }
        let lenders = me.world.lenders();
        let keys = (1..).map_while(|k| Some(&lenders.facts(LenderId(k))?.key));
        let keys: Vec<_> = keys.collect();
        let mut unique = keys.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), keys.len(), "同じ鍵の借り口は無い: {keys:?}");
    }
}

fn is_baked(loaded: &Loaded, name: &str) -> bool {
    let atlas = loaded.target.atlas();
    (0..4).any(|set| atlas.resolve(SetId(set), name).is_some())
}

#[test]
fn a_picture_only_the_replaced_lines_used_is_not_read() {
    let replace = "surface,a:3\n{\nelement0,overlay,p0.png,0,0\n}\n";
    // （借りる行, 置き換えの見出し, 取り込む番号, 9 番の絵を読むか）
    let table: [(&str, &str, &[u32], bool); 5] = [
        ("x,[a:3]", "", &[3, 9], true),
        ("x,[a:3]", replace, &[3], false),
        ("x,[a:4]", replace, &[3, 4], false),
        ("x,[a:3]\ny,[a:9]", replace, &[3, 9], true),
        ("x/*,[a:*]", replace, &[3, 4, 9], true),
    ];
    for (rows, own, ids, nine) in table {
        let me = VERSION.to_string() + &faces(&[0]) + &sakura(rows) + own;
        let (roots, dec) = dressed(&[("g/shell/a", FACE), ("g/shell/me", &me)]);
        let me = load(&roots, &dec);
        let expected: Vec<u32> = ids.iter().map(|&id| number(0, id)).collect();
        let expected = [&[0], &expected[..]].concat();
        assert_eq!(
            me.world.surface_ids().collect::<Vec<_>>(),
            expected,
            "{rows}"
        );
        assert_eq!(is_baked(&me, "p9.png"), nine, "{rows}\n{own}");
        assert_eq!(loud(&me), Vec::<&str>::new());
    }

    // 相手が書いた置き換えも同じ。
    let b = faces(&[1]) + &sakura("x,[c:3]") + "surface,c:3\n{\nelement0,overlay,p1.png,0,0\n}\n";
    let me = VERSION.to_string() + &faces(&[0]) + &sakura("b/*,[b:*]");
    let (roots, dec) = dressed(&[("g/shell/c", FACE), ("g/shell/b", &b), ("g/shell/me", &me)]);
    let me = load(&roots, &dec);
    assert_eq!(taken(&me, "b", "c"), [3]);
    assert!(!is_baked(&me, "p9.png"));
}

/// 置き換える前の番号はまだ無いので、前に書いた追記は当たらない。自前のサーフェスと同じに騒ぐ。
#[test]
fn an_append_before_the_replacement_is_one_warning_in_the_written_numbers() {
    let me = VERSION.to_string()
        + &faces(&[0])
        + BOTH_SIDES
        + &append("surface.append,a:3-4", "hat.png")
        + "surface,a:3\n{\nelement0,overlay,p0.png,0,0\n}\n"
        + &append("surface.append,a:3", "hat.png");
    let (roots, dec) = dressed(&[("g/shell/a", FACE), ("g/shell/me", &me)]);
    let me = load(&roots, &dec);
    assert_eq!(
        loud(&me),
        [
            "level=WARN message=shell: surface で置き換える前に書いた surface.append は当てない \
             event=\"shell_lender_append_early\" name=\"a\" file=\"surfaces.txt\" \
             heading=\"surface.append,a:3-4\" surfaces={3}"
        ]
    );
}

/// 相手が見出しの相手を別の側でだけ借りているときも、当てない理由は正しい。
#[test]
fn a_heading_whose_shell_is_borrowed_on_another_side_gives_a_true_reason() {
    let b = faces(&[1])
        + "kero.surface.alias\n{\nc/*,[c:*]\n}\n"
        + &append("surface.append,c:3", "hat.png");
    let me = VERSION.to_string() + &faces(&[0]) + &sakura("b/*,[b:*]");
    let (roots, dec) = dressed(&[("g/shell/c", FACE), ("g/shell/b", &b), ("g/shell/me", &me)]);
    let me = load(&roots, &dec);
    let refused: Vec<_> = (me.lines.iter())
        .filter(|line| line.contains("shell_lender_line_refused"))
        .collect();
    assert_eq!(refused.len(), 1, "{refused:#?}");
    assert!(
        refused[0]
            .contains("見出しの相手を、見出しを書いたシェルが、取り込んだ側で直に借りていない"),
        "{refused:?}"
    );
}
