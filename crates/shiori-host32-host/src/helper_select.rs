//! descript.txt の `shiori` の値から読む DLL と起こす helper を決める（機械の種類の読み手・候補の並び・helper の置き場）。

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use shiori4_host::{TargetArch, TargetOs};

/// 起こす helper の arch。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HelperArch {
    X86,
    X64,
    Arm64,
}

/// PE ヘッダの機械の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageMachine {
    X86,
    X64,
    Arm64,
    Other(u16),
    NotPe,
}

/// DOS の見出しと `e_lfanew` の先の 6 バイト（読めなければ None）から機械の種類を決める。純粋。
pub fn image_machine(dos_head: &[u8], pe_head: Option<[u8; 6]>) -> ImageMachine {
    let Some(pe) = pe_head else {
        return ImageMachine::NotPe;
    };
    if !dos_head.starts_with(b"MZ") || &pe[..4] != b"PE\0\0" {
        return ImageMachine::NotPe;
    }
    match u16::from_le_bytes([pe[4], pe[5]]) {
        0x014c => ImageMachine::X86,
        0x8664 => ImageMachine::X64,
        0xAA64 => ImageMachine::Arm64,
        other => ImageMachine::Other(other),
    }
}

/// ファイルの先頭だけを読んで機械の種類を返す（`e_lfanew` の先は seek する・DLL は読み込まない）。
pub fn read_image_machine(path: &Path) -> std::io::Result<ImageMachine> {
    let mut file = File::open(path)?;
    let mut dos = [0u8; 0x40];
    if read_up_to(&mut file, &mut dos)? < dos.len() {
        return Ok(ImageMachine::NotPe);
    }
    let e_lfanew = u32::from_le_bytes([dos[0x3C], dos[0x3D], dos[0x3E], dos[0x3F]]);
    file.seek(SeekFrom::Start(u64::from(e_lfanew)))?;
    let mut pe = [0u8; 6];
    let pe_head = (read_up_to(&mut file, &mut pe)? == pe.len()).then_some(pe);
    Ok(image_machine(&dos, pe_head))
}

fn read_up_to(file: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match file.read(&mut buf[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

/// 候補のファイル名の並び（上流の配布の決まりへ委ねる）。`host` が None なら渡された名前 1 つだけ。
pub fn dll_candidates(shiori_value: &str, host: Option<TargetArch>) -> Vec<String> {
    match host {
        Some(arch) => {
            shiori4_host::shiori_file_candidates(shiori_value, TargetOs::Windows, arch, true)
        }
        None => vec![shiori_value.to_string()],
    }
}

/// 今の機械（host）でその arch のプロセスを起こせるか。
pub const fn can_run(host: Option<TargetArch>, arch: HelperArch) -> bool {
    matches!(
        (host, arch),
        (_, HelperArch::X86)
            | (Some(_), HelperArch::X64)
            | (Some(TargetArch::Arm64), HelperArch::Arm64)
    )
}

/// 今のプロセスの arch（x86 のとき None）。
pub const HOST_ARCH: Option<TargetArch> = TargetArch::CURRENT;

/// 3 つの arch の helper の置き場。helper のファイル名の決まりはここだけが持つ。
#[derive(Debug, Clone, Default)]
pub struct HelperSet {
    x86: Option<PathBuf>,
    x64: Option<PathBuf>,
    arm64: Option<PathBuf>,
}

impl HelperSet {
    /// フォルダの中の `shiori-host32-helper.<arch>.exe` を置き場とする。
    pub fn in_dir(helper_dir: &Path) -> Self {
        let at = |arch| Some(helper_dir.join(Self::file_name(arch)));
        Self {
            x86: at(HelperArch::X86),
            x64: at(HelperArch::X64),
            arm64: at(HelperArch::Arm64),
        }
    }

    /// arch ごとの helper のファイル名。
    pub const fn file_name(arch: HelperArch) -> &'static str {
        match arch {
            HelperArch::X86 => "shiori-host32-helper.x86.exe",
            HelperArch::X64 => "shiori-host32-helper.x64.exe",
            HelperArch::Arm64 => "shiori-host32-helper.arm64.exe",
        }
    }

    /// 置き場を 1 つずつ渡す（試験用）。
    pub fn explicit(x86: Option<PathBuf>, x64: Option<PathBuf>, arm64: Option<PathBuf>) -> Self {
        Self { x86, x64, arm64 }
    }

    /// arch の helper の置き場。
    pub fn path_for(&self, arch: HelperArch) -> Option<&Path> {
        match arch {
            HelperArch::X86 => &self.x86,
            HelperArch::X64 => &self.x64,
            HelperArch::Arm64 => &self.arm64,
        }
        .as_deref()
    }
}

#[cfg(test)]
#[path = "helper_select_tests.rs"]
mod tests;
