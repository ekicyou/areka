//! 合成シェルの書き出しが、借りた面を画面と同じに描くこと、根を読むのは合成シェルのときだけで何も作らないこと。
//!
//! 合成シェルの書き出しはプロセスの読み取りだけの旗を立てるので、子のプロセスで走らせる。

use std::path::{Path, PathBuf};
use std::process::Command;

use areka_emo_atlas::WicDecoderArm;
use areka_emo_compose::{BindSet, ComposeMode, shell_bounds};
use areka_emo_present::OffscreenRenderer;
use areka_ghost::BasewareRoots;
use areka_parsers::shell::LenderId;
use areka_placement::DefaultSurfaces;
use areka_runtime::assets::{ShellAssets, build_shell_assets};
use areka_runtime::shell_locator::RootsShellLocator;
use areka_seriko::{DisplayCommand, MockSurfaceOutput, SerikoLoopConfig, spawn_seriko};
use areka_session::log_history;
use areka_session::readonly;
use dola::cue::test_support::carrier_cue;
use dola::cue::{CueCommand, CueSink, TalkCue};
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::offline_dump_test_support::{self as fixture, ShellSpec};
use super::{render, run};
use crate::cli::OfflineDumpRequest;

const SCENE_ENV: &str = "AREKA_OFFLINE_DUMP_CHILD";
const CODE_ENV: &str = "AREKA_OFFLINE_DUMP_CHILD_CODE";
const EVERY_SURFACE: &str = "0-4294967295";
/// 相手から直に借りる面。
const BORROWED: [u32; 4] = [
    fixture::RUNONCE,
    fixture::ALWAYS,
    fixture::NEGATIVE,
    fixture::BIND,
];
/// `--dump-bind` の値と、画面へ送る同じ操作の `\![bind]`。相手の `acc` には a と b が、自前には b だけが在る。
const DRESSES: [(Option<&str>, &[[&str; 3]]); 3] = [
    (None, &[]),
    (Some("acc,__ALL__,0"), &[["acc", "", "0"]]),
    (
        Some("head,ribbon;acc,a,0"),
        &[["head", "ribbon", "1"], ["acc", "a", "0"]],
    ),
];

/// 着せ替えと、色空間の宣言を持つ相手のシェル。
fn lender(folder: &str) -> ShellSpec<'_> {
    ShellSpec {
        descript: &[
            "areka.colorspace,linear",
            "sakura.bindgroup20.name,head,hat",
            "sakura.bindgroup20.default,1",
            "sakura.bindgroup21.name,head,ribbon",
            "sakura.bindgroup30.name,acc,a",
            "sakura.bindgroup30.default,1",
            "sakura.bindgroup31.name,acc,b",
            "sakura.bindgroup31.default,1",
            "sakura.bindoption0.group,head,mustselect",
            "sakura.bindoption1.group,acc,multiple",
        ],
        ..fixture::variety_shell(folder)
    }
}

/// `<root>\ghost\g` に、`lender` から借りる合成シェルを持つゴーストを置く。
fn composite_ghost(root: &Path) -> PathBuf {
    let ghost = root.join("ghost").join("g");
    let own = ShellSpec {
        folder: "master",
        descript: &[
            "sakura.bindgroup1.name,acc,b",
            "sakura.bindgroup1.default,1",
            "sakura.bindoption0.group,acc,multiple",
        ],
        surfaces: &[
            "surface50",
            "{",
            "element0,overlay,own.png,0,0",
            "}",
            "sakura.surface.alias",
            "{",
            "0,[lender:sakura.0]",
            "動,[lender:sakura.1]",
            "角,[lender:sakura.4]",
            "服,[lender:sakura.7]",
            "}",
        ],
        images: &[fixture::Solid {
            name: "own.png",
            width: 16,
            height: 8,
            rgba: [200, 100, 50, 255],
        }],
    };
    fixture::write_ghost(&ghost, Some(&["name,g"]), &[own]);
    ghost
}

/// 画面の資産。`store` は相手の在る根。
fn screen(ghost: &Path, store: &Path) -> ShellAssets {
    let roots = BasewareRoots::single(store.to_path_buf());
    build_shell_assets(
        ghost,
        None,
        &RootsShellLocator::new(move || roots),
        &[0],
        96,
        &DefaultSurfaces::builtin(),
        ComposeMode::U8,
        &WicDecoderArm::new().expect("WIC の工場が作れる"),
    )
    .unwrap_or_else(|e| panic!("画面の資産を組める: {e:?}"))
}

