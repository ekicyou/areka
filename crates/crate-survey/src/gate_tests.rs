use super::{Verdict, judge};
use crate::lib_test_support::{Fixture, manifest};
use crate::limits::{self, LimitTable};
use crate::measure;
use crate::modules::NameIndex;
use crate::report::Report;
use crate::tangle_test_support::tangle;
use crate::workspace::load;

struct Measured {
    report: Report,
    names: NameIndex,
}

fn measured(fixture: &Fixture) -> Measured {
    let (report, names) = measure(&load(fixture.root()).unwrap()).unwrap();
    Measured { report, names }
}

/// `keys` は `;` で区切った `鍵=値`。
fn table(measured: &Measured, keys: &str, max: u64) -> LimitTable {
    let keys: String = (keys.split("; "))
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap();
            format!("{key} = \"{value}\"\n")
        })
        .collect();
    let text = format!("version = 1\n[[limit]]\n{keys}max = {max}\nreason = \"why\"\n");
    let crates: Vec<&str> = measured
        .report
        .crates
        .iter()
        .map(|row| &*row.name)
        .collect();
    limits::parse(&text, &crates).unwrap()
}

/// 今の値と、名前がソースに在るか。
fn now(measured: &Measured, keys: &str) -> (u64, bool) {
    let table = table(measured, keys, 0);
    let results = judge(&measured.report, &measured.names, &table);
    assert_eq!(results.len(), 1);
    (results[0].now, results[0].in_source)
}

#[track_caller]
fn assert_numbers(measured: &Measured, cases: &[(&str, u64)]) {
    for (keys, number) in cases {
        assert_eq!(now(measured, keys), (*number, true), "{keys}");
    }
}

#[test]
fn every_metric_is_met_at_the_limit_over_above_it_and_lower_below_it() {
    let measured = measured(&tangle());
    for (keys, now) in [
        ("metric=internal_deps", 5),
        ("metric=internal_deps; crate=areka-top", 2),
        ("metric=redundant_deps", 2),
        ("metric=redundant_deps; crate=areka-tool", 1),
        ("metric=dep_level; crate=areka-top", 2),
        (
            "metric=dep_edge; crate=areka-top; to=areka-base; kind=normal",
            1,
        ),
        ("metric=reexports; class=all", 3),
        ("metric=reexports; crate=areka-mid; class=prod", 2),
        (
            "metric=non_owner_routes; crate=areka-base; item=Id; class=all",
            1,
        ),
        ("metric=hooks", 3),
        ("metric=hooks; crate=areka-top", 3),
        ("metric=hooks; crate=areka-top; bundle=Seams", 2),
        ("metric=test_tree_lines", 5),
        (
            "metric=test_tree_lines; crate=areka-top; tree=src/base_tests",
            5,
        ),
        ("metric=src_root_files; crate=areka-top", 4),
    ] {
        for (max, verdict) in [
            (now, Verdict::Met),
            (now - 1, Verdict::Over),
            (now + 1, Verdict::Lower),
        ] {
            let table = table(&measured, keys, max);
            let results = judge(&measured.report, &measured.names, &table);
            let [result] = &results[..] else {
                panic!("{keys}: {results:?}");
            };
            assert_eq!(result.row, &table.rows[0]);
            assert_eq!(
                (result.now, result.verdict, result.in_source),
                (now, verdict, true),
                "{keys} max={max}"
            );
        }
    }
}

#[test]
fn numbers_of_one_crate_do_not_include_the_others() {
    assert_numbers(
        &measured(&tangle()),
        &[
            ("metric=internal_deps; crate=areka-base", 0),
            ("metric=redundant_deps; crate=areka-mid", 0),
            ("metric=dep_level; crate=areka-base", 0),
            ("metric=reexports; crate=areka-top; class=all", 0),
            ("metric=hooks; crate=areka-mid", 0),
            ("metric=src_root_files; crate=areka-mid", 2),
        ],
    );
}

