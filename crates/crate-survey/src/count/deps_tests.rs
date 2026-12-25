use super::{CrateDeps, Deps, count};
use crate::error::SurveyError;
use crate::lib_test_support::manifest;
use crate::modules::test_support::Loaded;
use crate::report::{DependencyRow, EnabledFeature};
use crate::resolve::Resolver;
use crate::workspace::{DepKind, FeatureLink};

/// 名前と、`[package]` の後の文だけのクレートを数える。
fn count_crates(crates: &[(&str, &str)]) -> Result<Deps, SurveyError> {
    let mut files = Vec::new();
    for (name, rest) in crates {
        files.push((format!("crates/{name}/Cargo.toml"), manifest(name, rest)));
        files.push((format!("crates/{name}/src/lib.rs"), String::new()));
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (&**p, &**t)).collect();
    count_files(&files)
}

fn count_files(files: &[(&str, &str)]) -> Result<Deps, SurveyError> {
    let loaded = Loaded::new(files);
    let tree = loaded.build().unwrap();
    count(&tree, &Resolver::new(&tree))
}

fn needs(names: &[&str]) -> String {
    format!("[dependencies]\n{}", lines(names))
}

fn lines(names: &[&str]) -> String {
    let line = |name: &&str| format!("{name} = {{ path = \"../{name}\" }}\n");
    names.iter().map(line).collect()
}

fn levels(deps: &Deps) -> Vec<u64> {
    deps.crates.iter().map(|row| row.dep_level).collect()
}

fn row<'a>(deps: &'a Deps, from: &str, to: &str) -> &'a DependencyRow {
    let mut rows = deps.dependencies.iter();
    rows.find(|row| row.from == from && row.to == to).unwrap()
}

/// 相手を、内部・重複・dev・build・optional の順に並べる。
fn lists(row: &CrateDeps) -> [Vec<&str>; 5] {
    [
        &row.internal_deps,
        &row.redundant_deps,
        &row.other_deps.dev,
        &row.other_deps.build,
        &row.other_deps.optional,
    ]
    .map(|names| names.iter().map(String::as_str).collect())
}

#[test]
fn the_level_is_the_longest_way_and_a_dependency_also_reached_through_another_is_redundant() {
    let deps = count_crates(&[
        ("a", &needs(&["b", "c", "d", "e"])),
        ("b", &needs(&["c"])),
        ("c", &needs(&["d"])),
        ("d", ""),
        ("e", ""),
    ])
    .unwrap();
    assert_eq!(levels(&deps), [3, 2, 1, 0, 0]);
    assert_eq!(
        lists(&deps.crates[0])[..2],
        [vec!["b", "c", "d", "e"], vec!["c", "d"]]
    );
    assert_eq!(lists(&deps.crates[1])[..2], [vec!["c"], vec![]]);
    let redundant: Vec<_> = deps.dependencies.iter().map(|row| row.redundant).collect();
    assert_eq!(redundant, [false, true, true, false, false, false]);
}

#[test]
fn two_ways_of_the_same_length_make_nothing_redundant() {
    let deps = count_crates(&[
        ("a", &needs(&["b", "c"])),
        ("b", &needs(&["d"])),
        ("c", &needs(&["d"])),
        ("d", ""),
    ])
    .unwrap();
    assert_eq!(levels(&deps), [2, 1, 1, 0]);
    assert!(deps.dependencies.iter().all(|row| !row.redundant));
}

#[test]
fn other_kinds_are_listed_apart_and_stay_out_of_levels_and_redundancy() {
    let other = format!(
        "[dependencies]\nmid = {{ path = \"../mid\" }}\nopt = {{ path = \"../opt\", optional = true }}\n\
         [dev-dependencies]\n{}[build-dependencies]\n{}",
        lines(&["base", "dev"]),
        lines(&["build"]),
    );
    let deps = count_crates(&[
        ("a", &other),
        ("base", ""),
        ("build", &needs(&["mid"])),
        ("dev", &needs(&["mid"])),
        ("mid", &needs(&["base"])),
        ("opt", &needs(&["mid"])),
    ])
    .unwrap();
    assert_eq!(levels(&deps), [2, 0, 2, 2, 1, 2]);
    assert_eq!(
        lists(&deps.crates[0]),
        [
            vec!["mid"],
            vec![],
            vec!["base", "dev"],
            vec!["build"],
            vec!["opt"]
        ]
    );
    assert!(!row(&deps, "a", "base").redundant);
    assert_eq!(row(&deps, "a", "opt").kinds, [DepKind::Optional]);
}

