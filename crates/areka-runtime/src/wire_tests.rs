use super::*;
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use dola::cue::{CueCommand, CueSink, TalkCue};
use log_capture_kit::{ExpectField, capture, expect_one};
use temp_path_kit::TempPath;

/// 選びの種は抽選の種と別に引く: `wire_runtime` が使う
/// 3 つの種が互いに違う（同じ種だと抽選・選び・待ちが同じ列を引き、別にした意味が無い）。
#[test]
fn pick_and_draw_seeds_differ() {
    let (draw, pick, wait) = entropy_seeds();
    assert_ne!(draw, pick);
    assert_ne!(draw, wait);
    assert_ne!(pick, wait);
}

/// 取り違え防止の檻: `build_boot_assets` への隣接 `u16` 2 引数
/// （`shell_author_dpi`／`balloon_author_dpi`）が [`AuthorDpi`] の各フィールドと
/// **正しく対応**していることを、意図的に**異なる 2 値**で固定する。
///
/// 入れ替えは型検査を通り抜けるため、この檻だけが誤りを検出できる
/// （192 と 144 を入れ替えると両アサーションが落ちる）。
/// `wire_runtime` 本体は生の `u16` を触らず、この関数だけが位置引数へ落とす。
#[test]
fn build_boot_assets_for_pairs_shell_and_balloon_author_dpi() {
    // bake の WIC デコードに要る COM は、テストのプロセスの寿命の MTA（`crash_report_test_support`）が持つ。
    let assets = build_boot_assets_for(
        &emo2_root(),
        &emo2_balloon_root(),
        &[0, 1],
        AuthorDpi {
            shell: 192,
            balloon: 144,
        },
        None,
        &areka_emo_present::shell_locator::NoLocator,
        &DefaultSurfaces::builtin(),
        areka_emo_compose::ComposeMode::U8,
    )
    .expect("emo2 fixture の BootAssets 組立は成功する");

    assert_eq!(
        assets.shell_author_dpi, 192,
        "shell 引数には AuthorDpi::shell が渡る（balloon の 144 ではない）"
    );
    assert_eq!(
        assets.balloon_author_dpi, 144,
        "balloon 引数には AuthorDpi::balloon が渡る（shell の 192 ではない）"
    );
}

/// 存在しない ghost_root に対し `wire_runtime` は `wired=false`（帰結は呼び手が決める）を返し、
/// ghost／seriko ハンドルは `None` となる（実 sink 結線を成立させない決定分岐の檻）。
///
/// 素の `World::new()` で足りる。`build_boot_assets` が `resolve` 起点不在で早期 `Err` を返すため、
/// World には一切触れず、spawn_emo_text／spawn_seriko／boot へも到達しない（＝アクタースレッドを
/// 起こさない）ので決定論的に判定できる。起動の関数は届けば panic する関数を渡す（届かないことが主張）。
#[test]
fn wire_runtime_falls_back_to_unwired_on_missing_ghost_root() {
    let root = TempPath::under_target("wire-missing-root");
    let mut world = World::new();
    let inputs = RuntimeInputs {
        ghost_root: root.child("ghost-not-created"),
        balloon_root: root.child("balloon-not-created"),
        shiori: ShioriWiring::Helper {
            helper_dir: PathBuf::from("helper"),
        },
        ticker: TickerMode::Disabled,
        app_profile_dir: None,
        boot_origin: BootOrigin::Plain,
        roots: None,
    };

    let outcome = wire_runtime(
        &mut world,
        inputs,
        &[0, 1],
        AuthorDpi::DEFAULT,
        None,
        std::sync::mpsc::channel().0,
        None,
        &DefaultSurfaces::builtin(),
        |_, _, _, _, _| unreachable!("壊れた根で起動まで行った"),
    );

    assert!(
        !outcome.wired,
        "存在しない ghost_root では実 sink 結線は成立せず wired=false を返す"
    );
    assert!(
        outcome.ghost.is_none(),
        "不成立時は ghost ランタイムを起動しない（None）"
    );
    assert!(
        outcome.seriko.is_none(),
        "不成立時は seriko アクターを起こさない（None）"
    );
}

