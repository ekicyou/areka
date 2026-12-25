use super::{DepKind, FeatureLink, InternalDep, Package, TargetKind, Workspace, load, parse};
use crate::error::SurveyError;
use crate::lib_test_support::{Fixture, changed_files, manifest};

fn package<'a>(workspace: &'a Workspace, name: &str) -> &'a Package {
    workspace
        .packages
        .iter()
        .find(|package| package.name == name)
        .unwrap()
}

fn dep(to: &str, code_name: &str, kind: DepKind, features: &[&str]) -> InternalDep {
    InternalDep {
        to: to.to_string(),
        code_name: code_name.to_string(),
        kind,
        features: features.iter().map(ToString::to_string).collect(),
    }
}

fn link(feature: &str, to: &str, to_feature: Option<&str>, activates: bool) -> FeatureLink {
    FeatureLink {
        feature: feature.to_string(),
        to: to.to_string(),
        to_feature: to_feature.map(String::from),
        activates,
    }
}

fn metadata_failure(result: Result<Workspace, SurveyError>) -> String {
    match result {
        Err(SurveyError::Metadata { detail }) => detail,
        other => panic!("{other:?}"),
    }
}

#[test]
fn packages_are_sorted_and_know_their_folder() {
    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("zeta", "")),
        ("crates/a/src/lib.rs", ""),
        ("crates/b/Cargo.toml", &manifest("beta-kit", "")),
        ("crates/b/src/main.rs", "fn main() {}\n"),
    ]);
    let workspace = load(&fixture.root().join("crates").join("a").join("src")).unwrap();
    let found: Vec<(&str, Option<&str>, bool)> = workspace
        .packages
        .iter()
        .map(|package| {
            (
                package.name.as_str(),
                package.lib_name.as_deref(),
                package.dir.starts_with(&workspace.root),
            )
        })
        .collect();
    assert_eq!(
        found,
        [("beta-kit", None, true), ("zeta", Some("zeta"), true)]
    );
    assert_eq!(
        package(&workspace, "zeta").dir,
        workspace.root.join("crates").join("a")
    );
}

#[test]
fn every_kind_of_target_is_read() {
    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        ("crates/a/src/lib.rs", ""),
        ("crates/a/src/main.rs", ""),
        ("crates/a/examples/e.rs", ""),
        ("crates/a/tests/t.rs", ""),
        ("crates/a/benches/b.rs", ""),
        ("crates/a/build.rs", ""),
        (
            "crates/m/Cargo.toml",
            &manifest("m", "[lib]\nproc-macro = true\n"),
        ),
        ("crates/m/src/lib.rs", ""),
    ]);
    let workspace = load(fixture.root()).unwrap();
    let a = package(&workspace, "a");
    for (kind, file) in [
        (TargetKind::Lib, "src/lib.rs"),
        (TargetKind::Bin, "src/main.rs"),
        (TargetKind::Example, "examples/e.rs"),
        (TargetKind::Test, "tests/t.rs"),
        (TargetKind::Bench, "benches/b.rs"),
        (TargetKind::BuildScript, "build.rs"),
    ] {
        let roots: Vec<_> = a
            .targets
            .iter()
            .filter(|target| target.kind == kind)
            .map(|target| target.root_file.clone())
            .collect();
        assert_eq!(roots, [a.dir.join(file)], "{kind:?}");
    }
    assert_eq!(a.targets.len(), 6);
    assert_eq!(package(&workspace, "m").targets[0].kind, TargetKind::Lib);
}

#[test]
fn code_name_comes_from_the_library_or_the_rename() {
    let fixture = Fixture::new(&[
        (
            "crates/host/Cargo.toml",
            &manifest("host-kit", "[lib]\nname = \"host\"\n"),
        ),
        ("crates/host/src/lib.rs", ""),
        (
            "crates/dll/Cargo.toml",
            &manifest("test-dll", "[lib]\ncrate-type = [\"cdylib\"]\n"),
        ),
        ("crates/dll/src/lib.rs", ""),
        ("crates/plain/Cargo.toml", &manifest("plain", "")),
        ("crates/plain/src/lib.rs", ""),
        (
            "crates/user/Cargo.toml",
            &manifest(
                "user",
                "[dependencies]\n\
                 host-kit = { path = \"../host\" }\n\
                 test-dll = { path = \"../dll\" }\n\
                 other-name = { package = \"plain\", path = \"../plain\" }\n",
            ),
        ),
        ("crates/user/src/lib.rs", ""),
    ]);
    let workspace = load(fixture.root()).unwrap();
    assert_eq!(
        package(&workspace, "host-kit").lib_name.as_deref(),
        Some("host")
    );
    let dll = package(&workspace, "test-dll");
    assert_eq!(dll.lib_name.as_deref(), Some("test_dll"));
    assert_eq!(dll.targets[0].kind, TargetKind::Lib);
    assert_eq!(
        package(&workspace, "user").deps,
        [
            dep("host-kit", "host", DepKind::Normal, &[]),
            dep("plain", "other_name", DepKind::Normal, &[]),
            dep("test-dll", "test_dll", DepKind::Normal, &[]),
        ]
    );
}

