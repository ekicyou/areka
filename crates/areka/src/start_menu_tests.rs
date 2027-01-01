//! ショートカットの読み書きが `target\` の下で往復し、失敗がどれも `Err` で返ること。

use super::*;
use std::os::windows::ffi::OsStrExt;
use temp_path_kit::TempPath;

/// 形の上では正しいが、何も指さない `.lnk`（見出しの 76 バイトだけ）。
fn link_without_target() -> Vec<u8> {
    let mut bytes = vec![
        0x4c, 0, 0, 0, 0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46,
    ];
    bytes.resize(76, 0);
    bytes
}

/// `.lnk` の中の文字列の形（字数の後に UTF-16 の字が続く）。
fn counted(text: &std::ffi::OsStr) -> Vec<u8> {
    let text: Vec<u16> = text.encode_wide().collect();
    std::iter::once(text.len() as u16)
        .chain(text)
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// 書いたショートカットを読むと、同じ exe と空の起動オプションが返る。
#[test]
fn written_link_reads_back_the_same_exe_without_arguments() {
    let tmp = TempPath::under_target("start-menu-round-trip");
    let (link, exe) = (tmp.child("areka.lnk"), tmp.child("areka.exe"));
    std::fs::write(&exe, b"").unwrap();
    on_sta(|| write_link(&link, &exe)).unwrap();
    assert_eq!(on_sta(|| read_link(&link)).unwrap(), (exe, OsString::new()));
}

/// 作業フォルダは exe のフォルダで、説明・起動オプション・アイコンは入らない。
#[test]
fn written_link_holds_only_the_exe_and_its_folder() {
    let tmp = TempPath::under_target("start-menu-fields");
    let (link, exe) = (tmp.child("areka.lnk"), tmp.child("areka.exe"));
    std::fs::write(&exe, b"").unwrap();
    on_sta(|| write_link(&link, &exe)).unwrap();

    let bytes = std::fs::read(&link).unwrap();
    let flags = u32::from_le_bytes(bytes[20..24].try_into().unwrap());
    const HAS_NAME: u32 = 0x04;
    const HAS_WORKING_DIR: u32 = 0x10;
    const HAS_ARGUMENTS: u32 = 0x20;
    const HAS_ICON_LOCATION: u32 = 0x40;
    assert_eq!(
        flags & (HAS_NAME | HAS_WORKING_DIR | HAS_ARGUMENTS | HAS_ICON_LOCATION),
        HAS_WORKING_DIR
    );
    let folder = counted(tmp.path().as_os_str());
    assert!(bytes.windows(folder.len()).any(|w| w == folder));
}

/// 指す先が空のショートカットは、読み込めても失敗になる。
#[test]
fn link_without_target_is_an_error() {
    let tmp = TempPath::under_target("start-menu-no-target");
    let link = tmp.child("areka.lnk");
    std::fs::write(&link, link_without_target()).unwrap();
    let error = on_sta(|| read_link(&link)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
}

/// 指す先の exe がフォルダごと無くなっても、元のパスが返る。
#[test]
fn link_to_a_vanished_exe_reads_the_original_path() {
    let tmp = TempPath::under_target("start-menu-vanished");
    let (link, folder) = (tmp.child("areka.lnk"), tmp.child("old"));
    let exe = folder.join("areka.exe");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(&exe, b"").unwrap();
    on_sta(|| write_link(&link, &exe)).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(on_sta(|| read_link(&link)).unwrap(), (exe, OsString::new()));
}

/// 空のファイル・別の形式の中身・途中から化けたショートカットは、どれも失敗になる。
#[test]
fn broken_link_is_an_error() {
    let tmp = TempPath::under_target("start-menu-broken");
    let (link, exe) = (tmp.child("areka.lnk"), tmp.child("areka.exe"));
    std::fs::write(&exe, b"").unwrap();
    on_sta(|| write_link(&link, &exe)).unwrap();
    let noise: Vec<u8> = (0..1024u32)
        .map(|i| (i.wrapping_mul(0x9e37_79b9) >> 24) as u8)
        .collect();
    let mut scrambled = std::fs::read(&link).unwrap();
    scrambled.truncate(76);
    scrambled.extend(&noise);
    for (name, bytes) in [
        ("空", &b""[..]),
        ("文章", b"not a shortcut"),
        ("乱れたバイト", &noise),
        ("見出しの後が化けた物", &scrambled),
    ] {
        std::fs::write(&link, bytes).unwrap();
        let read = on_sta(|| read_link(&link));
        assert!(read.is_err(), "{name}: {read:?}");
    }
}

/// 起動オプションの手前で切れたショートカットを、起動オプションの無い物と取り違えない。
#[test]
fn link_cut_before_its_arguments_is_an_error() {
    let tmp = TempPath::under_target("start-menu-cut");
    let (link, exe) = (tmp.child("areka.lnk"), tmp.child("areka.exe"));
    std::fs::write(&exe, b"").unwrap();
    on_sta(|| write_link(&link, &exe)).unwrap();
    let plain = std::fs::read(&link).unwrap();
    let folder = counted(tmp.path().as_os_str());
    let after_folder = folder.len()
        + plain
            .windows(folder.len())
            .position(|w| w == folder)
            .unwrap();
    let mut whole = plain[..after_folder].to_vec();
    whole[20] |= 0x20;
    whole.extend(counted("--ghost emo2".as_ref()));
    whole.extend(&plain[after_folder..]);

    std::fs::write(&link, &whole).unwrap();
    assert_eq!(
        on_sta(|| read_link(&link)).unwrap(),
        (exe, "--ghost emo2".into())
    );
    for cut in [after_folder - folder.len(), after_folder, after_folder + 2] {
        std::fs::write(&link, &whole[..cut]).unwrap();
        let read = on_sta(|| read_link(&link));
        assert!(read.is_err(), "{cut} バイト: {read:?}");
    }
}

/// 場所の問い合わせは絶対パスを返す。
#[test]
fn programs_dir_is_absolute() {
    assert!(programs_dir().unwrap().is_absolute());
}

/// スレッドの中の panic は失敗として返り、次の呼び出しは動く。
#[test]
fn panic_on_the_sta_thread_becomes_an_error() {
    let result: io::Result<()> = on_sta(|| panic!("試験の panic"));
    assert!(result.is_err());
    assert_eq!(on_sta(|| Ok(7)).unwrap(), 7);
}

/// 起動オプション付きのショートカットを、利用者が作る物と同じ口で書く。
fn write_link_with_arguments(path: &Path, exe: &Path, arguments: &str) {
    on_sta(|| {
        let link = shell_link()?;
        let file: IPersistFile = link.cast()?;
        let path = HSTRING::from(path);
        // SAFETY: `link` と `file` は生きている口。渡す文字列は NUL で終わり、呼び出しの間ずっと生存する。
        unsafe {
            link.SetPath(&HSTRING::from(exe)).ok()?;
            link.SetArguments(&HSTRING::from(arguments)).ok()?;
            file.Save(Some(path.as_ptr()), false).ok()?;
        }
        Ok(())
    })
    .unwrap();
}

/// `tmp` を置き場とし、その中の実在する `areka.exe` を今の exe とする。
fn start_menu_in(tmp: &TempPath) -> StartMenuLink {
    let exe = tmp.child("areka.exe");
    std::fs::write(&exe, b"").unwrap();
    StartMenuLink {
        programs: tmp.path().to_path_buf(),
        exe,
    }
}

/// 無ければ「無い」、今の exe を指せば、その exe が消えた後も「今の exe」。
#[test]
fn state_tells_absent_and_the_current_exe() {
    let tmp = TempPath::under_target("start-menu-state-ours");
    let menu = start_menu_in(&tmp);
    assert_eq!(menu.path(), tmp.child("areka.lnk"));
    assert_eq!(menu.state().unwrap(), LinkState::Absent);

    on_sta(|| write_link(&menu.path(), &menu.exe)).unwrap();
    assert_eq!(menu.state().unwrap(), LinkState::Ours);
    std::fs::remove_file(&menu.exe).unwrap();
    assert_eq!(menu.state().unwrap(), LinkState::Ours);
}

/// 置き場のフォルダが無いのも「無い」で、フォルダは作られない。
#[test]
fn state_without_the_folder_is_absent() {
    let tmp = TempPath::under_target("start-menu-state-no-folder");
    let menu = StartMenuLink {
        programs: tmp.child("missing"),
        ..start_menu_in(&tmp)
    };
    assert_eq!(menu.state().unwrap(), LinkState::Absent);
    assert!(!menu.programs.exists());
}

/// 別の場所の `areka.exe` は、在っても無くなっていても同じに見分ける。
#[test]
fn state_tells_another_areka_even_after_it_vanished() {
    let tmp = TempPath::under_target("start-menu-state-other");
    let menu = start_menu_in(&tmp);
    let folder = tmp.child("old");
    let other = folder.join("areka.exe");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(&other, b"").unwrap();
    on_sta(|| write_link(&menu.path(), &other)).unwrap();
    assert_eq!(menu.state().unwrap(), LinkState::OtherAreka);
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(menu.state().unwrap(), LinkState::OtherAreka);
}

/// 別の名前のファイルと、起動オプションの付いた今の exe は「ほかの物」。
#[test]
fn state_tells_foreign_links() {
    let tmp = TempPath::under_target("start-menu-state-foreign");
    let menu = start_menu_in(&tmp);
    let other = tmp.child("other.exe");
    std::fs::write(&other, b"").unwrap();
    on_sta(|| write_link(&menu.path(), &other)).unwrap();
    assert_eq!(menu.state().unwrap(), LinkState::Foreign);

    write_link_with_arguments(&menu.path(), &menu.exe, "--ghost emo2");
    assert_eq!(
        on_sta(|| read_link(&menu.path())).unwrap(),
        (menu.exe.clone(), "--ghost emo2".into())
    );
    assert_eq!(menu.state().unwrap(), LinkState::Foreign);
}

/// でたらめなバイトと、在るかどうかを調べられない置き場は失敗になる。
#[test]
fn state_of_an_unreadable_link_is_an_error() {
    let tmp = TempPath::under_target("start-menu-state-broken");
    let menu = start_menu_in(&tmp);
    std::fs::write(menu.path(), b"not a shortcut").unwrap();
    assert!(menu.state().is_err());

    let unknown = StartMenuLink {
        programs: "a\0b".into(),
        ..menu
    };
    assert!(unknown.state().is_err());
}

/// 見分ける順は、起動オプション・今の exe・名前。綴りの大文字と小文字は区別しない。
#[test]
fn classify_compares_spelling_without_case() {
    let exe = Path::new(r"Z:\none\Areka\areka.exe");
    let renamed = Path::new(r"Z:\none\mascot.exe");
    for (target, has_args, exe, expected) in [
        (r"z:\NONE\areka\AREKA.EXE", false, exe, LinkState::Ours),
        (r"z:\NONE\areka\AREKA.EXE", true, exe, LinkState::Foreign),
        (r"Z:\none\MASCOT.exe", false, renamed, LinkState::Ours),
        (r"Z:\old\AREKA.exe", false, exe, LinkState::OtherAreka),
        (
            r"\\server\share\areka.exe",
            false,
            exe,
            LinkState::OtherAreka,
        ),
        (r"Z:\old\AREKA.exe", true, exe, LinkState::Foreign),
        (r"Z:\none\Areka\areka2.exe", false, exe, LinkState::Foreign),
        (r"Z:\areka.exe\other.exe", false, exe, LinkState::Foreign),
    ] {
        assert_eq!(
            classify(target.as_ref(), has_args, exe),
            expected,
            "{target} {has_args}"
        );
    }
}

/// `place` の後の資源と、残った warn の理由。
fn placed(
    programs: io::Result<PathBuf>,
    exe: Option<&Path>,
) -> (Option<StartMenuLink>, Vec<String>) {
    let mut world = World::new();
    let ((), events) = log_capture_kit::capture(|| place(&mut world, programs, exe));
    let reasons = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .map(|e| {
            assert_eq!(e.field_str("event"), Some("start_menu_unavailable"));
            e.field("reason").unwrap().to_owned()
        })
        .collect();
    (world.remove_resource(), reasons)
}

/// 置き場と exe の片方でも欠ければ、据えずに理由を 1 件だけ残す。
#[test]
fn place_needs_both_the_folder_and_the_exe() {
    let programs = || Ok(PathBuf::from(r"Z:\none\Programs"));
    let lost = || Err(io::Error::other("場所の試験の失敗"));
    let exe = Path::new(r"Z:\none\areka.exe");

    let (link, reasons) = placed(programs(), Some(exe));
    let link = link.unwrap();
    assert_eq!(link.programs, programs().unwrap());
    assert_eq!(link.exe, exe);
    assert!(reasons.is_empty(), "{reasons:?}");

    for (programs, exe, why) in [
        (lost(), Some(exe), "場所の試験の失敗"),
        (programs(), None, "areka.exe"),
        (lost(), None, "場所の試験の失敗"),
    ] {
        let (link, reasons) = placed(programs, exe);
        assert!(link.is_none());
        assert_eq!(reasons.len(), 1, "{reasons:?}");
        assert!(reasons[0].contains(why), "{reasons:?}");
    }
}

/// 別の綴りで起動した exe も、読み直したショートカットと一致する綴りで据わる。
#[test]
fn place_spells_the_exe_as_the_link_reads_back() {
    let tmp = TempPath::under_target("start-menu-spelling");
    let folder = tmp.child("LongFolderName");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("areka.exe"), b"").unwrap();
    let started_as = tmp.child("LONGFOLDERNAME").join("AREKA.EXE");

    let (menu, _) = placed(Ok(tmp.path().to_path_buf()), Some(&started_as));
    let menu = menu.unwrap();
    assert!(
        menu.exe.ends_with(r"LongFolderName\areka.exe"),
        "{:?}",
        menu.exe
    );
    on_sta(|| write_link(&menu.path(), &menu.exe)).unwrap();
    assert_eq!(on_sta(|| read_link(&menu.path())).unwrap().0, menu.exe);
}

/// `\\?\` はドライブと共有でだけ外れ、共有は `\\` で始まる形に戻る。
#[test]
fn verbatim_prefix_is_removed_for_drives_and_shares() {
    for (path, expected) in [
        (r"\\?\C:\work\areka.exe", Some(r"C:\work\areka.exe")),
        (
            r"\\?\UNC\srv\share\bin\areka.exe",
            Some(r"\\srv\share\bin\areka.exe"),
        ),
        (r"\\?\Volume{0}\areka.exe", None),
        (r"C:\work\areka.exe", None),
    ] {
        // `Path` の比べは綴りの違いを吸収するので、文字で比べる。
        let plain = without_verbatim(path.as_ref()).map(PathBuf::into_os_string);
        assert_eq!(plain, expected.map(OsString::from), "{path}");
    }
}

/// フォルダの中身の名前。
fn names_in(folder: &Path) -> Vec<OsString> {
    let mut names: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    names
}

/// 置き場には何も無く、exe だけが別のフォルダに在る。
fn empty_start_menu(tmp: &TempPath) -> StartMenuLink {
    let programs = tmp.child("programs");
    std::fs::create_dir(&programs).unwrap();
    StartMenuLink {
        programs,
        ..start_menu_in(tmp)
    }
}

/// 別の場所の `areka.exe` を指すショートカットを置き、その中身を返す。
fn put_link_to_another_areka(tmp: &TempPath, menu: &StartMenuLink) -> Vec<u8> {
    let old = tmp.child("old");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("areka.exe"), b"").unwrap();
    on_sta(|| write_link(&menu.path(), &old.join("areka.exe"))).unwrap();
    assert_eq!(menu.state().unwrap(), LinkState::OtherAreka);
    std::fs::read(menu.path()).unwrap()
}

