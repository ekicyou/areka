//! 借り口の表と鍵の表を組む段の決定論テスト。

use std::collections::BTreeSet;
use std::path::Path;

use areka_emo_atlas::UseSelfAlpha;
use areka_emo_compose::{EmoWorld, KeyAnswer};
use areka_parsers::package::BindGroupDefaults;
use areka_parsers::shell::{SortOrder, parse_all};

use super::super::copy::{OwnShell, copy_borrowed};
use super::super::read::read_shell;
use super::super::tests::{Roots, faces, sakura};
use super::super::{SetDir, Woven, weave};
use super::*;
use crate::load_records::LoadRecords;
use crate::shell_target::alias_file::merge_shell_alias_file;

/// 合成シェルの `surfaces.txt` が `text` のときの取り込み（フォルダの `alias.txt` も混ぜる）。
fn woven(roots: &Roots, text: &str) -> Woven {
    let mut parsed = parse_all(text);
    let shell = merge_shell_alias_file(
        &roots.dir("g/shell/me"),
        parsed.shell,
        &mut parsed.lent,
        LoadRecords::Emit,
    );
    let own = OwnShell {
        shell,
        lent: &parsed.lent,
        images: &BTreeMap::new(),
        binds: &BindGroupDefaults::new(),
    };
    roots.with_source(|source| weave(source, own, UseSelfAlpha::Full, LoadRecords::Emit))
}

/// `\s[key]` の答え。どこにも無い数字は、その数字のまま返る。
fn shown(woven: &Woven, scope: u32, key: &str) -> Option<u32> {
    answer(&world(woven), scope, key)
}

fn world(woven: &Woven) -> EmoWorld {
    let mut world = EmoWorld::build_with_images_quiet(&woven.shell, &BTreeMap::new());
    world.set_lenders(woven.lenders.clone(), woven.keys.clone());
    world
}

fn answer(world: &EmoWorld, scope: u32, key: &str) -> Option<u32> {
    match world.alias_snapshot().resolve(Some(scope), key) {
        KeyAnswer::Surface(id) => Some(id),
        _ => None,
    }
}

/// `k` 番目（0 から）の借り口の `n` 番に割り当てる番号。
fn at(k: u32, n: u32) -> Option<u32> {
    Some(1_000_000_000 + k * 1_000_000 + n)
}

fn write(roots: &Roots, file: &str, text: &str) {
    std::fs::write(roots.dir(file), format!("charset,UTF-8\n{text}")).unwrap();
}

fn kero(rows: &str) -> String {
    format!("kero.surface.alias\n{{\n{rows}\n}}\n")
}