#[test]
fn one_entry_per_kind_with_the_features_of_all_its_lines() {
    let fixture = Fixture::new(&[
        (
            "crates/base/Cargo.toml",
            &manifest("base", "[features]\nx = []\ny = []\ntest-support = []\n"),
        ),
        ("crates/base/src/lib.rs", ""),
        ("crates/extra/Cargo.toml", &manifest("extra", "")),
        ("crates/extra/src/lib.rs", ""),
        (
            "crates/user/Cargo.toml",
            &manifest(
                "user",
                "[dependencies]\n\
                 extra = { path = \"../extra\", optional = true }\n\
                 [target.'cfg(windows)'.dependencies]\n\
                 base = { path = \"../base\", features = [\"y\"] }\n\
                 [target.'cfg(unix)'.dependencies]\n\
                 base = { path = \"../base\", features = [\"y\", \"x\"] }\n\
                 [dev-dependencies]\n\
                 base = { path = \"../base\", features = [\"test-support\"] }\n\
                 extra = { path = \"../extra\" }\n\
                 [build-dependencies]\n\
                 base = { path = \"../base\" }\n",
            ),
        ),
        ("crates/user/src/lib.rs", ""),
    ]);
    let workspace = load(fixture.root()).unwrap();
    assert_eq!(
        package(&workspace, "user").deps,
        [
            dep("base", "base", DepKind::Normal, &["x", "y"]),
            dep("base", "base", DepKind::Dev, &["test-support"]),
            dep("base", "base", DepKind::Build, &[]),
            dep("extra", "extra", DepKind::Dev, &[]),
            dep("extra", "extra", DepKind::Optional, &[]),
        ]
    );
}

#[test]
fn only_other_crates_of_this_workspace_are_internal() {
    let nested = format!("{}[workspace]\n", manifest("shared", ""));
    let fixture = Fixture::new(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\"]\nexclude = [\"vendors\"]\nresolver = \"3\"\n",
        ),
        ("crates/shared/Cargo.toml", &manifest("shared", "")),
        ("crates/shared/src/lib.rs", ""),
        ("crates/listed/Cargo.toml", &manifest("listed", "")),
        ("crates/listed/src/lib.rs", ""),
        ("vendors/shared/Cargo.toml", &nested),
        ("vendors/shared/src/lib.rs", ""),
        (
            "crates/user/Cargo.toml",
            &manifest(
                "user",
                "[dependencies]\n\
                 listed = \"1\"\n\
                 outside = { version = \"1\", optional = true }\n\
                 [target.'cfg(any())'.dependencies]\n\
                 shared = { path = \"../../vendors/shared\" }\n\
                 [dev-dependencies]\n\
                 user = { path = \".\", features = [\"test-support\"] }\n\
                 [features]\n\
                 test-support = [\"dep:outside\", \"shared/x\", \"listed/y\"]\n",
            ),
        ),
        ("crates/user/src/lib.rs", ""),
    ]);
    let workspace = load(fixture.root()).unwrap();
    assert_eq!(workspace.packages.len(), 3);
    let user = package(&workspace, "user");
    assert_eq!(user.deps, []);
    assert_eq!(user.feature_links, []);
}