/// 登録すると置き場の中身は `areka.lnk` だけになり、外すと何も残らない。
#[test]
fn choose_registers_and_then_removes() {
    let tmp = TempPath::under_target("start-menu-choose-round-trip");
    let menu = empty_start_menu(&tmp);
    assert_eq!(menu.choose(false).unwrap(), LinkChange::Registered);
    assert_eq!(menu.state().unwrap(), LinkState::Ours);
    assert_eq!(names_in(&menu.programs), ["areka.lnk"]);

    assert_eq!(menu.choose(true).unwrap(), LinkChange::Removed);
    assert_eq!(menu.state().unwrap(), LinkState::Absent);
    assert!(names_in(&menu.programs).is_empty());
}

/// 前に途中で終わった登録の一時のファイルは、次の登録が片付ける。
#[test]
fn choose_clears_a_leftover_temp_file() {
    let tmp = TempPath::under_target("start-menu-choose-leftover");
    let menu = empty_start_menu(&tmp);
    std::fs::write(menu.programs.join("areka.lnk.tmp"), b"leftover").unwrap();
    assert_eq!(menu.choose(false).unwrap(), LinkChange::Registered);
    assert_eq!(menu.state().unwrap(), LinkState::Ours);
    assert_eq!(names_in(&menu.programs), ["areka.lnk"]);
}

