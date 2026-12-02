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
    let dos_len = read_up_to(&mut file, &mut dos)?;
    if !dos.starts_with(b"MZ") {
        return Ok(ImageMachine::NotPe);
    }
    if dos_len < dos.len() {
        return Err(truncated());
    }
    let e_lfanew = u32::from_le_bytes([dos[0x3C], dos[0x3D], dos[0x3E], dos[0x3F]]);
    file.seek(SeekFrom::Start(u64::from(e_lfanew)))?;
    let mut pe = [0u8; 6];
    if read_up_to(&mut file, &mut pe)? < pe.len() {
        return Err(truncated());
    }
    Ok(image_machine(&dos, Some(pe)))
}

fn truncated() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "PE header is truncated")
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

/// 飛ばした候補 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub file: PathBuf,
    pub why: SkipReason,
}

/// 候補を飛ばした理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// ヘッダを読めない（開けない・途中で切れている）。
    Unreadable(String),
    /// 機械の種類が x86・x64・arm64 のどれでもない（PE でないを含む）。
    UnsupportedMachine(ImageMachine),
    /// 今の機械で起こせない arch（x64 の機械での arm64）。
    CannotRunHere(HelperArch),
}

/// 選んだ DLL と helper。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub dll_name: String,
    pub arch: HelperArch,
    pub helper_exe: PathBuf,
    /// 選んだ候補より前に飛ばした候補。
    pub skipped: Vec<Skipped>,
}

/// DLL と helper を選べなかった理由。
#[derive(thiserror::Error, Debug)]
pub enum SelectError {
    /// 使える候補が 1 つも無い（どれも無い・在るものは全部飛ばした）。
    #[error("no usable SHIORI DLL among {tried:?} (skipped {skipped:?})")]
    NoUsableCandidate {
        tried: Vec<String>,
        skipped: Vec<Skipped>,
    },
    /// 選んだ DLL に合う arch の helper が置き場に無い。
    #[error("helper for {arch:?} not found at {helper:?} (dll {file:?})")]
    HelperMissing {
        file: PathBuf,
        arch: HelperArch,
        helper: Option<PathBuf>,
        skipped: Vec<Skipped>,
    },
    /// helper の実行ファイルの機械の種類が名前の arch と合わない。
    #[error("helper {helper:?} is {actual:?}, expected {expected:?}")]
    HelperMachineMismatch {
        helper: PathBuf,
        expected: HelperArch,
        actual: ImageMachine,
        skipped: Vec<Skipped>,
    },
}

/// `master_dir` の中から読む DLL と起こす helper を選ぶ（ファイルの先頭を読むだけ・記録は出さない）。
pub fn select(
    master_dir: &Path,
    shiori_value: &str,
    helpers: &HelperSet,
) -> Result<Selection, SelectError> {
    select_for(HOST_ARCH, master_dir, shiori_value, helpers)
}

fn select_for(
    host: Option<TargetArch>,
    master_dir: &Path,
    shiori_value: &str,
    helpers: &HelperSet,
) -> Result<Selection, SelectError> {
    let tried = dll_candidates(shiori_value, host);
    let mut skipped = Vec::new();
    for name in &tried {
        let file = master_dir.join(name);
        let machine = match read_image_machine(&file) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                skipped.push(Skipped {
                    file,
                    why: SkipReason::Unreadable(e.to_string()),
                });
                continue;
            }
        };
        let Some(arch) = helper_arch(machine) else {
            skipped.push(Skipped {
                file,
                why: SkipReason::UnsupportedMachine(machine),
            });
            continue;
        };
        if !can_run(host, arch) {
            skipped.push(Skipped {
                file,
                why: SkipReason::CannotRunHere(arch),
            });
            continue;
        }
        let helper = helpers.path_for(arch).map(Path::to_path_buf);
        let Some(helper_exe) = helper.clone().filter(|p| p.is_file()) else {
            return Err(SelectError::HelperMissing {
                file,
                arch,
                helper,
                skipped,
            });
        };
        let actual = read_image_machine(&helper_exe).unwrap_or(ImageMachine::NotPe);
        if helper_arch(actual) != Some(arch) {
            return Err(SelectError::HelperMachineMismatch {
                helper: helper_exe,
                expected: arch,
                actual,
                skipped,
            });
        }
        return Ok(Selection {
            dll_name: name.clone(),
            arch,
            helper_exe,
            skipped,
        });
    }
    Err(SelectError::NoUsableCandidate { tried, skipped })
}

fn helper_arch(machine: ImageMachine) -> Option<HelperArch> {
    match machine {
        ImageMachine::X86 => Some(HelperArch::X86),
        ImageMachine::X64 => Some(HelperArch::X64),
        ImageMachine::Arm64 => Some(HelperArch::Arm64),
        ImageMachine::Other(_) | ImageMachine::NotPe => None,
    }
}

#[cfg(test)]
#[path = "helper_select_tests.rs"]
mod tests;
