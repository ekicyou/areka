//! 機械の種類の読み手・候補の並び・helper の置き場の兄弟テスト。

use std::path::{Path, PathBuf};

use shiori4_host::TargetArch;

use super::*;

fn pe(machine: u16) -> [u8; 6] {
    let mut p = [0u8; 6];
    p[..4].copy_from_slice(b"PE\0\0");
    p[4..].copy_from_slice(&machine.to_le_bytes());
    p
}

#[test]
fn x64_host_order_is_x64_then_plain() {
    assert_eq!(
        dll_candidates("shiori.dll", Some(TargetArch::X64)),
        ["shiori.x64.dll", "shiori.dll"]
    );
}

#[test]
fn arm64_host_order_is_arm64_x64_plain() {
    assert_eq!(
        dll_candidates("shiori.dll", Some(TargetArch::Arm64)),
        ["shiori.arm64.dll", "shiori.x64.dll", "shiori.dll"]
    );
}

#[test]
fn x86_host_returns_given_name_only() {
    assert_eq!(dll_candidates("shiori.dll", None), ["shiori.dll"]);
}

#[test]
fn image_machine_known_and_other_values() {
    let mz = b"MZ\0\0";
    assert_eq!(image_machine(mz, Some(pe(0x014c))), ImageMachine::X86);
    assert_eq!(image_machine(mz, Some(pe(0x8664))), ImageMachine::X64);
    assert_eq!(image_machine(mz, Some(pe(0xAA64))), ImageMachine::Arm64);
    assert_eq!(
        image_machine(mz, Some(pe(0x01c4))),
        ImageMachine::Other(0x01c4)
    );
}

#[test]
fn image_machine_not_pe_cases() {
    assert_eq!(
        image_machine(b"ZM\0\0", Some(pe(0x8664))),
        ImageMachine::NotPe
    );
    assert_eq!(image_machine(b"MZ\0\0", None), ImageMachine::NotPe);
    assert_eq!(
        image_machine(b"MZ\0\0", Some(*b"PX\0\0\x64\x86")),
        ImageMachine::NotPe
    );
    assert_eq!(image_machine(b"M", Some(pe(0x8664))), ImageMachine::NotPe);
}

#[test]
fn read_image_machine_reads_a_real_pe_and_reports_missing_file() {
    let exe = std::env::current_exe().unwrap();
    let want = match HOST_ARCH {
        Some(TargetArch::X64) => ImageMachine::X64,
        Some(TargetArch::Arm64) => ImageMachine::Arm64,
        None => ImageMachine::X86,
    };
    assert_eq!(read_image_machine(&exe).unwrap(), want);
    assert!(read_image_machine(&exe.with_extension("missing")).is_err());
}

#[test]
fn can_run_table() {
    use HelperArch::*;
    let x64 = Some(TargetArch::X64);
    let arm = Some(TargetArch::Arm64);
    assert!(can_run(x64, X86) && can_run(x64, X64) && !can_run(x64, Arm64));
    assert!(can_run(arm, X86) && can_run(arm, X64) && can_run(arm, Arm64));
    assert!(can_run(None, X86) && !can_run(None, X64) && !can_run(None, Arm64));
}

#[test]
fn in_dir_names_three_helpers_and_never_plain() {
    let dir = Path::new(r"C:\h");
    let set = HelperSet::in_dir(dir);
    for (arch, name) in [
        (HelperArch::X86, "shiori-host32-helper.x86.exe"),
        (HelperArch::X64, "shiori-host32-helper.x64.exe"),
        (HelperArch::Arm64, "shiori-host32-helper.arm64.exe"),
    ] {
        assert_eq!(HelperSet::file_name(arch), name);
        assert_eq!(set.path_for(arch), Some(dir.join(name).as_path()));
    }
}

#[test]
fn explicit_keeps_given_paths() {
    let x = PathBuf::from("x");
    let set = HelperSet::explicit(None, Some(x.clone()), None);
    assert_eq!(set.path_for(HelperArch::X64), Some(x.as_path()));
    assert_eq!(set.path_for(HelperArch::X86), None);
    assert_eq!(set.path_for(HelperArch::Arm64), None);
}

// process_host の試験も同じ道具を引く。そちらの非公開の mod を越えて借りないため、ここでも引く。
#[allow(clippy::duplicate_mod)]
#[path = "../tests/common/mod.rs"]
mod common;

const X64_HOST: Option<TargetArch> = Some(TargetArch::X64);