/// 外そうとしたときにもう無ければ、それで済み、ファイルは作られない。
#[test]
fn choose_to_remove_a_vanished_link_is_done() {
    let tmp = TempPath::under_target("start-menu-choose-gone");
    let menu = empty_start_menu(&tmp);
    assert_eq!(menu.choose(true).unwrap(), LinkChange::AlreadyGone);
    assert!(names_in(&menu.programs).is_empty());
}

/// 別の場所の `areka.exe` は、在っても無くなっていても、登録なら書き替え、解除なら触らない。
#[test]
fn choose_rewrites_another_areka_but_never_removes_it() {
    let tmp = TempPath::under_target("start-menu-choose-other");
    let menu = empty_start_menu(&tmp);
    for vanished in [false, true] {
        let before = put_link_to_another_areka(&tmp, &menu);
        if vanished {
            std::fs::remove_dir_all(tmp.child("old")).unwrap();
        }
        let error = menu.choose(true).unwrap_err().to_string();
        assert!(error.contains("別の場所の areka.exe"), "{error}");
        assert_eq!(std::fs::read(menu.path()).unwrap(), before);

        assert_eq!(menu.choose(false).unwrap(), LinkChange::Rewritten);
        assert_eq!(menu.state().unwrap(), LinkState::Ours);
        assert_eq!(names_in(&menu.programs), ["areka.lnk"]);
    }
}

