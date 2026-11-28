//! バルーンの無い根を組む足場の口の檻。

use super::{BALLOON, FakeShiori, SwitchRig};

fn bare_rig() -> SwitchRig {
    SwitchRig::without_balloons(vec![("A", FakeShiori::ConnectFail)])
}

fn descript_name(dir: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(dir.join("descript.txt"))
        .expect("descript.txt は UTF-8")
        .lines()
        .find_map(|l| l.strip_prefix("name,").map(str::to_owned))
}

/// # 非空虚性
/// 根へ既定のバルーンを写すか、emo2 を中のバルーンごと写すと、在ってはならないフォルダが在って赤。
/// emo2 自体を写さないと descript.txt が無くて赤。
#[test]
fn the_bare_root_has_no_balloon_anywhere_but_keeps_the_default_ghost() {
    let rig = bare_rig();

    assert!(
        !rig.root.dir().join("balloon").exists(),
        "根の balloon\\ は無い"
    );
    let emo2 = rig.root.ghost_dir("emo2");
    assert!(
        emo2.join("ghost")
            .join("master")
            .join("descript.txt")
            .is_file(),
        "emo2 は写してある"
    );
    assert!(!emo2.join("balloon").exists(), "emo2 の中のバルーンは無い");
    assert!(rig.root.ghost_dir("A").join("ghost").is_dir(), "A も並ぶ");
}

/// # 非空虚性
/// 複製の口が写しの元に根の balloon\ を読むと、バルーンの無い根では読めずに panic で赤。
#[test]
fn the_balloon_copy_helpers_work_on_the_bare_root() {
    let rig = bare_rig();

    rig.add_balloon_copy("second", "二つ目");
    let inner = rig.add_ghost_balloon_copy("A", "inner", "中の");

    assert_eq!(
        descript_name(&rig.root.balloon_dir("second")).as_deref(),
        Some("二つ目")
    );
    assert_eq!(descript_name(&inner).as_deref(), Some("中の"));
    assert!(
        !rig.root.balloon_dir(BALLOON).exists(),
        "既定のバルーンは足さない"
    );
}