#[test]
fn the_rest_of_a_bulk_key_is_looked_up_as_the_lender_shows_it_alone() {
    let a = faces(&[1, 2, 3])
        + "surface3\n{\nname,なまえ\nname,照れ\n}\n"
        + &sakura("照れ,[1]\n照れ,[88,2,1]\n怒り,[88]\n2,[3]\n喜び,[2,88]\nなまえ,[]")
        + &kero("照れ,[3]\n2,[99]");
    let roots = Roots::new(&[("g/shell/a", &a)]);
    write(
        &roots,
        "g/shell/a/alias.txt",
        &(sakura("外,[2]\n照れ,[3]") + &kero("外,[1]")),
    );
    std::fs::write(roots.dir("g/shell/a/surface7.png"), "").unwrap();
    let woven = woven(
        &roots,
        &(faces(&[i32::MAX as u32])
            + "surface.alias\n{\nまりか/*,[a:*]\n}\n"
            + &kero("う/*,[a:kero.*]")),
    );
    let world = world(&woven);
    // 台本の答えは在るが、その番号のサーフェスは無い。
    let blank =
        |scope, key: &str| answer(&world, scope, key).is_some_and(|id| world.surface(id).is_none());
    for scope in [0, 1, 5] {
        let shown = |key: &str| shown(&woven, scope, key);
        assert_eq!(shown("まりか/1"), at(0, 1));
        assert_eq!(shown("まりか/2"), at(0, 3), "別名の数字の鍵が番号より先");
        assert_eq!(shown("まりか/7"), at(0, 7), "絵だけのサーフェス");
        assert!(blank(scope, "まりか/照れ"), "後の行の、無い先頭の候補");
        assert!(blank(scope, "まりか/怒り"));
        assert_eq!(shown("まりか/喜び"), at(0, 2));
        assert_eq!(shown("まりか/外"), at(0, 2));
        assert_eq!(shown("まりか/なまえ"), at(0, 3), "空の行は名前へ進む");
        assert_eq!(shown("まりか/88"), None);
        assert_eq!(shown("まりか/-1"), None);
    }
    assert_eq!(shown(&woven, 1, "う/照れ"), at(1, 3));
    assert_eq!(shown(&woven, 1, "う/外"), at(1, 1));
    assert_eq!(shown(&woven, 0, "う/外"), None);
    assert!(blank(1, "う/2"), "別名の先が無くても番号へ進まない");

    let alone = read_shell(&roots.dir("g/shell/a"), LoadRecords::Emit).unwrap();
    let alone = EmoWorld::build_with_images_quiet(&alone.shell, &alone.images);
    for (k, side, prefix) in [(0, 0, "まりか"), (1, 1, "う")] {
        for key in ["1", "2", "3", "7", "照れ", "怒り", "喜び", "なまえ", "外"] {
            let id = answer(&alone, side, key);
            let through = format!("{prefix}/{key}");
            match id.filter(|&id| alone.surface(id).is_some()) {
                Some(id) => assert_eq!(shown(&woven, side, &through), at(k, id), "{through}"),
                None => assert_eq!(blank(side, &through), id.is_some(), "{through}"),
            }
        }
    }
}

#[test]
fn a_lender_that_borrows_is_followed_through_its_own_rows() {
    let middle = faces(&[1])
        + "surface.alias\n{\n混,[77,deep:9,deep:2,1]\nx/*,[deep:kero.*]\n}\n"
        + &sakura("x/*,[deep:*]\n空/*,[gone:*]\n自/*,[middle:*]\n*,[deep:*]\n欠,[99,1]\n1,[99]")
        + &kero("側,[1]\nk/*,[deep:*]");
    let deep = faces(&[1, 2, 5]) + &sakura("奥,[5]") + &kero("奥,[2]");
    let roots = Roots::new(&[("h/shell/middle", &middle), ("h/shell/deep", &deep)]);
    let woven = woven(&roots, &sakura("m/*,[h/middle:*]"));
    let shown = |key: &str| shown(&woven, 0, key);
    // 頭の無い表の deep の kero・sakura の行の deep・gone・側を省いた deep の順に見つかる。
    let place = |side: u32| {
        let lenders = &woven.traced.lenders;
        let at = lenders
            .iter()
            .position(|l| l.name.shell() == "deep" && l.side == side);
        at.unwrap() as u32
    };
    assert_eq!(shown("m/混"), at(place(0), 2));
    assert_eq!(shown("m/x/奥"), at(place(1), 2), "頭の無い表の行が先");
    assert_eq!(shown("m/奥"), at(place(0), 5));
    assert_eq!(shown("m/1"), at(0, 1), "相手の番号がまとめ書きより先");
    assert_eq!(shown("m/欠"), at(0, 1), "合成シェルの行は、無い候補を除く");
    assert_eq!(shown("m/5"), at(place(0), 5));
    assert_eq!(shown("m/側"), None);
    assert_eq!(shown("m/k/1"), None);
    let assigned = at(place(0), 5).unwrap();
    assert_eq!(shown(&format!("m/{assigned}")), None);

    let bulk = |prefix: &str, side| BulkRef {
        prefix: prefix.to_string(),
        table: place(side) as usize,
    };
    assert_eq!(
        woven.keys.tables[0].bulks,
        [bulk("x/", 1), bulk("x/", 0), bulk("", 0)],
        "見つからない相手と自分を指す行は無い"
    );
    assert_eq!(woven.keys.tables.len(), woven.traced.lenders.len());
}