/// 別の名前の exe・起動オプション付きの今の exe・でたらめなバイトには、どちらの向きでも触らない。
#[test]
fn choose_leaves_foreign_and_unreadable_links_untouched() {
    let tmp = TempPath::under_target("start-menu-choose-foreign");
    let menu = empty_start_menu(&tmp);
    let other = tmp.child("other.exe");
    std::fs::write(&other, b"").unwrap();
    let untouched = |why: &str| {
        let before = std::fs::read(menu.path()).unwrap();
        for was_checked in [false, true] {
            let error = menu.choose(was_checked).unwrap_err().to_string();
            assert!(error.contains(why), "{was_checked}: {error}");
            assert_eq!(std::fs::read(menu.path()).unwrap(), before);
            assert_eq!(names_in(&menu.programs), ["areka.lnk"]);
        }
    };

    on_sta(|| write_link(&menu.path(), &other)).unwrap();
    untouched("areka の登録でない");
    write_link_with_arguments(&menu.path(), &menu.exe, "--ghost emo2");
    untouched("areka の登録でない");
    std::fs::write(menu.path(), b"not a shortcut").unwrap();
    untouched("読めない");
}

/// 一時のファイルを作れなければ元のショートカットは変わらず、消せない物が残ったことを 1 件残す。
#[test]
fn choose_keeps_the_link_when_the_temp_file_is_blocked() {
    let tmp = TempPath::under_target("start-menu-choose-blocked");
    let menu = empty_start_menu(&tmp);
    let before = put_link_to_another_areka(&tmp, &menu);
    let temp = menu.programs.join("areka.lnk.tmp");
    std::fs::create_dir(&temp).unwrap();

    let (result, events) = log_capture_kit::capture(|| menu.choose(false));
    assert!(result.is_err());
    assert_eq!(std::fs::read(menu.path()).unwrap(), before);
    let left = log_capture_kit::events_named(&events, "start_menu_temp_left");
    assert_eq!(left.len(), 1, "{events:?}");
    assert_eq!(left[0].level, tracing::Level::WARN);
    assert_eq!(
        left[0].field("path"),
        Some(temp.display().to_string().as_str())
    );
    assert!(left[0].field("error").is_some_and(|e| !e.is_empty()));
}

