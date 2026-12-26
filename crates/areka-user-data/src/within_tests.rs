use super::*;
use crate::test_support::junction;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use temp_path_kit::TempPath;

/// 在るフォルダ `long-package-folder\inside` と、名前の頭だけ同じ隣の `long-package-folder2`。
fn fixture(label: &str) -> (TempPath, PathBuf) {
    let tmp = TempPath::under_target(label);
    let pkg = tmp.child("long-package-folder");
    fs::create_dir_all(pkg.join("inside")).unwrap();
    fs::create_dir_all(tmp.child("long-package-folder2")).unwrap();
    (tmp, pkg)
}

#[test]
fn same_and_below_are_told_from_outside() {
    let (tmp, pkg) = fixture("ud-within-basic");

    assert!(is_same_or_below(&pkg, &pkg));
    assert!(is_same_or_below(&pkg.join("inside"), &pkg));
    assert!(!is_same_or_below(&pkg, &pkg.join("inside")));
    assert!(!is_same_or_below(&tmp.child("long-package-folder2"), &pkg));
}

#[test]
fn folders_that_do_not_exist_yet_are_compared() {
    let (tmp, pkg) = fixture("ud-within-missing");

    assert!(is_same_or_below(&pkg.join("new").join("deeper"), &pkg));
    assert!(!is_same_or_below(
        &tmp.child("long-package-folder3").join("new"),
        &pkg
    ));
    let missing = tmp.child("missing");
    assert!(is_same_or_below(&missing.join("new"), &missing));
}

#[test]
fn letter_case_is_ignored() {
    let (_tmp, pkg) = fixture("ud-within-case");
    let upper = pkg.with_file_name("LONG-PACKAGE-FOLDER");

    assert!(is_same_or_below(&upper.join("INSIDE"), &pkg));
    assert!(is_same_or_below(&upper.join("New"), &pkg.join("nEW")));
}

#[test]
fn relative_paths_are_read_from_the_current_folder() {
    let here = std::env::current_dir().unwrap();

    assert!(is_same_or_below(Path::new("src"), &here));
    assert!(is_same_or_below(&here.join("src"), Path::new("src")));
    assert!(is_same_or_below(Path::new(r"src\..\not-there"), &here));
    assert!(!is_same_or_below(
        Path::new(r"src\..\not-there"),
        Path::new("src")
    ));
    assert!(!is_same_or_below(Path::new(r"..\other"), &here));
}

#[test]
fn verbatim_paths_match_plain_paths() {
    let (_tmp, pkg) = fixture("ud-within-verbatim");
    let verbatim = |path: &Path| PathBuf::from(format!(r"\\?\{}", path.display()));

    assert!(is_same_or_below(&verbatim(&pkg.join("inside")), &pkg));
    assert!(is_same_or_below(&pkg.join("new"), &verbatim(&pkg)));
}

#[test]
fn verbatim_head_is_dropped_from_drive_and_unc_paths() {
    assert_eq!(
        without_verbatim_head(Path::new(r"\\?\C:\pkg")),
        Path::new(r"C:\pkg")
    );
    assert_eq!(
        without_verbatim_head(Path::new(r"\\?\UNC\server\share\pkg")),
        Path::new(r"\\server\share\pkg")
    );
    assert_eq!(
        without_verbatim_head(Path::new(r"\\server\share\pkg")),
        Path::new(r"\\server\share\pkg")
    );
}

#[test]
fn junctions_are_followed() {
    let (tmp, pkg) = fixture("ud-within-junction");
    let link = tmp.child("link");
    junction(&link, &pkg);

    let existing = is_same_or_below(&link.join("inside"), &pkg);
    let missing = is_same_or_below(&link.join("new"), &pkg);
    let reverse = is_same_or_below(&pkg.join("inside"), &link);
    fs::remove_dir(&link).unwrap();

    assert!(existing);
    assert!(missing);
    assert!(reverse);
}

#[test]
fn short_names_match_long_names() {
    let (_tmp, pkg) = fixture("ud-within-short");
    let out = std::process::Command::new("cmd")
        .raw_arg(format!(
            r#"/d /c for %I in ("{}") do @echo %~sI"#,
            pkg.display()
        ))
        .output()
        .expect("cmd を起こせる");
    let short = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    assert!(short.is_dir(), "短い名前を読めない: {}", short.display());
    if short.file_name() == pkg.file_name() {
        println!("skipped: this drive makes no short names");
        return;
    }

    assert!(is_same_or_below(&short.join("inside"), &pkg));
    assert!(is_same_or_below(&short.join("new"), &pkg));
    assert!(is_same_or_below(&pkg.join("inside"), &short));
}
