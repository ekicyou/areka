//! 背景の資産づくりと荷物の置き場のテスト。

use std::collections::BTreeSet;
use std::sync::mpsc::RecvError;

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, RPC_E_CHANGED_MODE};
use log_capture_kit::{LineFormat, capture_lines};

use super::*;
use crate::sample_test_support::emo2_balloon_root;

/// 失敗の記録の目印（`event = "switch_assets_failed"`）。
const FAILED_MARK: &str = "switch_assets_failed";

/// bake の WIC デコードに要る COM（MTA）へこのテストのスレッドを入れる。
fn enter_mta() {
    // SAFETY: 予約の引数は空のポインタ。初期化は解かずにスレッドの終わりまで持つ。
    let hr = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) };
    assert!(
        hr.is_ok() || hr == RPC_E_CHANGED_MODE,
        "COM の初期化に失敗: {hr:?}"
    );
}

/// 送れること: 背景のスレッドから UI へ渡す結果と、
/// seriko のスレッドの橋渡しが取り出す荷物・置き場が、線を越えて送れる形であることを
/// コンパイル時に固定する（どれかが `Send` でなくなるとここでビルドが止まる）。
#[test]
fn payload_and_results_can_cross_threads() {
    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}
    assert_send::<SwapBuilt>();
    assert_send::<SwitchBuildError>();
    assert_send::<Result<SwapBuilt, SwitchBuildError>>();
    assert_send::<SwapPayload>();
    assert_send::<SwapSlot>();
    assert_sync::<SwapSlot>();
}

/// シェル: 背景のスレッドが名前の先のシェルの資産・配置の値・位置の記憶を作って線で返す。
///
/// 検体は `R_POST_and_KOMAINU` に 2 つ目のシェル `second` を写したもの。写した先にだけ面 777 を
/// 置くので、名前を無視して既定のシェルを読む実装は赤になる。このテストのスレッドは COM を
/// 初期化しないので、背景のスレッドが初期化しなければ WIC のデコーダが作れず `Err` になる
/// （ただし同じプロセスの別スレッドが MTA を初期化していると暗黙の MTA で通り得る）。
#[test]
fn shell_build_runs_on_worker_and_returns_named_shell() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    rpost
        .add_shell_copy("master", "second", "second")
        .expect("2 つ目のシェルを写せるはず");
    let second_dir = rpost.folder().join("shell").join("second");
    std::fs::copy(
        second_dir.join("surface0000.png"),
        second_dir.join("surface0777.png"),
    )
    .expect("2 つ目のシェルにだけ面を足せるはず");

    let rx = spawn_switch_build(SwitchBuildRequest::Shell {
        ghost_root: rpost.folder().to_path_buf(),
        folder: "second".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    });
    let built = rx
        .recv()
        .expect("背景のスレッドは結果を 1 件送る")
        .expect("名前の先のシェルの資産づくりは成功する");

    let SwapBuilt::Shell {
        assets,
        source,
        balloon,
        declared,
        ..
    } = built
    else {
        panic!("シェルの依頼にはシェルの結果が返る");
    };
    assert_eq!(
        declared,
        BTreeSet::from([0, 1]),
        "前提: 検体は scope 0・1 のゴースト"
    );
    assert_eq!(
        assets.shells.iter().map(|s| s.scope).collect::<Vec<_>>(),
        vec![0, 1],
        "scope 0・1 の窓の依頼には scope 0・1 の面の表を作る"
    );
    assert!(
        assets.shell_source.is_some(),
        "結果は新しいシェルの面の表の元を持つ"
    );
    for scope_assets in &assets.shells {
        assert!(
            scope_assets.emo_world.surface(777).is_some(),
            "scope {} の World は名前の先のシェル（second）の面 777 を持つ",
            scope_assets.scope
        );
    }
    assert!(
        source.shell_dir.ends_with("second"),
        "配置の値は名前の先のシェルの descript.txt から読む: {:?}",
        source.shell_dir
    );
    assert_eq!(
        assets.author_dpi,
        source.shell_author_dpi(),
        "作者の DPI は新しいシェルの seriko.dpi（配置の値と同じ読み）"
    );
    // 走っているバルーン（emo2-kakukaku）の配置の値も、UI へ渡す前にここで読んである。
    assert_eq!(
        balloon.author_dpi,
        load_balloon_author_dpi(&emo2_balloon_root()),
        "バルーンの作者の DPI は走っているバルーンの dpi"
    );
    assert_eq!(
        balloon.windowpositions.keys().copied().collect::<Vec<_>>(),
        vec![0, 1],
        "windowposition は装着の全 scope ぶん読む"
    );
    let wp0 = balloon.windowpositions[&0].0;
    assert_eq!(
        (wp0.x(), wp0.y()),
        (Some(266), Some(-129)),
        "scope 0 は balloons0s.txt の windowposition"
    );
}

