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
    let folder: Vec<u16> = tmp.path().as_os_str().encode_wide().collect();
    let counted: Vec<u8> = std::iter::once(folder.len() as u16)
        .chain(folder)
        .flat_map(u16::to_le_bytes)
        .collect();
    assert!(bytes.windows(counted.len()).any(|w| w == counted));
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
