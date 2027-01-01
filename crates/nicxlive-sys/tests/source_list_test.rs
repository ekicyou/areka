//! ビルドするソースの一覧と、上流の CMake の定義・同梱の木の突き合わせ。

#[path = "../build/sources.rs"]
mod sources;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use sources::{FP_STRICT, SOURCES, TAKEN_BY_SHIM};

fn upstream() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/nicxlive")
}

fn read_cmake(relative: &str) -> String {
    let text = fs::read_to_string(upstream().join(relative)).unwrap();
    text.lines()
        .map(|line| line.split('#').next().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

fn cpp_names(cmake: &str) -> BTreeSet<String> {
    cmake
        .split(|c: char| c.is_whitespace() || "\"();".contains(c))
        .filter(|word| word.ends_with(".cpp"))
        .map(|word| word.split_once("}/").map_or(word, |(_, path)| path))
        .map(str::to_owned)
        .collect()
}

fn set_of(list: &[&str]) -> BTreeSet<String> {
    let set: BTreeSet<String> = list.iter().map(|s| s.to_string()).collect();
    assert_eq!(set.len(), list.len(), "duplicate entry in a source list");
    set
}

fn walk_cpp(dir: &Path, found: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk_cpp(&path, found);
        } else if path.extension().is_some_and(|e| e == "cpp") {
            let relative = path.strip_prefix(upstream()).unwrap();
            found.insert(relative.to_str().unwrap().replace('\\', "/"));
        }
    }
}

#[test]
fn lists_match_the_upstream_cmake() {
    let mut expected = cpp_names(&read_cmake("CMakeLists.txt"));
    for entry in fs::read_dir(upstream().join("cmake")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if name.ends_with(".cmake") {
            expected.extend(cpp_names(&read_cmake(&format!("cmake/{name}"))));
        }
    }
    expected.retain(|path| !path.starts_with("tests/") && !path.starts_with("wasm/"));

    let built = set_of(SOURCES);
    let taken = set_of(TAKEN_BY_SHIM);
    assert!(built.is_disjoint(&taken));
    assert_eq!(
        built.union(&taken).cloned().collect::<BTreeSet<_>>(),
        expected
    );
}

#[test]
fn fp_strict_list_matches_the_upstream_options() {
    let cmake = read_cmake("CMakeLists.txt");
    let mut expected = BTreeSet::new();
    for command in cmake.split("\nset_").skip(1) {
        let (files, options) = command.split_once("COMPILE_OPTIONS").unwrap();
        let (options, _) = options.split_once("\")").unwrap();
        if options.contains("/fp:strict") {
            expected.extend(cpp_names(files));
        }
    }
    let imagefmt = read_cmake("cmake/NicxliveImagefmt.cmake");
    assert!(imagefmt.contains("target_compile_options(nicxlive_imagefmt PRIVATE /fp:strict)"));
    expected.extend(cpp_names(&imagefmt));

    let strict = set_of(FP_STRICT);
    assert_eq!(strict, expected);
    assert!(strict.is_subset(&set_of(SOURCES)));
}

#[test]
fn every_bundled_cpp_is_listed() {
    let mut bundled = BTreeSet::new();
    walk_cpp(&upstream(), &mut bundled);
    let mut listed = set_of(SOURCES);
    listed.extend(set_of(TAKEN_BY_SHIM));
    assert_eq!(bundled, listed);
}