/// バルーン位置初期化の材料は起動とシェルの切り替えで同じ形・同じ値になる。
/// 起動の準備が置く材料と、同じシェルへ
/// 切り替えたときの資産づくりの結果から後始末が置く材料（descript の値＋走っているバルーンの
/// `windowposition`・作者の DPI）が等しい。
#[test]
fn default_basis_from_boot_equals_the_one_from_shell_switch() {
    enter_mta();
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    let work_area = areka_placement::resolver::RectPx {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    let boot = areka_placement::prepare_ghost_windows_with_work_area(
        rpost.folder(),
        &emo2_balloon_root(),
        work_area,
        Some(96),
    )
    .expect("起動の準備は成功する")
    .default_basis;
    let built = build_swap(&SwitchBuildRequest::Shell {
        ghost_root: rpost.folder().to_path_buf(),
        folder: "master".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    })
    .expect("同じシェルの資産づくりは成功する");
    let SwapBuilt::Shell {
        source, balloon, ..
    } = built
    else {
        panic!("シェルの依頼にはシェルの結果が返る");
    };
    assert!(
        !boot.balloon.windowpositions.is_empty(),
        "前提: 検体のバルーンは windowposition を持つ"
    );
    assert_eq!(
        boot,
        areka_placement::reset_pos::DefaultPlacementBasis {
            source,
            balloon,
            shiori_kv: Default::default(),
        },
        "起動で置く材料とシェルの切り替えで置く材料は同じシェルで等しい"
    );
}

/// バルーン: 背景のスレッドがバルーンの資産（scope ごとの文字の模型・背景色・アニメ表）を、
/// 依頼の列のスコープぶん作る（アニメ表も同じ列）。
#[test]
fn balloon_build_runs_on_worker_and_builds_every_scope() {
    let rx = spawn_switch_build(SwitchBuildRequest::Balloon {
        dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 2],
    });
    let built = rx
        .recv()
        .expect("背景のスレッドは結果を 1 件送る")
        .expect("emo2 のバルーンの資産づくりは成功する");

    let SwapBuilt::Balloon { assets, .. } = built else {
        panic!("バルーンの依頼にはバルーンの結果が返る");
    };
    assert_eq!(
        assets.balloons.iter().map(|b| b.scope).collect::<Vec<_>>(),
        vec![0, 2],
        "バルーンの資産は依頼の列のスコープぶん"
    );
    assert_eq!(
        assets.loop_tables.keys().copied().collect::<Vec<_>>(),
        vec![0, 2],
        "アニメ表も依頼の列のスコープぶん"
    );
}

/// シェル: 新しい descript の集まりと依頼の列の交わりのスコープだけ面の表と windowposition を作り、
/// 集まりを結果に載せる（集まりに無い依頼のスコープは作らない・依頼に無い集まりのスコープも作らない）。
#[test]
fn shell_build_covers_declared_scopes_that_were_requested() {
    enter_mta();
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    rpost
        .add_shell_copy("master", "second", "second")
        .expect("2 つ目のシェルを写せるはず");
    let descript = rpost
        .folder()
        .join("shell")
        .join("second")
        .join("descript.txt");
    let mut bytes = std::fs::read(&descript).expect("写したシェルの descript を読めるはず");
    bytes.extend_from_slice(b"\r\nchar2.balloon.offsetx,0\r\nchar3.balloon.offsetx,0\r\n");
    std::fs::write(&descript, bytes).expect("写したシェルの descript を書けるはず");

    let built = build_swap(&SwitchBuildRequest::Shell {
        ghost_root: rpost.folder().to_path_buf(),
        folder: "second".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1, 2, 5],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    })
    .expect("資産づくりは成功する");
    let SwapBuilt::Shell {
        assets,
        balloon,
        declared,
        ..
    } = built
    else {
        panic!("シェルの依頼にはシェルの結果が返る");
    };
    assert_eq!(
        declared,
        BTreeSet::from([0, 1, 2, 3]),
        "集まりは新しいシェルの descript から導く"
    );
    assert_eq!(
        assets.shells.iter().map(|s| s.scope).collect::<Vec<_>>(),
        vec![0, 1, 2],
        "面の表は集まりかつ依頼の列のスコープ"
    );
    assert_eq!(
        balloon.windowpositions.keys().copied().collect::<Vec<_>>(),
        vec![0, 1, 2],
        "windowposition も同じスコープ"
    );

    let narrowed = build_swap(&SwitchBuildRequest::Shell {
        ghost_root: rpost.folder().to_path_buf(),
        folder: "second".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    })
    .expect("資産づくりは成功する");
    let SwapBuilt::Shell { assets, .. } = narrowed else {
        panic!("シェルの依頼にはシェルの結果が返る");
    };
    assert_eq!(
        assets.shells.iter().map(|s| s.scope).collect::<Vec<_>>(),
        vec![0],
        "依頼に無いスコープは集まりにあっても作らない"
    );
}