/// 読み直して今の exe に見えない物は、付け替えずに一時のファイルごと捨てる。
#[test]
fn choose_discards_a_temp_file_that_reads_back_differently() {
    let tmp = TempPath::under_target("start-menu-choose-read-back");
    let menu = empty_start_menu(&tmp);
    let before = put_link_to_another_areka(&tmp, &menu);
    let menu = StartMenuLink {
        exe: tmp.child("old").join("..").join("areka.exe"),
        ..menu
    };
    let error = menu.choose(false).unwrap_err().to_string();
    assert!(error.contains("読み直す"), "{error}");
    assert_eq!(std::fs::read(menu.path()).unwrap(), before);
    assert_eq!(names_in(&menu.programs), ["areka.lnk"]);
}

/// 付け替えられなければ元のショートカットは変わらず、一時のファイルは残らない。
#[test]
fn choose_keeps_the_link_when_it_cannot_be_replaced() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let tmp = TempPath::under_target("start-menu-choose-held");
    let menu = empty_start_menu(&tmp);
    let before = put_link_to_another_areka(&tmp, &menu);
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(menu.path())
        .unwrap();
    assert_eq!(menu.state().unwrap(), LinkState::OtherAreka);
    assert!(menu.choose(false).is_err());
    drop(held);
    assert_eq!(std::fs::read(menu.path()).unwrap(), before);
    assert_eq!(names_in(&menu.programs), ["areka.lnk"]);
}

/// もう登録済みなら、書き直さずに済む。
#[test]
fn choose_to_register_twice_changes_nothing() {
    let tmp = TempPath::under_target("start-menu-choose-twice");
    let menu = empty_start_menu(&tmp);
    assert_eq!(menu.choose(false).unwrap(), LinkChange::Registered);
    let before = std::fs::read(menu.path()).unwrap();
    assert_eq!(menu.choose(false).unwrap(), LinkChange::AlreadyRegistered);
    assert_eq!(std::fs::read(menu.path()).unwrap(), before);
}

/// 置き場のフォルダが無ければ登録は失敗し、フォルダは作られず、片付けの記録も残らない。
#[test]
fn choose_without_the_folder_fails_and_does_not_create_it() {
    let tmp = TempPath::under_target("start-menu-choose-no-folder");
    let menu = StartMenuLink {
        programs: tmp.child("missing"),
        ..start_menu_in(&tmp)
    };
    let (result, events) = log_capture_kit::capture(|| menu.choose(false));
    assert!(result.is_err());
    assert!(!menu.programs.exists());
    assert!(log_capture_kit::events_named(&events, "start_menu_temp_left").is_empty());
}