#[test]
fn classes_are_counted_apart_and_together() {
    assert_numbers(
        &measured(&tangle()),
        &[
            ("metric=reexports; class=prod", 2),
            ("metric=reexports; class=test", 1),
            ("metric=reexports; crate=areka-mid; class=test", 1),
            ("metric=reexports; crate=areka-mid; class=all", 3),
            // `Id` は本番のファイル、`Kind` はテストのファイルだけが引く。
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=prod",
                1,
            ),
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=test",
                0,
            ),
            (
                "metric=non_owner_routes; crate=areka-base; item=Kind; class=prod",
                0,
            ),
            (
                "metric=non_owner_routes; crate=areka-base; item=Kind; class=test",
                1,
            ),
        ],
    );
}

/// `areka-user` が `areka-base` の `Id` を、本番とテストの両方から引く。
fn routes(base: &str, middle: &str, user: &str, tests: &str) -> Fixture {
    let on = |name: &str| format!("{name} = {{ path = \"../{name}\" }}\n");
    let base_only = format!("[dependencies]\n{}", on("areka-base"));
    Fixture::new(&[
        ("crates/areka-base/Cargo.toml", &manifest("areka-base", "")),
        ("crates/areka-base/src/lib.rs", base),
        (
            "crates/areka-middle/Cargo.toml",
            &manifest("areka-middle", &base_only),
        ),
        ("crates/areka-middle/src/lib.rs", middle),
        (
            "crates/areka-user/Cargo.toml",
            &manifest("areka-user", &format!("{base_only}{}", on("areka-middle"))),
        ),
        (
            "crates/areka-user/src/lib.rs",
            &format!("{user}#[cfg(test)]\nmod tests;\n"),
        ),
        ("crates/areka-user/src/tests.rs", tests),
    ])
}

#[test]
fn routes_of_all_classes_are_distinct_routes() {
    let fixture = routes(
        "pub struct Id;\n",
        "pub use areka_base::Id;\npub mod short { pub use areka_base::Id; }\n",
        "use areka_middle::Id;\n",
        "use areka_middle::Id;\nuse areka_middle::short::Id as Short;\nuse areka_base::Id as Own;\n",
    );
    assert_numbers(
        &measured(&fixture),
        &[
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=prod",
                1,
            ),
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=test",
                2,
            ),
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=all",
                2,
            ),
        ],
    );
}

#[test]
fn items_of_the_same_name_in_the_crate_are_added() {
    let fixture = routes(
        "pub mod a { pub struct Id; }\npub mod b { pub struct Id; }\n",
        "pub use areka_base::a::Id;\npub mod other { pub use areka_base::b::Id; }\npub struct Id2;\n",
        "use areka_middle::Id;\nuse areka_middle::other::Id as Other;\n",
        "use areka_middle::Id;\n",
    );
    let measured = measured(&fixture);
    assert_numbers(
        &measured,
        &[
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=prod",
                2,
            ),
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=test",
                1,
            ),
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=all",
                2,
            ),
        ],
    );
    // 持ち主でないクレートを `crate` に書いた行は、その名前の宣言が無い。
    let middle = "metric=non_owner_routes; crate=areka-middle; item=Id; class=all";
    assert_eq!(now(&measured, middle), (0, false));
}

#[test]
fn bundles_of_the_same_name_in_the_crate_are_added() {
    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        (
            "crates/a/src/lib.rs",
            "pub mod x { #[derive(Resource)] pub struct Seams { ask: fn() } }
             pub mod y { #[derive(Resource)] pub struct Seams { ask: fn(), tell: fn() } }
             #[derive(Resource)] pub struct Other { ask: fn() }",
        ),
    ]);
    assert_numbers(
        &measured(&fixture),
        &[
            ("metric=hooks; crate=a; bundle=Seams", 3),
            ("metric=hooks; crate=a", 4),
        ],
    );
}

