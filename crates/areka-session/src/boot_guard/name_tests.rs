use super::*;
use std::fs;
use std::os::windows::process::CommandExt;
use std::process::Command;
use temp_path_kit::TempPath;

const SID: &str = "S-1-5-21-7";

/// 置き場 `path` の 2 つの名前。
fn names(path: &Path) -> (String, String) {
    let names = guard_names(SID, 1, &settle(path));
    (names.mutex, names.pipe)
}

/// 在る置き場 `long-memory-folder\areka`。
fn fixture(label: &str) -> (TempPath, PathBuf) {
    let tmp = TempPath::under_target(label);
    let dir = tmp.child("long-memory-folder").join("areka");
    fs::create_dir_all(&dir).unwrap();
    (tmp, dir)
}

fn with_tail(path: &Path, tail: &str) -> PathBuf {
    format!("{}{tail}", path.display()).into()
}

fn verbatim(path: &Path) -> PathBuf {
    format!(r"\\?\{}", path.display()).into()
}

#[test]
fn the_hash_is_fnv1a_64() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn the_names_are_fixed_by_value() {
    let names = guard_names(SID, 3, Path::new(r"C:\areka\profile\areka"));

    assert_eq!(names.mutex, r"Local\areka-boot-guard-ab9da337bf190c72");
    assert_eq!(
        names.pipe,
        r"\\.\pipe\areka-boot-request-3-ab9da337bf190c72"
    );
}

#[test]
fn spellings_of_an_existing_folder_share_the_names() {
    let (_tmp, dir) = fixture("guard-name-spellings");
    let expected = names(&dir);

    for spelling in [
        dir.to_string_lossy().to_uppercase().into(),
        dir.to_string_lossy().to_lowercase().into(),
        dir.to_string_lossy().replace('\\', "/").into(),
        with_tail(&dir, r"\"),
        with_tail(&dir, "/"),
        verbatim(&dir),
        verbatim(&with_tail(&dir, r"\")),
        dir.join("..").join("areka"),
    ] {
        assert_eq!(names(&spelling), expected, "{}", spelling.display());
    }
}

#[test]
fn a_junction_shares_the_names_of_its_target() {
    let (tmp, dir) = fixture("guard-name-junction");
    let link = tmp.child("link");
    let out = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&link)
        .arg(dir.parent().unwrap())
        .output()
        .expect("cmd を起こせる");
    assert!(
        out.status.success() && link.exists(),
        "ジャンクションを作れない"
    );

    let existing = names(&link.join("areka"));
    let missing = names(&link.join("new"));
    fs::remove_dir(&link).unwrap();

    assert_eq!(existing, names(&dir));
    assert_eq!(missing, names(&dir.with_file_name("new")));
}

#[test]
fn a_short_name_shares_the_names_of_the_long_name() {
    let (_tmp, dir) = fixture("guard-name-short");
    let long = dir.parent().unwrap();
    let out = Command::new("cmd")
        .raw_arg(format!(
            r#"/d /c for %I in ("{}") do @echo %~sI"#,
            long.display()
        ))
        .output()
        .expect("cmd を起こせる");
    let short = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    assert!(short.is_dir(), "短い名前を読めない: {}", short.display());
    if short.file_name() == long.file_name() {
        println!("skipped: this drive makes no short names");
        return;
    }

    assert_eq!(names(&short.join("areka")), names(&dir));
    assert_eq!(names(&short.join("new")), names(&long.join("new")));
}

#[test]
fn different_places_users_and_logon_sessions_get_different_names() {
    let (_tmp, dir) = fixture("guard-name-different");
    let settled = settle(&dir);
    let base = guard_names(SID, 1, &settled);

    let place = guard_names(SID, 1, &settle(&dir.with_file_name("areka2")));
    assert_ne!(place.mutex, base.mutex);
    assert_ne!(place.pipe, base.pipe);

    let user = guard_names("S-1-5-21-8", 1, &settled);
    assert_ne!(user.mutex, base.mutex);
    assert_ne!(user.pipe, base.pipe);

    // ミューテックスは `Local\` がログオンの画面ごとに分ける。
    let logon = guard_names(SID, 2, &settled);
    assert_eq!(logon.mutex, base.mutex);
    assert_ne!(logon.pipe, base.pipe);
}

#[test]
fn a_missing_folder_keeps_its_names_after_it_is_made() {
    let tmp = TempPath::under_target("guard-name-missing");
    let dir = tmp.child("profile").join("areka");
    let spellings = [dir.clone(), with_tail(&dir, r"\"), verbatim(&dir)];
    let before = spellings.each_ref().map(|path| names(path));
    fs::create_dir_all(&dir).unwrap();
    let after = spellings.each_ref().map(|path| names(path));

    assert_eq!(before, after);
    assert!(before.iter().all(|pair| *pair == before[0]));
}

#[test]
fn a_plain_file_and_a_place_below_it_get_names() {
    let tmp = TempPath::under_target("guard-name-file");
    let file = tmp.child("areka");
    fs::write(&file, "x").unwrap();

    assert_eq!(names(&file), names(&tmp.child("AREKA")));
    assert_eq!(names(&file.join("a")), names(&tmp.child("AREKA").join("A")));
    assert_ne!(names(&file), names(&file.join("a")));
}

#[test]
fn letter_case_is_folded_including_a_final_sigma() {
    let tmp = TempPath::under_target("guard-name-sigma");
    let expected = names(&tmp.child("ΟΔΟΣ"));

    assert_eq!(names(&tmp.child("οδος")), expected);
    assert_eq!(names(&tmp.child("οδοσ")), expected);
}

#[test]
fn a_drive_root_stays_a_root() {
    assert_eq!(settle(Path::new(r"C:\")), Path::new(r"C:\"));
}
