//! 確保を数える仕掛け（`alloc-count-kit`）が製品側の依存に現れないことの見張り。
//!
//! 仕掛けは `#[global_allocator]` を宣言したテストのバイナリの中でだけ意味を持つ。本番の
//! `[dependencies]` に入ると、テストの道具が本番の実行体に入る。
//! 「違反 0 件なら緑」の形なので、仕掛けを引くはずの crate を dev-dependency として実際に
//! 読み取れることを較正として併せて求める。

mod workspace_scan;

use workspace_scan::{has_dev_dependency_on, production_dependencies_on, workspace_manifests};

const ALLOC_COUNT_KIT: &str = "alloc-count-kit";

/// 仕掛けを dev-dependency として引いている crate（較正の陽性側）。
const KNOWN_DEV_DEPENDENTS: &[&str] = &[
    "areka",
    "areka-actor",
    "areka-emo-present",
    "areka-emo-text",
    "areka-placement",
    "areka-runtime",
    "areka-seriko",
    "areka-session",
    "wintf",
];

#[test]
fn the_alloc_count_kit_never_appears_in_a_production_dependency_table() {
    let violations: Vec<String> = workspace_manifests(ALLOC_COUNT_KIT)
        .iter()
        .flat_map(|(name, text)| {
            production_dependencies_on(text, ALLOC_COUNT_KIT)
                .into_iter()
                .map(move |line| {
                    format!(
                        "  crates/{name}/Cargo.toml:{} [{}] {}",
                        line.line, line.section, line.text
                    )
                })
        })
        .collect();
    assert!(
        violations.is_empty(),
        "確保を数える仕掛けはテスト専用で、製品側の依存に現れてはいけない:\n{}",
        violations.join("\n")
    );
}

#[test]
fn the_alloc_count_kit_is_actually_pulled_in_as_a_dev_dependency() {
    let manifests = workspace_manifests(ALLOC_COUNT_KIT);
    assert!(
        manifests.len() > 15,
        "manifest の列挙が極端に少ない＝走査が空振りしている疑い: {} 件",
        manifests.len()
    );
    for known in KNOWN_DEV_DEPENDENTS {
        let text = manifests
            .iter()
            .find(|(name, _)| name == known)
            .map(|(_, text)| text)
            .unwrap_or_else(|| panic!("crate の manifest が見つからない: {known}"));
        assert!(
            has_dev_dependency_on(text, ALLOC_COUNT_KIT),
            "仕掛けを dev-dependency として引いているはずの crate で検出できない: {known}"
        );
    }
}