/// 実行系を起こす時点で、起動のスコープの面の集まりはもう seriko に届いている: 起動の関数が流した
/// 無い面の `\b` に警告が 1 件残り、在る面の `\b` には残らない。
#[test]
fn boot_balloon_faces_reach_seriko_before_the_first_script() {
    /// `\b[0]\b[99]` を流し、seriko が捌き終えて受け口を閉じるまで待ってから失敗で返す。
    fn script_then_fail(
        _: &mut World,
        _: RuntimeInputs,
        sources: &CueSinkSources,
        _: Sender<KanadeNotice>,
        _: Option<&str>,
    ) -> Result<(areka_ghost::GhostRuntime, BootKey), GhostBootError> {
        let mut sink = sources.surface.clone();
        for key in ["0", "99"] {
            sink.emit(TalkCue::scheduled(
                dola::TimePoint::ZERO,
                dola::TimeSpan::ZERO,
                ActorKey::from("0"),
                CueCommand::BalloonSurface { key: key.into() },
                dola::TimeSpan::ZERO,
            ));
        }
        while sink.close().is_ok() {
            std::thread::yield_now();
        }
        Err(GhostBootError::Mount(MountError::StartPointMissing {
            expected: PathBuf::new(),
        }))
    }

    let inputs = RuntimeInputs {
        ghost_root: emo2_root(),
        balloon_root: emo2_balloon_root(),
        shiori: ShioriWiring::Helper {
            helper_dir: PathBuf::from("helper"),
        },
        ticker: TickerMode::Disabled,
        app_profile_dir: None,
        boot_origin: BootOrigin::Plain,
        roots: None,
    };
    let (outcome, events) = capture(|| {
        wire_runtime(
            &mut World::new(),
            inputs,
            &[0, 1],
            AuthorDpi::DEFAULT,
            None,
            std::sync::mpsc::channel().0,
            None,
            &DefaultSurfaces::builtin(),
            script_then_fail,
        )
    });

    assert!(!outcome.wired);
    let missing: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("balloon_face_missing"))
        .map(|e| (e.level, e.field("scope"), e.field("face")))
        .collect();
    assert_eq!(
        missing,
        [(tracing::Level::WARN, Some("0"), Some("99"))],
        "無い面の警告はちょうど 1 件"
    );
}

/// emo2 のバルーンに、スコープ 2 の自分の系列（`balloonp2def0.png`）だけ壊れた絵を足したもの。
fn balloon_with_broken_scope2(root: &TempPath) -> PathBuf {
    let dir = root.child("balloon");
    std::fs::create_dir_all(&dir).expect("バルーンのフォルダ");
    for entry in std::fs::read_dir(emo2_balloon_root()).expect("検体のバルーン") {
        let path = entry.expect("一覧").path();
        if path.is_file() {
            std::fs::copy(&path, dir.join(path.file_name().unwrap())).expect("複写");
        }
    }
    std::fs::write(dir.join("balloonp2def0.png"), b"not a png").expect("壊れた絵");
    dir
}

/// 起動でスコープ 2 のバルーンを作れなければ、そのスコープだけをシェルとバルーンの両方から外し、
/// error を 1 件残して起動の資産づくりは続ける。
#[test]
fn boot_assets_drop_only_the_extra_scope_whose_balloon_fails() {
    let root = TempPath::under_target("wire-broken-scope2");
    let balloon = balloon_with_broken_scope2(&root);
    let (assets, events) = capture(|| {
        build_boot_assets_for(
            &emo2_root(),
            &balloon,
            &[0, 1, 2, 3],
            AuthorDpi::DEFAULT,
            None,
            &areka_emo_present::shell_locator::NoLocator,
            &DefaultSurfaces::builtin(),
            areka_emo_compose::ComposeMode::U8,
        )
    });
    let assets = assets.expect("スコープ 2 の失敗で起動の資産づくりは倒れない");

    let shells: Vec<u32> = assets.shells.iter().map(|s| s.scope).collect();
    let balloons: Vec<u32> = assets.balloons.iter().map(|b| b.scope).collect();
    assert_eq!(shells, [0, 1, 3]);
    assert_eq!(balloons, [0, 1, 3]);
    assert_eq!(
        assets
            .loop_tables
            .balloon
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [0, 1, 3]
    );
    let ev = expect_one(&events, "このスコープの窓を作らずに続ける");
    assert_eq!(ev.level, tracing::Level::ERROR, "{ev:?}");
    assert_eq!(ev.expect_field("scope"), "2");
}

