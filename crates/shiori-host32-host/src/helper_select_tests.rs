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
