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
