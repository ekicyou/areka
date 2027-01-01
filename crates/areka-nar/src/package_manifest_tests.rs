//! パッケージの `install.txt` の読みのテスト。

use super::{PackageManifest, is_package, parse_package};
use crate::error::{ManifestWarning, RefuseReason};

fn parse(text: &str) -> Result<PackageManifest, RefuseReason> {
    parse_package(text.as_bytes())
}

fn ignored(key: &str) -> ManifestWarning {
    ManifestWarning::IgnoredKey {
        key: key.to_owned(),
    }
}

#[test]
fn only_the_exact_value_package_is_a_package() {
    assert!(is_package(b"Type,package\n"));
    for other in ["type,ghost\n", "type,Package\n", "type,\n", "name,a\n"] {
        assert!(!is_package(other.as_bytes()), "{other:?}");
    }
}

#[test]
fn passes_without_a_directory() {
    let manifest = parse("charset,UTF-8\ntype,package\nname,詰め合わせ\nbootghost,emo2\n").unwrap();
    assert_eq!(
        manifest,
        PackageManifest {
            name: "詰め合わせ".to_owned(),
            bootghost: Some("emo2".to_owned()),
            warnings: Vec::new(),
        }
    );
}

#[test]
fn a_missing_or_empty_name_is_refused() {
    for text in ["type,package\n", "type,package\nname,\n"] {
        assert_eq!(
            parse(text),
            Err(RefuseReason::MissingRequiredKey { key: "name" }),
            "{text:?}"
        );
    }
}

#[test]
fn other_keys_are_kept_as_ignored_keys() {
    let manifest =
        parse("type,package\nname,a\nrefresh,1\ndirectory,x\nAccept,y\nballoon.directory,z\n")
            .unwrap();
    assert_eq!(
        manifest.warnings,
        ["accept", "balloon.directory", "directory", "refresh"].map(ignored)
    );
}

#[test]
fn an_empty_bootghost_is_not_given() {
    let manifest = parse("type,package\nname,a\nbootghost,\n").unwrap();
    assert_eq!(manifest.bootghost, None);
    assert_eq!(manifest.warnings, Vec::new());
}