#[test]
fn rows_of_alias_txt_do_not_move_the_lent_rows() {
    let roots = Roots::new(&[("g/shell/a", &faces(&[1, 2])), ("g/shell/b", &faces(&[1]))]);
    write(
        &roots,
        "g/shell/me/alias.txt",
        &sakura("外,[5]\n欠,[77]\nx,[5]"),
    );
    let own =
        faces(&[5]) + &sakura("自,[5]\nx,[a:2]\np/*,[a:*]\ny,[b:1,5]") + &kero("z,[gone:1,5]");
    let woven = woven(&roots, &own);
    for (scope, key, id) in [
        (0, "外", Some(5)),
        (0, "欠", None),
        (0, "自", Some(5)),
        (0, "x", at(0, 2)),
        (0, "p/1", at(0, 1)),
        (0, "y", at(1, 1)),
        (1, "z", Some(5)),
    ] {
        assert_eq!(shown(&woven, scope, key), id, "{key}");
    }
}

#[test]
fn what_the_composite_shell_has_wins_over_a_bare_bulk_row() {
    let a = faces(&[1, 2, 3, 4]) + &sakura("5,[4]\n名,[4]");
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/b", &faces(&[2, 9]))]);
    let own = faces(&[1, 5]) + &sakura("2,[1]\n*,[a:*]\n*,[b:*]\n9/*,[gone:*]");
    let woven = woven(&roots, &own);
    let shown = |scope, key: &str| shown(&woven, scope, key);
    assert_eq!(shown(0, "1"), Some(1));
    assert_eq!(shown(0, "5"), Some(5));
    assert_eq!(shown(0, "2"), Some(1));
    assert_eq!(shown(0, "3"), at(0, 3));
    assert_eq!(shown(0, "名"), at(0, 4));
    assert_eq!(shown(0, "9"), at(1, 9), "先の行に無ければ次の行");
    assert_eq!(shown(1, "3"), Some(3), "ほかのスコープには効かない");
    let assigned = [1, 2, 3, 4].map(|n| at(0, n)).into_iter();
    let known: BTreeSet<_> = assigned
        .chain([at(1, 2), at(1, 9), Some(1), Some(5)])
        .flatten()
        .collect();
    assert_eq!(woven.keys.known, known);
    for id in known {
        for scope in [0, 1, 7] {
            assert_eq!(shown(scope, &id.to_string()), Some(id));
        }
    }
}

#[test]
fn bulk_rows_in_a_circle_end_and_still_find_what_exists() {
    let shell = |id, to: &str| faces(&[id]) + &sakura(&format!("*,[{to}:*]"));
    let roots = Roots::new(&[("g/shell/a", &shell(1, "b")), ("g/shell/b", &shell(2, "a"))]);
    let woven = woven(&roots, &sakura("p/*,[a:*]"));
    assert_eq!(shown(&woven, 0, "p/1"), at(0, 1));
    assert_eq!(shown(&woven, 0, "p/2"), at(1, 2));
    assert_eq!(shown(&woven, 0, "p/3"), None);
    assert_eq!(woven.traced.loops.len(), 1);
}