fn pe_file(dir: &Path, name: &str, machine: u16) -> PathBuf {
    let mut bytes = vec![0u8; 0x40];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());
    bytes.extend_from_slice(&pe(machine));
    raw_file(dir, name, &bytes)
}

fn raw_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

struct Ghost {
    root: common::TestRoot,
    helpers: HelperSet,
}

impl Ghost {
    fn new(name: &str) -> Self {
        let root = common::TestRoot::new(name);
        let hdir = root.path().join("helpers");
        std::fs::create_dir_all(&hdir).unwrap();
        let x86 = pe_file(&hdir, HelperSet::file_name(HelperArch::X86), 0x014c);
        let x64 = pe_file(&hdir, HelperSet::file_name(HelperArch::X64), 0x8664);
        let arm64 = pe_file(&hdir, HelperSet::file_name(HelperArch::Arm64), 0xAA64);
        Self {
            root,
            helpers: HelperSet::explicit(Some(x86), Some(x64), Some(arm64)),
        }
    }

    fn dir(&self) -> &Path {
        self.root.path()
    }

    fn x86_helper(&self) -> Option<PathBuf> {
        self.helpers
            .path_for(HelperArch::X86)
            .map(Path::to_path_buf)
    }

    fn select(&self, host: Option<TargetArch>) -> Result<Selection, SelectError> {
        select_for(host, self.dir(), "shiori.dll", &self.helpers)
    }
}

#[test]
fn select_prefers_suffixed_when_both_usable() {
    let g = Ghost::new("sel-both");
    pe_file(g.dir(), "shiori.x64.dll", 0x8664);
    pe_file(g.dir(), "shiori.dll", 0x014c);
    let s = g.select(X64_HOST).unwrap();
    assert_eq!(s.dll_name, "shiori.x64.dll");
    assert_eq!(s.arch, HelperArch::X64);
    assert_eq!(s.helper_exe, g.helpers.path_for(HelperArch::X64).unwrap());
    assert!(s.skipped.is_empty());
}

#[test]
fn select_helper_arch_follows_dll_machine() {
    let g = Ghost::new("sel-arch");
    pe_file(g.dir(), "shiori.dll", 0x8664);
    let s = g.select(X64_HOST).unwrap();
    assert_eq!(
        (s.dll_name.as_str(), s.arch),
        ("shiori.dll", HelperArch::X64)
    );

    let g = Ghost::new("sel-arch-arm");
    pe_file(g.dir(), "shiori.arm64.dll", 0xAA64);
    let s = g.select(Some(TargetArch::Arm64)).unwrap();
    assert_eq!(s.arch, HelperArch::Arm64);
    assert_eq!(s.helper_exe, g.helpers.path_for(HelperArch::Arm64).unwrap());
}

#[test]
fn select_plain_x86_dll_only_picks_x86_helper() {
    let g = Ghost::new("sel-x86");
    pe_file(g.dir(), "shiori.dll", 0x014c);
    let s = g.select(X64_HOST).unwrap();
    assert_eq!(s.dll_name, "shiori.dll");
    assert_eq!(s.arch, HelperArch::X86);
    assert_eq!(s.helper_exe, g.helpers.path_for(HelperArch::X86).unwrap());
}

#[test]
fn select_no_candidate_present_is_no_usable_candidate() {
    let g = Ghost::new("sel-none");
    match g.select(X64_HOST) {
        Err(SelectError::NoUsableCandidate { tried, skipped }) => {
            assert_eq!(tried, ["shiori.x64.dll", "shiori.dll"]);
            assert!(skipped.is_empty());
        }
        other => panic!("{other:?}"),
    }
}

fn assert_skipped_then_plain_x86(g: &Ghost, want: SkipReason) {
    pe_file(g.dir(), "shiori.dll", 0x014c);
    let s = g.select(X64_HOST).unwrap();
    assert_eq!(s.dll_name, "shiori.dll");
    assert_eq!(s.arch, HelperArch::X86);
    assert_eq!(s.skipped.len(), 1);
    assert_eq!(s.skipped[0].file, g.dir().join("shiori.x64.dll"));
    assert_eq!(s.skipped[0].why, want);
}

#[test]
fn select_skips_unknown_machine() {
    let g = Ghost::new("sel-unk");
    pe_file(g.dir(), "shiori.x64.dll", 0x01c4);
    let want = SkipReason::UnsupportedMachine(ImageMachine::Other(0x01c4));
    assert_skipped_then_plain_x86(&g, want);
}

