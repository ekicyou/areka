//! シェル名つきの資産づくり（`build_boot_assets_with_shell`）のテスト。

// bake の WIC デコードに要る COM は、テストのプロセスの寿命の MTA（`crash_report_test_support`）が持つ。
use super::*;
use crate::sample_test_support::emo2_balloon_root;

/// 2 つ目のシェルにだけ置く面の番号（元のシェル `master` には無い）。
const ONLY_IN_SECOND: u32 = 777;

/// 名前を渡すと、その名のシェルの絵から資産を作る。名前なし（`build_boot_assets`）は
/// 既定のシェル（`master`）のままである。
///
/// 検体は `R_POST_and_KOMAINU`（面が `surfaceNNNN.png` の画像だけで定義される）。
/// `master` を `second` へ写し、写した先にだけ `surface0777.png` を置く。名前を無視して
/// 既定のシェルを読む実装は、面 777 を持たないので赤になる。
#[test]
fn named_shell_builds_assets_from_that_shells_pictures() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    rpost
        .add_shell_copy("master", "second", "second")
        .expect("2 つ目のシェルを写せるはず");
    let shell_root = rpost.folder().join("shell");
    std::fs::copy(
        shell_root.join("master").join("surface0000.png"),
        shell_root
            .join("second")
            .join(format!("surface{ONLY_IN_SECOND:04}.png")),
    )
    .expect("2 つ目のシェルにだけ面を足せるはず");

    // 較正: 名前なしは既定のシェル（master）を読み、面 777 を持たない。
    let default = build_boot_assets(rpost.folder(), &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("既定のシェルの資産づくりは成功する");
    assert!(
        default.shells[0].emo_world.surface(0).is_some(),
        "較正: 既定のシェルの World は面 0 を持つ"
    );
    assert!(
        default.shells[0]
            .emo_world
            .surface(ONLY_IN_SECOND)
            .is_none(),
        "較正: 既定のシェル（master）に面 777 は無い"
    );

    let named = build_boot_assets_with_shell(
        rpost.folder(),
        &emo2_balloon_root(),
        &[0, 1],
        96,
        96,
        Some("second"),
        &areka_emo_present::shell_locator::NoLocator,
        &areka_placement::DefaultSurfaces::builtin(),
        areka_emo_compose::ComposeMode::U8,
    )
    .expect("名前の先のシェルの資産づくりは成功する");
    assert_eq!(named.shells.len(), 2, "要求 scope 集合 [0,1] に 1:1 対応");
    for scope_assets in &named.shells {
        assert!(
            scope_assets.emo_world.surface(ONLY_IN_SECOND).is_some(),
            "scope {} の World は名前の先のシェル（second）の面 777 を持つ",
            scope_assets.scope
        );
    }
    assert!(
        named
            .loop_tables
            .balloon
            .keys()
            .copied()
            .eq(named.balloons.iter().map(|b| b.scope)),
        "バルーンの側は名前に関わらず scope ごとに作られる"
    );
}

/// 面が 1 つも無いシェルの失敗は、場所（シェルのフォルダ）をそのまま運び、利用者に出る文言が
/// 「シェルに面が 1 つも無い」になる（`surfaces.txt` が無い場合があるので、そのファイルの話にしない）。
#[test]
fn shell_without_any_surface_maps_to_shell_empty_with_folder_wording() {
    use areka_emo_present::shell_target::ShellLoadError;

    let folder = std::path::PathBuf::from(r"ghost\shell\master");
    let error = BootWiringError::from(ShellLoadError::Empty {
        path: folder.clone(),
    });
    let text = error.to_string();
    assert!(
        matches!(&error, BootWiringError::ShellEmpty { path } if *path == folder),
        "Empty は ShellEmpty へ写り、場所はシェルのフォルダのまま: {error:?}"
    );
    assert!(
        text.contains("シェルに面が 1 つも無い") && text.contains(r"ghost\shell\master"),
        "文言は面が 1 つも無いことを言い、フォルダを示す: {text}"
    );
    assert!(
        !text.contains("surfaces.txt"),
        "surfaces.txt が無い場合もあるので、そのファイルの話にしない: {text}"
    );
}

/// 合成シェル自身の崩れた着せ替えの行は、資産づくり 1 回で 1 行だけ記録する。
#[test]
fn a_composite_shells_broken_bindgroup_row_is_recorded_once() {
    let root = temp_path_kit::TempPath::under_target("composite-bind-once");
    let shell = root.path().join("shell").join("master");
    let master = root.path().join("ghost").join("master");
    for dir in [&shell, &master] {
        std::fs::create_dir_all(dir).expect("フォルダを作れる");
    }
    std::fs::write(master.join("descript.txt"), "charset,UTF-8\n").expect("ghost descript");
    std::fs::write(
        shell.join("descript.txt"),
        "charset,UTF-8\nsakura.bindgroup010.default,1\n",
    )
    .expect("shell descript");
    std::fs::write(
        shell.join("surfaces.txt"),
        "surface0\n{\n}\nsakura.surface.alias\n{\n10,[nobody:1]\n}\n",
    )
    .expect("surfaces.txt");
    let decoder = areka_emo_atlas::WicDecoderArm::new().expect("WIC の復号器を作れる");

    let (assets, lines) = log_capture_kit::capture(|| {
        build_shell_assets(
            root.path(),
            None,
            &areka_emo_present::shell_locator::NoLocator,
            &[0],
            96,
            &areka_placement::DefaultSurfaces::builtin(),
            areka_emo_compose::ComposeMode::U8,
            &decoder,
        )
    });
    assets.expect("合成シェルの資産を作れる");
    let broken = lines
        .iter()
        .filter(|line| format!("{line:?}").contains("番号が数字だけの形でない"))
        .count();
    assert_eq!(broken, 1, "{lines:?}");
}