#[test]
fn a_surface_that_was_refused_is_in_no_table() {
    let a = faces(&[1, 2]) + &sakura("n,[2,1]");
    let roots = Roots::new(&[("g/shell/a", &a)]);
    let text = sakura("p/*,[a:*]");
    let traced = roots.trace(&text);
    let parsed = parse_all(&text);
    let own = OwnShell {
        shell: parsed.shell,
        lent: &parsed.lent,
        images: &BTreeMap::new(),
        binds: &BindGroupDefaults::new(),
    };
    let mut copied = copy_borrowed(own, &traced);
    copied.numbered.numbers.remove(&(LenderId(1), 2));
    let keys = lent_keys(&traced, &parsed.lent, &copied);
    let first = at(0, 1).unwrap();
    assert_eq!(keys.tables[0].aliases["n"], [copied.nowhere]);
    assert_eq!(keys.tables[0].numbers, BTreeMap::from([(1, first)]));
    assert_eq!(keys.known, BTreeSet::from([first]));
    let lenders = lenders(&traced, &copied.numbered);
    assert_eq!(lenders.lent(first), Some((LenderId(1), 1)));
    assert_eq!(lenders.lent(first + 1), None);
}

#[test]
fn each_place_carries_the_settings_of_its_own_folder() {
    let sorted = |order: &str| format!("descript\n{{\nanimation-sort,{order}\n}}\n");
    let a = sorted("ascend") + &faces(&[1]) + &sakura("deep,[b:1]");
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/b", &faces(&[1]))]);
    write(
        &roots,
        "g/shell/a/descript.txt",
        "seriko.use_self_alpha,1\nareka.colorspace,linear\nkero.bindgroup10.name,帽子,赤\n",
    );
    let woven = woven(
        &roots,
        &(sakura("x,[gone:1,g/gone:1,a:1]\np/*,[a:*]") + &kero("y,[gone:kero.1,a:kero.1]")),
    );
    let table = &woven.lenders;
    assert!(table.is_composite());
    let facts: Vec<_> = (1..=woven.traced.lenders.len() as u32)
        .map(|k| table.facts(LenderId(k)).unwrap())
        .collect();
    assert!(table.facts(LenderId(facts.len() as u32 + 1)).is_none());

    let keys: BTreeSet<_> = facts.iter().map(|f| &f.key).collect();
    assert_eq!(keys.len(), facts.len(), "鍵は重ならない");
    let borrowed = |f: &&LenderFacts| f.key.lender.0.contains("g/shell/");
    let sets: Vec<_> = facts.iter().map(|f| f.set.0).collect();
    assert_eq!(sets, [3, 3, 1, 3, 1, 2], "見つからない相手の組に絵は無い");
    let direct: Vec<_> = facts.iter().map(|f| f.direct).collect();
    assert_eq!(direct, [true, true, true, true, true, false]);
    let own = (woven.traced.own.clone(), 0);
    assert!(facts[..5].iter().all(|f| f.key.borrower == own));
    assert!([2, 4, 5].iter().all(|&k| borrowed(&facts[k])));
    assert_eq!((facts[2].key.lender.1, facts[4].key.lender.1), (0, 1));
    assert_eq!(facts[5].key.borrower, facts[2].key.lender);

    assert_eq!(facts[2].asset_space, AssetColorSpace::Linear);
    assert_eq!(facts[5].asset_space, AssetColorSpace::Srgb);
    assert_eq!(facts[4].animation_sort, Some(SortOrder::Ascend));
    assert_eq!(facts[5].animation_sort, None);
    assert_eq!(facts[2].binds, ScopeBinds::default());
    assert_eq!(facts[4].binds.names[0].id, 10);
    assert_eq!(table.gate_of(LenderId(5), 10), Some(3_000_000_000));
    assert_eq!(table.lent(at(4, 1).unwrap()), Some((LenderId(5), 1)));

    let world = world(&woven);
    assert_eq!(
        world.asset_spaces()[..3],
        [
            AssetColorSpace::Srgb,
            AssetColorSpace::Linear,
            AssetColorSpace::Srgb
        ]
    );
    let dir = |dir: &Path, use_self_alpha| SetDir {
        dir: dir.components().collect(),
        use_self_alpha,
    };
    let dirs: Vec<_> = woven
        .dirs
        .iter()
        .map(|d| dir(&d.dir, d.use_self_alpha))
        .collect();
    assert_eq!(
        dirs,
        [
            dir(&roots.dir("g/shell/me"), UseSelfAlpha::Full),
            dir(&roots.dir("g/shell/a"), UseSelfAlpha::On),
            dir(&roots.dir("g/shell/b"), UseSelfAlpha::Undeclared),
        ]
    );
}