/// 画面の `\s[服]` と `\![bind]` の後の着せ替え。
fn worn_on_screen(assets: ShellAssets, commands: &[[&str; 3]]) -> BindSet {
    let config = SerikoLoopConfig {
        text_routing: assets.boxes.text_routing(),
        ..SerikoLoopConfig::disabled()
    };
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        assets.resolver,
        assets.static_binds,
        assets.bind_resolver,
        config,
        out,
    );
    let command = CueCommand::Emote { key: "服".into() };
    sink.emit(TalkCue {
        command,
        ..carrier_cue("0", "", &[])
    });
    for tokens in commands {
        sink.emit(carrier_cue("0", "bind", tokens));
    }
    sink.close().expect("Close を送れる");
    handle.join().expect("Close で正常終了する");
    let records = records.lock().unwrap();
    let last = records.iter().rev().find_map(|command| match command {
        DisplayCommand::Show { binds, .. } => Some(binds.clone()),
        _ => None,
    });
    last.expect("面が出る")
}

fn request(ghost: &Path, out: &Path, bind: Option<&str>) -> OfflineDumpRequest {
    OfflineDumpRequest {
        ghost_dir: Some(ghost.display().to_string()),
        surface_list: Some(EVERY_SURFACE.to_owned()),
        output_dir: Some(out.display().to_string()),
        error_log: Some(out.with_extension("csv").display().to_string()),
        bind: bind.map(str::to_owned),
        ..OfflineDumpRequest::default()
    }
}

/// 書き出された（面の番号, PNG のバイト列）。番号の順。
fn pictures(out: &Path) -> Vec<(u32, Vec<u8>)> {
    let mut pictures: Vec<(u32, Vec<u8>)> = std::fs::read_dir(out)
        .expect("書き出し先が在る")
        .map(|entry| {
            let path = entry.expect("書き出し先の項目").path();
            let id = (path.file_stem().and_then(|stem| stem.to_str()))
                .and_then(|stem| stem.strip_prefix(render::DEFAULT_PREFIX))
                .and_then(|id| id.parse().ok())
                .unwrap_or_else(|| panic!("面の PNG でない: {}", path.display()));
            (id, std::fs::read(&path).expect("PNG を読める"))
        })
        .collect();
    pictures.sort();
    pictures
}

/// `dir` の下の全部の相対の道と、ファイルの中身。
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(at) = open.pop() {
        for entry in std::fs::read_dir(&at).expect("木を読める") {
            let path = entry.expect("木の項目").path();
            let content = if path.is_dir() {
                open.push(path.clone());
                Vec::new()
            } else {
                std::fs::read(&path).expect("ファイルを読める")
            };
            found.push((path.strip_prefix(dir).unwrap().to_path_buf(), content));
        }
    }
    found.sort();
    found
}

#[test]
#[ignore = "親の試験が子のプロセスとして起こす"]
fn child_scene() {
    let Some(root) = std::env::var_os(SCENE_ENV).map(PathBuf::from) else {
        return;
    };
    let code: i32 = std::env::var(CODE_ENV).unwrap().parse().unwrap();
    log_history::init();
    for (n, (bind, _)) in DRESSES.into_iter().enumerate() {
        let out = root.join(format!("out/{n}"));
        let ghost = root.join("tree/ghost/g");
        assert_eq!(run(&request(&ghost, &out, bind)), code, "{bind:?}");
    }
}

/// `root` の `tree\` の合成シェルを子のプロセスで書き出し、`tree\` に何も足さず変えないことを確かめる。
fn dump_in_child(root: &TempPath, exe: &Path, env: &[(&str, &Path)], code: i32) {
    let before = tree(&root.child("tree"));
    let (_, module) = module_path!()
        .split_once("::")
        .expect("クレート名の後に道がある");
    let mut command = Command::new(exe);
    command
        .arg(format!("{module}::child_scene"))
        .args(["--exact", "--ignored", "--nocapture"])
        .env_remove("AREKA_ROOT")
        .env_remove("RUST_LOG")
        .env_remove(areka_user_data::PROFILE_DIR_ENV)
        .env_remove(areka_user_data::USER_ROOT_ENV)
        .env(SCENE_ENV, root.path())
        .env(CODE_ENV, code.to_string());
    for spec in &areka_session::roots::alias::ALIAS_SPECS {
        command.env_remove(spec.env);
    }
    for (name, value) in env {
        command.env(name, value);
    }
    let output = command.output().expect("子を起こせる");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("test result: ok. 1 passed"),
        "子が 1 件だけ通って終わっていない: {}\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        tree(&root.child("tree")) == before,
        "書き出しがフォルダを作ったか、中身を変えた"
    );
}