/// スコープ 0・1 のバルーンを作れない失敗は今と同じく起動の資産づくり全体の失敗。
#[test]
fn boot_assets_still_fail_when_scope1_balloon_fails() {
    let root = TempPath::under_target("wire-broken-scope1");
    let balloon = balloon_with_broken_scope2(&root);
    std::fs::write(balloon.join("balloonk0.png"), b"not a png").expect("壊れた絵");
    let result = build_boot_assets_for(
        &emo2_root(),
        &balloon,
        &[0, 1, 2],
        AuthorDpi::DEFAULT,
        None,
        &areka_emo_present::shell_locator::NoLocator,
        &DefaultSurfaces::builtin(),
        areka_emo_compose::ComposeMode::U8,
    );
    assert!(matches!(result, Err(BootWiringError::Balloon(_))));
}

/// 名指しの既定の面の候補は、descript に書かれたスコープの候補と、書かれていないスコープ 2 以降の候補。
#[test]
fn naming_defaults_come_from_descript_default_surfaces() {
    let ghost_kv = areka_parsers::kv::parse_kv(
        "char2.seriko.defaultsurface,30
",
    );
    let defaults = crate::assets::naming_defaults(
        &areka_emo_compose::EmoWorld::build(&areka_parsers::shell::parse("")),
        &areka_placement::descript_window_keys::read_default_surfaces(&ghost_kv),
    );
    assert_eq!(
        defaults.written.get(&ActorKey::from("2".to_string())),
        Some(&vec![30, 10])
    );
    assert_eq!(defaults.others, vec![10]);
}

/// 合成シェルで起きたとき、`\p[2]` の既定の面はそのシェルの別名から引く（窓が無くても）。別名の無い 3 には
/// 出せる面が無く、警告が 1 件残る。
#[test]
fn a_composite_boot_hands_the_borrowed_first_surfaces_to_naming() {
    use crate::assets::composite_tests::{alias, fixture, surface};
    fn name_then_fail(
        _: &mut World,
        _: RuntimeInputs,
        sources: &CueSinkSources,
        _: Sender<KanadeNotice>,
        _: Option<&str>,
    ) -> Result<(areka_ghost::GhostRuntime, BootKey), GhostBootError> {
        let mut sink = sources.surface.clone();
        for scope in ["2", "3"] {
            sink.emit(dola::cue::test_support::carrier_cue(
                scope,
                areka_sakura::SCOPE_TAG_CARRIER,
                &[],
            ));
        }
        while sink.close().is_ok() {
            std::thread::yield_now();
        }
        Err(GhostBootError::Mount(MountError::StartPointMissing {
            expected: PathBuf::new(),
        }))
    }

    let fixture = fixture(&(surface(0, "p30") + &alias("char2", "10,[a:0]")));
    let inputs = RuntimeInputs {
        ghost_root: fixture.ghost(),
        balloon_root: emo2_balloon_root(),
        shiori: ShioriWiring::Helper {
            helper_dir: PathBuf::from("helper"),
        },
        ticker: TickerMode::Disabled,
        app_profile_dir: None,
        boot_origin: BootOrigin::Plain,
        roots: Some(fixture.roots()),
    };
    let (_, events) = capture(|| {
        wire_runtime(
            &mut World::new(),
            inputs,
            &[0, 1],
            AuthorDpi::DEFAULT,
            None,
            std::sync::mpsc::channel().0,
            Some("own"),
            &DefaultSurfaces::builtin(),
            name_then_fail,
        )
    });
    let missing: Vec<_> = events
        .iter()
        .filter(|e| e.message().contains("名指しの既定の面の候補"))
        .map(|e| (e.level, e.field("scope"), e.field("candidates")))
        .collect();
    assert_eq!(
        missing,
        [(tracing::Level::WARN, Some("3"), Some("[10]"))],
        "{events:?}"
    );
}
