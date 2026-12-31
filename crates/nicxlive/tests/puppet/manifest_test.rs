//! 公開する 2 クレートが、互いの向きのほかに path の依存を持たないことの検査。

use std::path::Path;

use toml::{Table, Value};

const ALLOWED: &str = "nicxlive-sys";

/// `manifest` の全部の依存の表から、`nicxlive-sys` でない path の依存の名前を集める。
fn path_dependencies(manifest: &str, root: &str) -> Vec<String> {
    let parse = |text: &str| text.parse::<Table>().expect("TOML");
    let (manifest, root) = (parse(manifest), parse(root));
    let shared = root["workspace"]["dependencies"].as_table().unwrap();
    let targets = manifest.get("target").and_then(Value::as_table);
    let mut found = Vec::new();
    for scope in std::iter::once(&manifest).chain(
        targets
            .into_iter()
            .flat_map(Table::values)
            .filter_map(Value::as_table),
    ) {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let Some(table) = scope.get(kind).and_then(Value::as_table) else {
                continue;
            };
            for (key, entry) in table {
                // `workspace = true` の行き先は根の表が決める。
                let entry = match entry.get("workspace") {
                    Some(_) => &shared[key.as_str()],
                    None => entry,
                };
                let name = entry.get("package").and_then(Value::as_str).unwrap_or(key);
                if entry.get("path").is_some() && name != ALLOWED {
                    found.push(name.to_owned());
                }
            }
        }
    }
    found
}

#[test]
fn no_workspace_crate_dependency() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |path: &str| {
        std::fs::read_to_string(crates.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    let root = read("../Cargo.toml");
    for name in ["nicxlive-sys", "nicxlive"] {
        let manifest = read(&format!("{name}/Cargo.toml"));
        assert_eq!(
            path_dependencies(&manifest, &root),
            Vec::<String>::new(),
            "{name}"
        );

        // 実物の manifest に 1 行足した写しは、どの表でも見つかること。
        for added in [
            "[dependencies.dola]\npath = \"../dola\"",
            "[dev-dependencies.dola]\nworkspace = true",
            "[build-dependencies.dola]\npath = \"../dola\"",
            "[target.'cfg(windows)'.dependencies.dola]\nworkspace = true",
            "[target.'cfg(windows)'.dev-dependencies.dola]\npath = \"../dola\"",
            "[target.'cfg(windows)'.build-dependencies.dola]\npath = \"../dola\"",
            "[dependencies.renamed]\npath = \"../dola\"\npackage = \"dola\"",
        ] {
            let found = path_dependencies(&format!("{manifest}\n{added}\n"), &root);
            assert_eq!(found, ["dola"], "{name}: {added}");
        }
    }
}