#[test]
fn select_skips_non_pe() {
    let g = Ghost::new("sel-notpe");
    raw_file(g.dir(), "shiori.x64.dll", b"not a dll at all");
    let want = SkipReason::UnsupportedMachine(ImageMachine::NotPe);
    assert_skipped_then_plain_x86(&g, want);
}

#[test]
fn select_skips_truncated_as_unreadable() {
    for (n, cut) in [("sel-cut-dos", 0x20usize), ("sel-cut-pe", 0x43)] {
        let g = Ghost::new(n);
        let full = pe_file(g.dir(), "shiori.x64.dll", 0x8664);
        let bytes = std::fs::read(&full).unwrap();
        std::fs::write(&full, &bytes[..cut]).unwrap();
        pe_file(g.dir(), "shiori.dll", 0x014c);
        let s = g.select(X64_HOST).unwrap();
        assert_eq!(s.dll_name, "shiori.dll");
        assert_eq!(s.skipped.len(), 1, "{n}");
        assert_eq!(s.skipped[0].file, full);
        assert!(
            matches!(s.skipped[0].why, SkipReason::Unreadable(_)),
            "{n}: {:?}",
            s.skipped[0].why
        );
    }
}

#[test]
fn select_skips_arm64_on_x64_machine() {
    let g = Ghost::new("sel-arm-on-x64");
    pe_file(g.dir(), "shiori.x64.dll", 0xAA64);
    let want = SkipReason::CannotRunHere(HelperArch::Arm64);
    assert_skipped_then_plain_x86(&g, want);
}

#[test]
fn select_all_skipped_is_no_usable_candidate_with_skipped() {
    let g = Ghost::new("sel-allskip");
    pe_file(g.dir(), "shiori.x64.dll", 0xAA64);
    raw_file(g.dir(), "shiori.dll", b"text");
    match g.select(X64_HOST) {
        Err(SelectError::NoUsableCandidate { tried, skipped }) => {
            assert_eq!(tried, ["shiori.x64.dll", "shiori.dll"]);
            let whys: Vec<_> = skipped.iter().map(|s| s.why.clone()).collect();
            assert_eq!(
                whys,
                [
                    SkipReason::CannotRunHere(HelperArch::Arm64),
                    SkipReason::UnsupportedMachine(ImageMachine::NotPe),
                ]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn select_helper_missing_fails_without_next_candidate() {
    let mut g = Ghost::new("sel-hmiss");
    pe_file(g.dir(), "shiori.x64.dll", 0x8664);
    pe_file(g.dir(), "shiori.dll", 0x014c);
    let gone = g.dir().join("nowhere.exe");
    g.helpers = HelperSet::explicit(g.x86_helper(), Some(gone.clone()), None);
    match g.select(X64_HOST) {
        Err(SelectError::HelperMissing {
            file, arch, helper, ..
        }) => {
            assert_eq!(file, g.dir().join("shiori.x64.dll"));
            assert_eq!(arch, HelperArch::X64);
            assert_eq!(helper, Some(gone));
        }
        other => panic!("{other:?}"),
    }

    g.helpers = HelperSet::explicit(g.x86_helper(), None, None);
    assert!(matches!(
        g.select(X64_HOST),
        Err(SelectError::HelperMissing { helper: None, .. })
    ));
}

#[test]
fn select_helper_machine_mismatch_fails_without_next_candidate() {
    let mut g = Ghost::new("sel-hmis");
    pe_file(g.dir(), "shiori.x64.dll", 0x8664);
    pe_file(g.dir(), "shiori.dll", 0x014c);
    let wrong = pe_file(g.dir(), "wrong.exe", 0x014c);
    g.helpers = HelperSet::explicit(g.x86_helper(), Some(wrong.clone()), None);
    match g.select(X64_HOST) {
        Err(SelectError::HelperMachineMismatch {
            helper,
            expected,
            actual,
            skipped,
        }) => {
            assert_eq!(helper, wrong);
            assert_eq!(expected, HelperArch::X64);
            assert_eq!(actual, ImageMachine::X86);
            assert!(skipped.is_empty());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn select_public_entry_uses_host_arch() {
    let g = Ghost::new("sel-pub");
    pe_file(g.dir(), "shiori.dll", 0x014c);
    let s = select(g.dir(), "shiori.dll", &g.helpers).unwrap();
    assert_eq!(
        (s.dll_name.as_str(), s.arch),
        ("shiori.dll", HelperArch::X86)
    );
}
