//! 5 種類の数の全部に当たる物を持つ、テストの見本のワークスペース。

use crate::lib_test_support::{Fixture, manifest};

const SOURCES: &[(&str, &str)] = &[
    (
        "crates/areka-base/src/lib.rs",
        "pub struct Id;\npub enum Kind { A }\npub mod path { pub struct Place; }\n",
    ),
    (
        "crates/areka-mid/src/lib.rs",
        "pub use areka_base::{Id, Kind};\n#[cfg(test)]\nmod tests;\n",
    ),
    (
        "crates/areka-mid/src/tests.rs",
        "pub use areka_base::path::Place;\n",
    ),
    (
        "crates/areka-tool/src/main.rs",
        "use areka_base::*;\nuse areka_mid::*;\nfn main() {}\n",
    ),
    (
        "crates/areka-top/src/lib.rs",
        "mod seams;\n#[cfg(test)]\nmod seams_tests;\n#[cfg(test)]\nmod base_tests;\nuse areka_mid::Id;\n",
    ),
    (
        "crates/areka-top/src/seams.rs",
        "#[derive(Resource)]\npub struct Seams {\n    pub ask: fn(),\n    pub tell: Option<Box<dyn Fn()>>,\n    pub count: u32,\n}\n\
         #[derive(Resource)]\npub struct Query(pub fn());\n",
    ),
    (
        "crates/areka-top/src/seams_tests.rs",
        "use areka_mid::Kind;\n",
    ),
    (
        "crates/areka-top/src/orphan.rs",
        "pub use areka_base::Id;\n",
    ),
    (
        "crates/areka-top/src/base_tests/mod.rs",
        "mod place;\n\nuse areka_base::Id;\n",
    ),
    (
        "crates/areka-top/src/base_tests/place.rs",
        "use areka_mid::*;\nuse areka_base::path::Place;\n",
    ),
    (
        "crates/areka-top/examples/nested/Cargo.toml",
        "[package]\nname = \"nested\"\nversion = \"0.1.0\"\n\n[workspace]\n",
    ),
    (
        "crates/areka-top/examples/nested/src/lib.rs",
        "pub use areka_base::Id;\n",
    ),
];

/// 見本を新しい置き場へ書き出す。
///
/// 依存は mid → base、tool と top → base と mid。
pub fn tangle() -> Fixture {
    let fixture = Fixture::new(SOURCES);
    let on_base = "[dependencies]\nareka-base = { path = \"../areka-base\" }\n";
    let on_both = format!("{on_base}areka-mid = {{ path = \"../areka-mid\" }}\n");
    for (name, dependencies) in [
        ("areka-base", ""),
        ("areka-mid", on_base),
        ("areka-tool", &on_both),
        ("areka-top", &on_both),
    ] {
        let path = format!("crates/{name}/Cargo.toml");
        fixture.write(&path, manifest(name, dependencies));
    }
    fixture
}