#[test]
fn a_dependency_of_two_kinds_is_one_row() {
    let text = format!(
        "{}[dev-dependencies]\nb = {{ path = \"../b\", features = [\"probe\"] }}\n",
        needs(&["b", "c"])
    );
    let deps = count_crates(&[
        ("a", &text),
        ("b", "[features]\nprobe = []\n"),
        ("c", &needs(&["b"])),
    ])
    .unwrap();
    assert_eq!(
        deps.dependencies[0],
        DependencyRow {
            from: "a".to_owned(),
            to: "b".to_owned(),
            kinds: vec![DepKind::Normal, DepKind::Dev],
            redundant: true,
            files_prod: 0,
            files_test: 0,
            features: vec![EnabledFeature {
                kind: DepKind::Dev,
                name: "probe".to_owned(),
            }],
        }
    );
    assert_eq!(deps.dependencies.len(), 3);
}

#[test]
fn a_dependency_for_one_platform_is_a_normal_one() {
    let text = format!("[target.'cfg(windows)'.dependencies]\n{}", lines(&["b"]));
    let deps = count_crates(&[("a", &text), ("b", "")]).unwrap();
    assert_eq!(levels(&deps), [1, 0]);
    assert_eq!(lists(&deps.crates[0])[0], ["b"]);
}

#[test]
fn a_ring_of_normal_dependencies_is_an_error_that_names_it_in_order() {
    let result = count_crates(&[
        ("a", &needs(&["d"])),
        ("b", &needs(&["d"])),
        ("c", &needs(&["b"])),
        ("d", &needs(&["c", "e"])),
        ("e", ""),
    ]);
    match result {
        Err(SurveyError::DependencyCycle { crates }) => assert_eq!(crates, ["d", "c", "b"]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_ring_through_a_development_dependency_is_not_an_error() {
    let back = format!("[dev-dependencies]\n{}", lines(&["a"]));
    let deps = count_crates(&[("a", &needs(&["b"])), ("b", &back)]).unwrap();
    assert_eq!(levels(&deps), [1, 0]);
    assert_eq!(lists(&deps.crates[1])[2], ["a"]);
}

#[test]
fn features_of_the_crate_that_reach_other_crates_are_kept() {
    let text = "[dependencies]\nb = { path = \"../b\", optional = true }\nc = { path = \"../c\" }\n\
        [features]\nplain = []\nall = [\"dep:b\", \"plain\"]\nprobe = [\"b?/probe\", \"c/probe\"]\n";
    let probe = "[features]\nprobe = []\n";
    let deps = count_crates(&[("a", text), ("b", probe), ("c", probe)]).unwrap();
    let link = |feature: &str, to: &str, to_feature: Option<&str>, activates| FeatureLink {
        feature: feature.to_owned(),
        to: to.to_owned(),
        to_feature: to_feature.map(str::to_owned),
        activates,
    };
    assert_eq!(
        deps.crates[0].feature_links,
        [
            link("all", "b", None, true),
            link("probe", "b", Some("probe"), false),
            link("probe", "c", Some("probe"), false),
        ]
    );
    assert!(deps.crates[1].feature_links.is_empty());
}

#[test]
fn crates_are_found_by_the_name_of_their_library() {
    let library = |name, table: &str| manifest(name, &format!("[lib]\n{table}\n"));
    let deps = count_files(&[
        (
            "crates/a/Cargo.toml",
            &manifest("a", &needs(&["host-v4", "plug-in"])),
        ),
        (
            "crates/a/src/lib.rs",
            "use host::run; fn f() { plug_in::go(); }",
        ),
        ("crates/a/src/bin/tool.rs", "use host_v4::run; fn main() {}"),
        (
            "crates/host-v4/Cargo.toml",
            &library("host-v4", "name = \"host\""),
        ),
        ("crates/host-v4/src/lib.rs", ""),
        (
            "crates/plug-in/Cargo.toml",
            &library("plug-in", "crate-type = [\"cdylib\"]"),
        ),
        ("crates/plug-in/src/lib.rs", ""),
    ])
    .unwrap();
    assert_eq!(levels(&deps), [1, 0, 0]);
    assert_eq!(row(&deps, "a", "host-v4").files_prod, 1);
    assert_eq!(row(&deps, "a", "plug-in").files_prod, 1);
}