#[test]
fn an_edge_is_one_or_zero_for_its_own_kind_and_is_never_missing() {
    let fixture = tangle();
    let both = "[dependencies]\nareka-base = { path = \"../areka-base\" }\n\
                [dev-dependencies]\nareka-base = { path = \"../areka-base\" }\n";
    fixture.write("crates/areka-mid/Cargo.toml", manifest("areka-mid", both));
    let edge = |from, to, kind| format!("metric=dep_edge; crate={from}; to={to}; kind={kind}");
    let measured = measured(&fixture);
    for (keys, number) in [
        (edge("areka-mid", "areka-base", "normal"), 1),
        (edge("areka-mid", "areka-base", "dev"), 1),
        (edge("areka-mid", "areka-base", "build"), 0),
        (edge("areka-mid", "areka-base", "optional"), 0),
        (edge("areka-base", "areka-mid", "normal"), 0),
    ] {
        assert_eq!(now(&measured, &keys), (number, true), "{keys}");
    }
}

#[test]
fn names_that_are_gone_count_as_zero_and_are_told() {
    let measured = measured(&tangle());
    for keys in [
        "metric=non_owner_routes; crate=areka-base; item=ID; class=all",
        // 名前は、行の `crate` の中だけで探す。
        "metric=non_owner_routes; crate=areka-top; item=Kind; class=all",
        "metric=hooks; crate=areka-top; bundle=Seam",
        "metric=hooks; crate=areka-mid; bundle=Seams",
        "metric=test_tree_lines; crate=areka-top; tree=src/mid_tests",
        "metric=test_tree_lines; crate=areka-mid; tree=src/base_tests",
    ] {
        assert_eq!(now(&measured, keys), (0, false), "{keys}");
    }
}

#[test]
fn items_and_bundles_that_still_exist_are_not_missing_at_zero() {
    let fixture = tangle();
    fixture.write("crates/areka-mid/src/lib.rs", "");
    fixture.write("crates/areka-top/src/lib.rs", "mod seams;\n");
    fixture.write(
        "crates/areka-top/src/seams.rs",
        "#[derive(Resource)]\npub struct Seams;\n",
    );
    assert_numbers(
        &measured(&fixture),
        &[
            (
                "metric=non_owner_routes; crate=areka-base; item=Id; class=all",
                0,
            ),
            ("metric=hooks; crate=areka-top; bundle=Seams", 0),
        ],
    );
}

#[test]
fn a_reexported_crate_is_an_item_of_its_own() {
    let item = "metric=non_owner_routes; crate=areka-base; item=areka_base; class=all";
    let user = "use areka_middle::areka_base as base;\n";
    let fixture = routes("", "pub use areka_base;\n", user, "");
    assert_eq!(now(&measured(&fixture), item), (1, true));
    fixture.write("crates/areka-middle/src/lib.rs", "");
    fixture.write("crates/areka-user/src/lib.rs", "");
    assert_eq!(now(&measured(&fixture), item), (0, true));
}

#[test]
fn an_item_that_is_only_seen_through_its_routes_is_not_missing() {
    let fixture = routes(
        "include!(concat!(env!(\"OUT_DIR\"), \"/made.rs\"));\n",
        "pub use areka_base::Made;\n",
        "use areka_middle::Made;\n",
        "",
    );
    let item = "metric=non_owner_routes; crate=areka-base; item=Made; class=all";
    assert_eq!(now(&measured(&fixture), item), (1, true));
}

#[test]
fn results_keep_the_order_of_the_table() {
    let measured = measured(&tangle());
    let text = "version = 1\n\
                [[limit]]\nmetric = \"hooks\"\nmax = 9\nreason = \"why\"\n\
                [[limit]]\nmetric = \"internal_deps\"\nmax = 0\nreason = \"why\"\n";
    let table = limits::parse(text, &[]).unwrap();
    let results = judge(&measured.report, &measured.names, &table);
    let got: Vec<_> = results.iter().map(|r| (r.row.number, r.now)).collect();
    assert_eq!(got, [(1, 3), (2, 5)]);
}