/// `帽子,赤` を番号 `id` で書く側 `side` の行。`on` なら初めから着け、`multiple` を付ける。
fn hat(side: &str, id: u32, on: bool) -> String {
    let on = if on {
        format!("{side}.bindgroup{id}.default,1\n{side}.bindoption0.group,帽子,multiple\n")
    } else {
        String::new()
    };
    format!("{side}.bindgroup{id}.name,帽子,赤\n{on}")
}

#[test]
fn a_dress_takes_the_value_of_the_shell_that_wrote_the_name_of_its_lender() {
    // m は n の kero 側を、n の kero 側は l の sakura 側を借りる。
    let roots = Roots::new(&[
        ("g/shell/m", &(faces(&[1]) + &sakura("n/*,[n:kero.*]"))),
        ("g/shell/n", &(faces(&[1]) + &kero("n,[l:1]"))),
        ("g/shell/l", &faces(&[1])),
    ]);
    write(&roots, "g/shell/m/descript.txt", &hat("sakura", 1, false));
    write(
        &roots,
        "g/shell/n/descript.txt",
        &(hat("sakura", 7, false) + &hat("kero", 2, true)),
    );
    write(
        &roots,
        "g/shell/l/descript.txt",
        &(hat("sakura", 3, false) + "sakura.bindgroup4.name,服,青\n" + &hat("kero", 5, true)),
    );
    let of = |woven: &Woven, name: &str| {
        let lenders = &woven.traced.lenders;
        let at = lenders.iter().position(|l| l.name.shell() == name).unwrap();
        let facts = woven.lenders.facts(LenderId(at as u32 + 1)).unwrap();
        (facts.binds.clone(), facts.direct)
    };

    let through_two = woven(&roots, &sakura("m/*,[m:*]"));
    assert_eq!(of(&through_two, "m").0.default_on, [0u32; 0]);
    let (n, direct) = of(&through_two, "n");
    assert!(!direct && n.default_on.is_empty() && n.multiple.is_empty());
    assert_eq!(n.names[0].id, 2, "番号は相手のまま");
    let (l, _) = of(&through_two, "l");
    assert_eq!(l.default_on, [3], "n の値が効き、その先の m の値は効かない");
    assert_eq!(l.multiple, ["帽子"]);
    let ids: Vec<_> = l.names.iter().map(|name| name.id).collect();
    assert_eq!(ids, [3, 4]);

    // 間のシェルを単体で使うときと同じ値になる。直に借りた分は、合成シェルの表を重ねる前のまま。
    let through_one = woven(&roots, &sakura("n/*,[n:kero.*]"));
    assert_eq!(of(&through_one, "l").0, l);
    let (n, direct) = of(&through_one, "n");
    assert!(direct && n.default_on == [2] && n.multiple == ["帽子"]);
}

#[test]
fn the_composite_shell_does_not_override_even_when_it_is_borrowed_back() {
    let own = sakura("a/*,[a:*]");
    let a = faces(&[1]) + &sakura("me/*,[me:*]");
    let roots = Roots::new(&[("g/shell/me", &own), ("g/shell/a", &a)]);
    write(&roots, "g/shell/me/descript.txt", &hat("sakura", 1, true));
    write(&roots, "g/shell/a/descript.txt", &hat("sakura", 2, false));
    let woven = woven(&roots, &own);
    let facts = |k| woven.lenders.facts(LenderId(k)).unwrap();
    assert!(facts(1).direct && facts(1).binds.default_on.is_empty());
    assert!(!facts(2).direct && facts(2).binds.default_on.is_empty());
    assert_eq!(facts(2).binds.names[0].id, 1);
}