/// 失敗の記録（`switch_assets_failed` の `error!`）の件数を数える。
fn count_failed(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|l| l.contains("level=ERROR") && l.contains(FAILED_MARK))
        .count()
}

/// 読めないフォルダ（名前の先のシェルが無い）: 失敗の型が返り、`switch_assets_failed` が 1 件。
///
/// 捕捉はテストのスレッドだけに効くので、背景のスレッドが走らせる本体 [`build_swap`] を
/// テストのスレッドで直に呼んで数える（線で返ることは下の `spawn` のテストが見る）。
#[test]
fn missing_shell_folder_fails_with_one_error() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    let request = SwitchBuildRequest::Shell {
        ghost_root: rpost.folder().to_path_buf(),
        folder: "no-such-shell".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    };

    let (result, lines) = capture_lines(LineFormat::LevelTargetFields, || build_swap(&request));
    assert!(
        matches!(result, Err(SwitchBuildError::Placement(_))),
        "名前の先が無いシェルは配置の値の読みで失敗する: {:?}",
        result.as_ref().err()
    );
    assert_eq!(count_failed(&lines), 1, "失敗の記録は 1 件: {lines:?}");

    let rx = spawn_switch_build(request);
    assert!(
        matches!(rx.recv(), Ok(Err(SwitchBuildError::Placement(_)))),
        "背景のスレッドからも失敗の型が線で返る"
    );
}

/// 復号できない画像（バルーンの面 0 が画像でない）: 失敗の型が返り、`switch_assets_failed` が 1 件。
#[test]
fn undecodable_balloon_image_fails_with_one_error() {
    enter_mta();
    // 壊れたバルーンは検体の複製の中に置く（複製と一緒に消える・`C:\` 直下に作らない）。
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    let broken = rpost.folder().join("broken-balloon");
    std::fs::create_dir(&broken).expect("壊れたバルーンのフォルダを作れるはず");
    std::fs::write(broken.join("balloons0.png"), b"not a png").expect("壊れた面を書けるはず");
    std::fs::write(broken.join("balloonk0.png"), b"not a png").expect("壊れた面を書けるはず");
    let request = SwitchBuildRequest::Balloon {
        dir: broken,
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
    };

    let (result, lines) = capture_lines(LineFormat::LevelTargetFields, || build_swap(&request));
    assert!(
        matches!(
            result,
            Err(SwitchBuildError::Assets(BootWiringError::Balloon(_)))
        ),
        "復号できない面はバルーンの資産づくりで失敗する: {:?}",
        result.as_ref().err()
    );
    assert_eq!(count_failed(&lines), 1, "失敗の記録は 1 件: {lines:?}");

    let rx = spawn_switch_build(request);
    assert!(
        matches!(
            rx.recv(),
            Ok(Err(SwitchBuildError::Assets(BootWiringError::Balloon(_))))
        ),
        "背景のスレッドからも失敗の型が線で返る"
    );
}

/// 復号できない画像（シェルの面 0 の画像が画像でない）: 起動なら読み飛ばして続けるところを、
/// 切替では差し替えの前の失敗として返し、`switch_assets_failed` が 1 件。
#[test]
fn undecodable_shell_image_fails_with_one_error() {
    enter_mta();
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    rpost
        .add_shell_copy("master", "second", "second")
        .expect("2 つ目のシェルを写せるはず");
    std::fs::write(
        rpost
            .folder()
            .join("shell")
            .join("second")
            .join("surface0000.png"),
        b"not a png",
    )
    .expect("壊れた面を書けるはず");
    let request = SwitchBuildRequest::Shell {
        ghost_root: rpost.folder().to_path_buf(),
        folder: "second".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    };

    let (result, lines) = capture_lines(LineFormat::LevelTargetFields, || build_swap(&request));
    assert!(
        matches!(result, Err(SwitchBuildError::ShellUndecodable { .. })),
        "復号できない面を持つシェルは資産づくりで失敗する: {:?}",
        result.as_ref().err()
    );
    assert_eq!(count_failed(&lines), 1, "失敗の記録は 1 件: {lines:?}");

    let rx = spawn_switch_build(request);
    assert!(
        matches!(
            rx.recv(),
            Ok(Err(SwitchBuildError::ShellUndecodable { .. }))
        ),
        "背景のスレッドからも失敗の型が線で返る"
    );
}