/// 書き出した絵が、面の番号も画素も画面と同じで、借りた面は相手だけを書き出した絵と同じ。
fn assert_same_as_the_screen(root: &TempPath, store: &Path) {
    let peer = fixture::build_ghost(
        "offline-composite-peer",
        Some(&["name,p"]),
        &[lender("master")],
    );
    let ghost = root.child("tree").join("ghost").join("g");
    let mut renderer = OffscreenRenderer::hardware().expect("描き手を作れる");
    for (n, (bind, commands)) in DRESSES.into_iter().enumerate() {
        let dumped = pictures(&root.child("out").join(n.to_string()));

        let assets = screen(&ghost, store);
        let (world, atlas) = (&assets.shells[0].emo_world, &assets.shells[0].atlas);
        let lenders = world.lenders().clone();
        let canvas = render::Canvas::from_bounds(shell_bounds(world, atlas));
        let binds = worn_on_screen(screen(&ghost, store), commands);
        let shown: Vec<(u32, Vec<u8>)> = world
            .surface_ids()
            .map(|id| {
                let table = &assets.loop_table;
                let png =
                    render::render_png(&mut renderer, world, atlas, table, &binds, 0, id, &canvas);
                (id, png.expect("画面の面を描ける"))
            })
            .collect();
        let ids = |of: &[(u32, Vec<u8>)]| of.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        assert_eq!(ids(&dumped), ids(&shown), "{bind:?}");
        for ((id, dumped), (_, shown)) in dumped.iter().zip(&shown) {
            assert!(dumped == shown, "{bind:?}: 面 {id} が画面と違う");
        }

        let out = peer.child(&format!("out-{n}"));
        let _window = log_history::hold();
        run(&request(peer.path(), &out, bind));
        let alone = pictures(&out);
        let mut borrowed = Vec::new();
        for (id, dumped) in &dumped {
            let Some((lender, number)) = lenders.lent(*id) else {
                continue;
            };
            assert_eq!(lender, LenderId(1));
            borrowed.push(number);
            let (_, alone) = alone.iter().find(|(id, _)| *id == number).unwrap();
            assert!(
                dumped == alone,
                "{bind:?}: 相手の面 {number} が単体の書き出しと違う"
            );
        }
        assert!(
            BORROWED.iter().all(|id| borrowed.contains(id)),
            "{borrowed:?}"
        );
    }
    // 着せ替えの 3 通りがどれも絵を変えている。
    let faces: Vec<_> = (0..DRESSES.len())
        .map(|n| pictures(&root.child("out").join(n.to_string())))
        .collect();
    assert!(faces[0] != faces[1] && faces[1] != faces[2] && faces[0] != faces[2]);
}

/// 相手の在る根を利用者の記憶から読んで借りる。書ける根のフォルダが無くても作らず、記憶も写さない。
#[test]
fn a_composite_dump_reads_the_roots_from_the_memory_and_creates_nothing() {
    let root = TempPath::under_target("offline-composite-memory");
    composite_ghost(&root.child("tree"));
    let store = root.child("tree").join("store");
    fixture::write_shell(&store, &lender("lender"));
    let beside = root.child("tree").join("exe");
    let profile = beside.join("profile").join("areka");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(
        profile.join("sylphya.toml"),
        format!(
            "format-version = 1\n[baseware]\nroots = '{}'\n",
            store.display()
        ),
    )
    .unwrap();
    let exe = beside.join("areka.exe");
    let own = std::env::current_exe().expect("試験の実行ファイルの道");
    std::fs::hard_link(&own, &exe)
        .or_else(|_| std::fs::copy(&own, &exe).map(drop))
        .expect("実行ファイルを置ける");

    let user_root = root.child("tree").join("user");
    dump_in_child(
        &root,
        &exe,
        &[(areka_user_data::USER_ROOT_ENV, &user_root)],
        0,
    );
    assert!(!user_root.exists());
    assert_same_as_the_screen(&root, &store);
}

/// 根の並びが決まらなければ `warn!` を 1 行残し、ゴーストのフォルダの 2 つ上を根にする。
#[test]
fn a_composite_dump_without_roots_warns_once_and_uses_the_folder_above_the_ghosts() {
    let root = TempPath::under_target("offline-composite-fallback");
    composite_ghost(&root.child("tree"));
    let store = root.child("tree");
    fixture::write_shell(&store, &lender("lender"));

    let nowhere = root.child("nowhere");
    let exe = std::env::current_exe().expect("試験の実行ファイルの道");
    dump_in_child(&root, &exe, &[("AREKA_ROOT", &nowhere)], 1);
    let csv = std::fs::read_to_string(root.child("out").join("0.csv")).expect("記録の CSV");
    assert_eq!(csv.lines().count(), 1, "{csv}");
    assert!(csv.contains("offline_dump_roots_undecided"), "{csv}");
    assert_same_as_the_screen(&root, &store);
}

/// 合成でないシェルの書き出しは根を読まず、読み取りだけの旗も立てない。
#[test]
fn an_ordinary_dump_never_reads_the_roots() {
    let root = fixture::build_ghost(
        "offline-ordinary-roots",
        Some(&["name,g"]),
        &[fixture::variety_shell("master")],
    );
    let _window = log_history::hold();
    let (_, events) = capture(|| run(&request(root.path(), &root.child("out"), None)));
    assert!(!pictures(&root.child("out")).is_empty());
    assert!(!readonly::is_on());
    let roots: Vec<_> = (events.iter())
        .filter(|e| {
            e.field_str("event")
                .is_some_and(|name| name.starts_with("offline_dump_roots"))
        })
        .collect();
    assert!(roots.is_empty(), "{roots:?}");
}