#[test]
fn feature_links_name_the_package_and_what_they_turn_on() {
    let base = "[features]\nf = []\n";
    let fixture = Fixture::new(&[
        ("crates/hidden/Cargo.toml", &manifest("hidden-kit", base)),
        ("crates/hidden/src/lib.rs", ""),
        ("crates/open/Cargo.toml", &manifest("open", base)),
        ("crates/open/src/lib.rs", ""),
        ("crates/always/Cargo.toml", &manifest("always", base)),
        ("crates/always/src/lib.rs", ""),
        (
            "crates/user/Cargo.toml",
            &manifest(
                "user",
                "[dependencies]\n\
                 renamed = { package = \"hidden-kit\", path = \"../hidden\", optional = true }\n\
                 open = { path = \"../open\", optional = true }\n\
                 always = { path = \"../always\" }\n\
                 [features]\n\
                 a-dep = [\"dep:renamed\"]\n\
                 b-strong = [\"renamed/f\"]\n\
                 c-weak = [\"renamed?/f\"]\n\
                 d-implicit = [\"open\"]\n\
                 e-always = [\"always/f\"]\n\
                 g-own = [\"a-dep\", \"renamed\"]\n\
                 renamed = [\"dep:renamed\", \"plain\"]\n\
                 plain = []\n",
            ),
        ),
        ("crates/user/src/lib.rs", ""),
    ]);
    let workspace = load(fixture.root()).unwrap();
    assert_eq!(
        package(&workspace, "user").feature_links,
        [
            link("a-dep", "hidden-kit", None, true),
            link("b-strong", "hidden-kit", Some("f"), true),
            link("c-weak", "hidden-kit", Some("f"), false),
            link("d-implicit", "open", None, true),
            link("e-always", "always", Some("f"), false),
            link("open", "open", None, true),
            link("renamed", "hidden-kit", None, true),
        ]
    );
}

#[test]
fn nested_workspace_is_not_a_package_and_loading_writes_nothing() {
    let nested = format!("{}[workspace]\n", manifest("nested", ""));
    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        ("crates/a/src/lib.rs", ""),
        ("crates/a/examples/nested/Cargo.toml", &nested),
        ("crates/a/examples/nested/src/lib.rs", ""),
    ]);
    let before = fixture.snapshot();
    let workspace = load(fixture.root()).unwrap();
    let names: Vec<&str> = workspace
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .collect();
    assert_eq!(names, ["a"]);
    assert_eq!(
        changed_files(&before, &fixture.snapshot()),
        Vec::<String>::new()
    );
}

#[test]
fn failing_cargo_is_reported_in_at_most_five_ascii_lines() {
    let fixture = Fixture::new(&[("crates/a/Cargo.toml", "名前 = [\n")]);
    let detail = metadata_failure(load(fixture.root()));
    assert!(detail.starts_with("error: "), "{detail}");
    assert!(detail.is_ascii(), "{detail}");
    assert!(detail.lines().count() <= 5, "{detail}");
}

#[test]
fn only_the_first_five_lines_of_stderr_are_kept() {
    let detail = super::first_lines("1\r\n2\n三\n4\n5\n6\n".as_bytes());
    assert_eq!(detail, "1\n2\n\\u{4e09}\n4\n5");
}

#[test]
fn cargo_that_cannot_start_is_a_metadata_failure() {
    let fixture = Fixture::new(&[]);
    let detail = metadata_failure(load(&fixture.root().join("gone")));
    assert!(detail.starts_with("cannot run cargo: "), "{detail}");
}

#[test]
fn broken_json_and_unknown_kinds_are_metadata_failures() {
    let with_kinds = |target: &str, dependency: &str| {
        format!(
            r#"{{"workspace_root":"/w","packages":[{{"name":"a","manifest_path":"/w/a/Cargo.toml",
            "targets":[{{"name":"a","kind":[{target}],"src_path":"/w/a/src/lib.rs"}}],
            "dependencies":[{{"name":"b","kind":{dependency},"rename":null,"optional":false,"features":[]}}],
            "features":{{}}}}]}}"#
        )
    };
    assert!(parse(with_kinds("\"rlib\"", "\"dev\"").as_bytes()).is_ok());
    let detail = metadata_failure(parse(with_kinds("\"novel\"", "null").as_bytes()));
    assert!(detail.contains("novel"), "{detail}");
    let detail = metadata_failure(parse(with_kinds("\"lib\"", "\"odd\"").as_bytes()));
    assert!(detail.contains("odd"), "{detail}");
    let detail = metadata_failure(parse(with_kinds("", "null").as_bytes()));
    assert_eq!(detail, "target a of package a has no kind");
    metadata_failure(parse(b"{"));
}

#[test]
fn package_outside_the_root_is_a_metadata_failure() {
    let json = r#"{"workspace_root":"/w","packages":[{"name":"a","manifest_path":"/other/Cargo.toml",
        "targets":[],"dependencies":[],"features":{}}]}"#;
    assert_eq!(
        metadata_failure(parse(json.as_bytes())),
        "package a is outside the workspace root"
    );
}
