//! 入れ先を守るかの判断と、World での読み方の試験。

use areka_user_data::PackageIdentity;

use super::*;

fn msix() -> PackageRun {
    PackageRun::Msix(PackageIdentity {
        full_name: "areka_1.0.0.0_x64__test".to_owned(),
        family_name: "areka_test".to_owned(),
    })
}

#[test]
fn only_a_writable_msix_run_seals_the_install_folder() {
    let exe = Path::new(r"C:\pkg\areka");
    let sealed = InstallSide::Sealed {
        dir: exe.to_path_buf(),
    };
    assert_eq!(side_from(&msix(), false, Some(exe)), sealed);
    assert_eq!(side_from(&msix(), true, Some(exe)), InstallSide::Open);
    for readonly in [false, true] {
        assert_eq!(
            side_from(&PackageRun::UNPACKAGED, readonly, Some(exe)),
            InstallSide::Open
        );
    }
}

#[test]
fn side_of_reads_the_resource_and_is_open_without_it() {
    let mut world = World::new();
    assert_eq!(side_of(&world), InstallSide::Open);
    let sealed = InstallSide::Sealed {
        dir: PathBuf::from(r"C:\pkg\areka"),
    };
    world.insert_resource(sealed.clone());
    assert_eq!(side_of(&world), sealed);
}