/// スレッドが倒れたら（結果を送らずに送り手が落ちたら）、受け手に「送り手が落ちた」が見える。
#[test]
fn worker_panic_is_seen_as_sender_gone() {
    let rx = spawn_build_worker(
        "areka-switch-assets",
        FAILED_MARK,
        || -> Result<SwapBuilt, SwitchBuildError> {
            panic!("資産づくりのスレッドが倒れた（テストの注入）")
        },
        || {},
    );
    assert_eq!(
        rx.recv().err(),
        Some(RecvError),
        "倒れたスレッドは結果を送らず、受け手は送り手が落ちたことを見る"
    );
}

/// 背景のスレッドは自分で MTA に入る: 閉包の中のアパートが明示の MTA でなければ（同じプロセスの
/// 別スレッドが立てた MTA に暗黙で乗っただけ・未初期化）閉包が倒れて受け手は送り手の切断を見る。
/// このスレッドが MTA を立てておくので、背景のスレッドが初期化しなければ暗黙の MTA に居て赤。
#[test]
fn worker_enters_the_mta_itself_instead_of_riding_an_implicit_one() {
    use crate::bindings::{
        APTTYPE, APTTYPE_MTA, APTTYPEQUALIFIER, APTTYPEQUALIFIER_NONE, CoGetApartmentType,
        CoUninitialize,
    };

    // SAFETY: このテストのスレッドを MTA に入れる。成功したときだけ最後に対で解く。
    let com = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) };
    let rx = spawn_build_worker(
        "areka-switch-assets",
        FAILED_MARK,
        || {
            let mut kind = APTTYPE::default();
            let mut qualifier = APTTYPEQUALIFIER::default();
            // SAFETY: 出力先は生きている局所変数。
            let got = unsafe { CoGetApartmentType(&mut kind, &mut qualifier) };
            assert_eq!(
                (got.ok().map_err(|e| e.code()), kind, qualifier),
                (Ok(()), APTTYPE_MTA, APTTYPEQUALIFIER_NONE),
                "背景のスレッドが自分で MTA に入っていない"
            );
            Err::<SwapBuilt, _>(SwitchBuildError::ShellUndecodable {
                shell_dir: PathBuf::new(),
                failures: Vec::new(),
            })
        },
        || {},
    );
    let received = rx.recv();
    if com.is_ok() {
        // SAFETY: 上の初期化が成功したときだけ対にして解く。
        unsafe { CoUninitialize() };
    }
    assert!(
        matches!(received, Ok(Err(SwitchBuildError::ShellUndecodable { .. }))),
        "閉包が倒れずに結果が届く"
    );
}

/// 裏のスレッドが測る差し替えの絵の元の大きさは、起動の採寸（キャラクターは既定の面・バルーンは面 0）と等しい。
#[test]
fn swap_measures_the_same_faces_as_boot() {
    enter_mta();
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    let ghost_root = rpost.folder().to_path_buf();
    let shell = build_swap(&SwitchBuildRequest::Shell {
        ghost_root: ghost_root.clone(),
        folder: "master".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    })
    .expect("シェルの資産づくりは成功する");
    let balloon = build_swap(&SwitchBuildRequest::Balloon {
        dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
    })
    .expect("バルーンの資産づくりは成功する");
    let SwapBuilt::Shell {
        source,
        natives: shell_natives,
        ..
    } = shell
    else {
        panic!("シェルの結果");
    };
    let SwapBuilt::Balloon {
        natives: balloon_natives,
        ..
    } = balloon
    else {
        panic!("バルーンの結果");
    };

    let booted = areka_placement::measure::measure_scope_sizes(
        &areka_emo_present::shell_locator::ShellSource::without_lenders(&source.shell_dir),
        &emo2_balloon_root(),
        &[0, 1],
        &read_default_surfaces(&source.ghost_kv),
        &|_| areka_placement::measure::MeasureScaling::IDENTITY,
    )
    .expect("起動の採寸は成功する")
    .natives;
    for scope in [0, 1] {
        assert_eq!(
            shell_natives.get(&scope),
            Some(&booted[&scope].char),
            "scope {scope}"
        );
        assert_eq!(
            balloon_natives.get(&scope),
            Some(&booted[&scope].balloon),
            "scope {scope}"
        );
    }
}
