//! 最後に使った物の記憶の書き手・直読み・起動中の印・起動のシェルの決定論テスト。
//!
//! 確かめること: argv で決まった側は書かない・App の範囲の鍵を書かない・シェルの名が取れない記録は
//! 書かずに残す・1 つだけ書く書き手は他の鍵に触れない・起動中の印の消去と消せないときの警告・
//! 記憶のシェルは `shell/<名>/descript.txt` が在るときだけ使う。書き手は fake の置き場か、
//! ワークツリーの `target\` の下の一時の置き場へ書く。

use std::path::{Path, PathBuf};

use areka_ghost::BasewareRoot;
use areka_placement::test_support::CountingBackend;
use areka_runtime::last_skin::{record_last_balloon, record_last_shell};
use areka_runtime::spine::join_bounded;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistScope, ScopeRoots, SylphyaInit, load_scope, spawn_sylphya};
use areka_user_data::profile_areka_root;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::boot_resolve_tests::{assert_one_event, balloon_at, count_event, ghost_at, root};
use super::*;

fn balloon_argv() -> BalloonDecision {
    BalloonDecision {
        route: BalloonRoute::Argv,
        dir: PathBuf::from("/dev/balloon"),
        folder: None,
    }
}

fn ghost_argv() -> GhostDecision {
    GhostDecision {
        route: GhostRoute::Argv,
        dir: PathBuf::from("/dev/ghost"),
        folder: None,
    }
}

/// 読み戻した (App, Ghost, 捕捉したログ)。
type Loaded = (
    Vec<(PersistKey, String)>,
    Vec<(PersistKey, String)>,
    Vec<CapturedEvent>,
);

/// fake の置き場へ `seed` を Ghost スコープに置いてから `write` を実 publisher へ投函し、
/// barrier 後に App・Ghost の 2 スコープを読み戻す。2 つ目は書き手（アクター）が書いた回数。
fn write_and_load(
    seed: Vec<(PersistKey, String)>,
    write: impl FnOnce(&SylphyaPublisher),
) -> (Loaded, usize) {
    let counter = CountingBackend::new();
    let io = counter.backend();
    let roots = ScopeRoots {
        app: Some(PathBuf::from("/app")),
        ghost: Some(PathBuf::from("/g")),
        ..ScopeRoots::default()
    };
    if !seed.is_empty() {
        assert_eq!(
            areka_sylphya::save_scope(PersistScope::Ghost, &roots, &io, seed),
            PersistOutcome::Saved,
            "記憶の種を書けない"
        );
    }
    let seeded = counter.commit_count();
    let parts = spawn_sylphya(SylphyaInit::new(roots.clone(), io.clone()));
    let ((), events) = capture(|| write(&parts.publisher));
    parts
        .publisher
        .barrier()
        .expect("アクターが生きている間は barrier が返る");
    let app = load_scope(PersistScope::App, &roots, &io);
    let ghost_scope = load_scope(PersistScope::Ghost, &roots, &io);
    parts.publisher.close();
    join_bounded("sylphya", parts.handle).expect("記憶の書き手が panic せずに終わる");
    ((app, ghost_scope, events), counter.commit_count() - seeded)
}

/// `record` を投函して読み戻す（前から在る記憶なし）。
fn record_and_load(ghost: &GhostDecision, balloon: &BalloonDecision, shell: &str) -> Loaded {
    write_and_load(vec![], |p| {
        LastUsed {
            ghost,
            balloon,
            shell_folder: shell,
        }
        .record(p)
    })
    .0
}

fn entry(key: PersistKey, value: &str) -> (PersistKey, String) {
    (key, value.to_owned())
}

/// argv 以外: Ghost に balloon と shell。App の範囲（最後のゴースト・印）には書かない（名簿だけが書く）。
#[test]
fn record_writes_ghost_scope_only_never_app_keys() {
    let root = root();
    let g = ghost_at(&root, GhostRoute::Memory, "emo2");
    let b = balloon_at(&root, BalloonRoute::Companion, "StayseeBalloon");
    let (app, ghost_scope, events) = record_and_load(&g, &b, "master");
    assert_eq!(app, vec![], "ゴーストの範囲の書き手が App の範囲に書いた");
    assert_eq!(
        ghost_scope,
        vec![
            entry(PersistKey::LastBalloon, "StayseeBalloon"),
            entry(PersistKey::LastShell, "master"),
        ]
    );
    assert_one_event(&events, "last_used_recorded", tracing::Level::INFO);
    assert_eq!(count_event(&events, "last_used_skipped_argv"), 0);
}

/// argv のゴースト: Ghost の balloon と shell は書かれる。
#[test]
fn record_argv_ghost_keeps_balloon_and_shell() {
    let root = root();
    let b = balloon_at(&root, BalloonRoute::Only, "b1");
    let (app, ghost_scope, events) = record_and_load(&ghost_argv(), &b, "alt");
    assert_eq!(app, vec![], "App の記憶を書き換えない");
    assert_eq!(
        ghost_scope,
        vec![
            entry(PersistKey::LastBalloon, "b1"),
            entry(PersistKey::LastShell, "alt"),
        ]
    );
    assert_eq!(count_event(&events, "last_used_skipped_argv"), 0);
    assert_one_event(&events, "last_used_recorded", tracing::Level::INFO);
}

/// argv のバルーン: Ghost の balloon だけ書かれない（ghost と shell は書く）。
#[test]
fn record_argv_balloon_skips_balloon_only() {
    let root = root();
    let g = ghost_at(&root, GhostRoute::Random, "g2");
    let (app, ghost_scope, events) = record_and_load(&g, &balloon_argv(), "master");
    assert_eq!(app, vec![]);
    assert_eq!(ghost_scope, vec![entry(PersistKey::LastShell, "master")]);
    assert_one_event(&events, "last_used_skipped_argv", tracing::Level::INFO);
}

/// 両方 argv: shell だけ書かれる。
#[test]
fn record_both_argv_writes_shell_only() {
    let (app, ghost_scope, events) = record_and_load(&ghost_argv(), &balloon_argv(), "master");
    assert_eq!(app, vec![]);
    assert_eq!(ghost_scope, vec![entry(PersistKey::LastShell, "master")]);
    assert_eq!(count_event(&events, "last_used_skipped_argv"), 1);
}

/// シェルの置き場の末尾が取れない（`C:\`）: `error!` 1 件で 3 つとも書かず、書き手は 1 度も commit しない。
#[test]
fn record_last_used_without_shell_folder_writes_nothing() {
    let root = root();
    let g = ghost_at(&root, GhostRoute::Memory, "emo2");
    let b = balloon_at(&root, BalloonRoute::Memory, "b1");
    let ((app, ghost_scope, events), commits) = write_and_load(vec![], |p| {
        crate::boot_seam::record_last_used(p, Path::new(r"C:\"), &g, &b)
    });
    assert_eq!(
        (app, ghost_scope, commits),
        (vec![], vec![], 0),
        "シェルの名が取れないのに記憶を書いた（App・Ghost・commit の回数）"
    );
    assert_one_event(
        &events,
        "last_used_shell_folder_missing",
        tracing::Level::ERROR,
    );
    assert_eq!(count_event(&events, "last_used_recorded"), 0);
}

/// 直読みは boot と同じ場所を見る: 実 fs へ record したものを `read_last_*` で拾える。
/// 書かれていなければ無し。
#[test]
fn read_last_sees_what_record_wrote_on_real_fs() {
    let tmp = TempPath::new("boot-resolve-last-used");
    let app_dir = tmp.child("app-profile");
    let ghost_dir = tmp.child("ghost-a");
    assert_eq!(read_last_ghost(&app_dir), None);
    assert_eq!(read_last_balloon(&ghost_dir), None);

    let parts = spawn_sylphya(SylphyaInit::new(
        ScopeRoots {
            app: Some(app_dir.clone()),
            ghost: Some(profile_areka_root(&ghost_dir.join("ghost").join("master"))),
            ..ScopeRoots::default()
        },
        areka_sylphya::store::fs_backend(),
    ));
    let root = root();
    LastUsed {
        ghost: &ghost_at(&root, GhostRoute::Only, "a"),
        balloon: &balloon_at(&root, BalloonRoute::Default, "StayseeBalloon"),
        shell_folder: "master",
    }
    .record(&parts.publisher);
    parts.publisher.barrier().expect("barrier");
    parts.publisher.close();
    join_bounded("sylphya", parts.handle).expect("記憶の書き手が panic せずに終わる");

    assert_eq!(read_last_ghost(&app_dir), None, "App の範囲には書かない");
    assert_eq!(
        read_last_balloon(&ghost_dir).as_deref(),
        Some("StayseeBalloon")
    );
}

/// 最後の段の経路（フォルダ名の有無を問わない）: 前回のバルーンは書かず、シェルは書く。
///
/// # 非空虚性
/// 経路を `Memory` に替えると `LastBalloon` が書かれ、フォルダ名無しでは `last_used_folder_missing` が
/// 出て赤になる。
#[test]
fn record_last_resort_routes_skip_balloon_but_keep_shell() {
    let root = root();
    let g = ghost_at(&root, GhostRoute::Memory, "g2");
    let with_folder = |route| balloon_at(&root, route, "b1");
    let without_folder = |route| BalloonDecision {
        route,
        dir: PathBuf::from("/dev/balloon"),
        folder: None,
    };
    let cases = [
        ("Kept+folder", with_folder(BalloonRoute::Kept)),
        ("Kept-folder", without_folder(BalloonRoute::Kept)),
        (
            "DefaultGhost+folder",
            with_folder(BalloonRoute::DefaultGhost),
        ),
        (
            "DefaultGhost-folder",
            without_folder(BalloonRoute::DefaultGhost),
        ),
    ];
    for (label, b) in cases {
        let (app, ghost_scope, events) = record_and_load(&g, &b, "alt");
        assert_eq!(app, vec![], "{label}");
        assert_eq!(
            ghost_scope,
            vec![entry(PersistKey::LastShell, "alt")],
            "{label}: 前回のバルーンを書いた"
        );
        assert_one_event(
            &events,
            "last_used_skipped_last_resort",
            tracing::Level::INFO,
        );
        assert_eq!(
            count_event(&events, "last_used_folder_missing"),
            0,
            "{label}"
        );
        assert_eq!(count_event(&events, "last_used_skipped_argv"), 0, "{label}");
        assert_one_event(&events, "last_used_recorded", tracing::Level::INFO);
    }
}

/// 起動中の印の消去: 前の走りの印を消す（空文字＝無し）。最後のゴーストには触れない。
#[test]
fn session_mark_clear_removes_planted_mark() {
    let tmp = TempPath::new("boot-resolve-session-mark");
    let app_dir = tmp.child("app-profile");
    seed_session_mark(&app_dir, "動いている子").expect("前の印を植える");
    let planted = read_session_mark(&app_dir);
    let (_, cleared) = capture(|| clear_session_mark(&app_dir));

    assert_eq!(
        (
            planted,
            read_session_mark(&app_dir),
            read_last_ghost(&app_dir)
        ),
        (Some("動いている子".to_owned()), None, None),
        "印の消去が崩れた（植えた後・消した後・最後のゴースト）"
    );
    assert_one_event(&cleared, "session_mark_cleared", tracing::Level::INFO);
}

/// 消せないとき（App の置き場の記憶のファイルが使えない）: `warn!` 1 件で戻り、成功の info は出ない。
#[test]
fn session_mark_clear_warns_once_when_it_cannot_write() {
    let tmp = TempPath::new("boot-resolve-session-mark-degraded");
    let app_dir = tmp.child("app-profile");
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::write(app_dir.join("sylphya.sqlite"), "not a database").unwrap();
    let roots = ScopeRoots {
        app: Some(app_dir.clone()),
        ..ScopeRoots::default()
    };
    // 前提の確認: この置き場への保存は本当に縮退する。
    assert!(matches!(
        areka_sylphya::save_scope(PersistScope::App, &roots, &fs_backend(), vec![]),
        PersistOutcome::Degraded(_)
    ));
    let (_, events) = capture(|| clear_session_mark(&app_dir));
    assert_one_event(&events, "session_mark_clear_degraded", tracing::Level::WARN);
    assert_eq!(count_event(&events, "session_mark_cleared"), 0);
}

/// 印の項目のフォルダ名: 決まりのフォルダ名、argv の決定はフォルダの末尾。
#[test]
fn running_folder_is_folder_or_dir_tail() {
    let root = root();
    assert_eq!(
        [
            running_folder(&ghost_at(&root, GhostRoute::Memory, "named")),
            running_folder(&ghost_argv()),
        ],
        ["named".to_owned(), "ghost".to_owned()]
    );
}

/// 印に書く名前: 目録の同じフォルダの descript の `name`、無ければフォルダ名。
#[test]
fn running_name_prefers_descript_name_then_folder() {
    let tmp = TempPath::new("boot-resolve-running-name");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    for (folder, descript) in [
        ("named", "charset,UTF-8\nname,名のある子\n"),
        ("nameless", "charset,UTF-8\n"),
    ] {
        let master = root.ghost_dir(folder).join("ghost").join("master");
        std::fs::create_dir_all(&master).unwrap();
        std::fs::write(master.join("descript.txt"), descript).unwrap();
    }
    assert_eq!(
        [
            running_name(&ghost_at(&root, GhostRoute::Memory, "named")),
            running_name(&ghost_at(&root, GhostRoute::Default, "nameless")),
            running_name(&ghost_at(&root, GhostRoute::Only, "missing")),
        ],
        [
            "名のある子".to_owned(),
            "nameless".to_owned(),
            "missing".to_owned()
        ],
        "印の名前が descript の name → フォルダ名の順でない（在る・name 無し・目録に無い）"
    );
}

// ------------------------------------------------ 1 つだけ書く書き手と起動のシェル

/// 前から在った Ghost スコープの 2 つの鍵を置いてから `write` を投函して読み戻す。
fn write_one_and_load(write: impl FnOnce(&SylphyaPublisher)) -> Loaded {
    let seed = vec![
        entry(PersistKey::LastBalloon, "old-balloon"),
        entry(PersistKey::LastShell, "old-shell"),
    ];
    write_and_load(seed, write).0
}

/// `get_log` が種別 `status` に分ける出所のまま出る。
fn assert_status_source(events: &[CapturedEvent], event: &str) {
    let targets: Vec<&str> = events
        .iter()
        .filter(|e| e.field_str("event") == Some(event))
        .map(|e| e.target.as_str())
        .collect();
    assert_eq!(targets, ["areka_session::boot_resolve"], "{event} の出所");
}

/// シェルの差し替えは `LastShell` だけ、バルーンの差し替えは `LastBalloon` だけを書く。
/// 他方の鍵と App スコープには触れない。
#[test]
fn single_key_writers_touch_only_their_key() {
    let (app, ghost_scope, events) = write_one_and_load(|p| record_last_shell(p, "second"));
    assert_eq!(app, vec![], "シェルの書き手が App に触れた");
    assert_eq!(
        ghost_scope,
        vec![
            entry(PersistKey::LastBalloon, "old-balloon"),
            entry(PersistKey::LastShell, "second"),
        ],
        "シェルの書き手がバルーンの記憶に触れた"
    );
    assert_one_event(&events, "last_shell_recorded", tracing::Level::INFO);
    assert_status_source(&events, "last_shell_recorded");
    assert_eq!(count_event(&events, "last_used_recorded"), 0);

    let (app, ghost_scope, events) = write_one_and_load(|p| record_last_balloon(p, "b2"));
    assert_eq!(app, vec![], "バルーンの書き手が App に触れた");
    assert_eq!(
        ghost_scope,
        vec![
            entry(PersistKey::LastBalloon, "b2"),
            entry(PersistKey::LastShell, "old-shell"),
        ],
        "バルーンの書き手がシェルの記憶に触れた"
    );
    assert_one_event(&events, "last_balloon_recorded", tracing::Level::INFO);
    assert_status_source(&events, "last_balloon_recorded");
    assert_eq!(count_event(&events, "last_used_recorded"), 0);
}

/// 実 fs の、起動と同じ置き場へ `record_last_shell` で書く（`read_last_shell` が拾う場所）。
fn remember_shell(ghost_dir: &Path, name: &str) {
    let parts = spawn_sylphya(SylphyaInit::new(
        ScopeRoots {
            ghost: Some(profile_areka_root(&ghost_dir.join("ghost").join("master"))),
            ..ScopeRoots::default()
        },
        areka_sylphya::store::fs_backend(),
    ));
    record_last_shell(&parts.publisher, name);
    parts.publisher.barrier().expect("barrier");
    parts.publisher.close();
    join_bounded("sylphya", parts.handle).expect("記憶の書き手が panic せずに終わる");
}

fn put_descript(dir: &Path, body: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("descript.txt"), body).unwrap();
}

/// 起動のシェル: 記憶なし → 既定（`None`・警告なし）・記憶の名の
/// `shell/<名>/descript.txt` が在る（隠しでも）→ その名・先が無い／descript が無い →
/// `warn!` 1 件で既定。
#[test]
fn decide_boot_shell_follows_memory_only_when_descript_exists() {
    let tmp = TempPath::new("boot-resolve-boot-shell");
    let ghost_dir = tmp.child("ghost-a");
    put_descript(&ghost_dir.join("shell").join("master"), "charset,UTF-8\n");
    put_descript(
        &ghost_dir.join("shell").join("second"),
        "charset,UTF-8\nname,隠れたシェル\nmenu,hidden\n",
    );
    std::fs::create_dir_all(ghost_dir.join("shell").join("nodesc")).unwrap();

    let (none, events) = capture(|| decide_boot_shell(None, &ghost_dir));
    assert_eq!((read_last_shell(&ghost_dir), none), (None, None));
    assert_eq!(count_event(&events, "boot_shell_missing"), 0);

    remember_shell(&ghost_dir, "second");
    let (found, events) = capture(|| decide_boot_shell(None, &ghost_dir));
    assert_eq!(read_last_shell(&ghost_dir).as_deref(), Some("second"));
    assert_eq!(found.as_deref(), Some("second"));
    assert_eq!(count_event(&events, "boot_shell_missing"), 0);

    for gone in ["gone", "nodesc"] {
        remember_shell(&ghost_dir, gone);
        let (missing, events) = capture(|| decide_boot_shell(None, &ghost_dir));
        assert_eq!(missing, None, "{gone} で既定に戻らない");
        assert_one_event(&events, "boot_shell_missing", tracing::Level::WARN);
    }
}

/// 壊れた記憶が `shell/` の外を指しても使わない（`..`・区切り・絶対パス・`.`）。
/// 外の先に descript.txt が実在していても `warn!` 1 件で既定。
#[test]
fn decide_boot_shell_rejects_names_outside_shell_dir() {
    let tmp = TempPath::new("boot-resolve-boot-shell-escape");
    let ghost_dir = tmp.child("ghost-a");
    let outside = tmp.child("outside");
    put_descript(&outside, "charset,UTF-8\n");
    put_descript(&ghost_dir.join("escape"), "charset,UTF-8\n");
    put_descript(
        &ghost_dir.join("shell").join("a").join("b"),
        "charset,UTF-8\n",
    );
    put_descript(&ghost_dir.join("shell"), "charset,UTF-8\n");
    let absolute = outside.to_string_lossy().into_owned();
    for bad in [
        "../escape",
        r"..\escape",
        "a/b",
        r"a\b",
        absolute.as_str(),
        ".",
    ] {
        remember_shell(&ghost_dir, bad);
        let (decided, events) = capture(|| decide_boot_shell(None, &ghost_dir));
        assert_eq!(decided, None, "{bad:?} を受け入れた");
        assert_one_event(&events, "boot_shell_missing", tracing::Level::WARN);
    }
}

fn shell_aliases(ghost: &str, dirs: &[&Path]) -> areka_ghost::BasewareRoots {
    areka_ghost::BasewareRoots::new(Vec::new()).with_aliases(areka_ghost::Aliases {
        shells: dirs
            .iter()
            .map(|dir| areka_ghost::ShellAlias {
                ghost: ghost.to_owned(),
                dir: dir.to_path_buf(),
            })
            .collect(),
        ..areka_ghost::Aliases::default()
    })
}

/// 起動のシェルはエイリアスを先に引く: 記憶の名前が当たれば先の絶対パス（`shell/` の下に同じ名前が
/// あっても）、当たらなければ今の検査。記憶が無ければ既定のシェル名のエイリアス。別のゴーストに
/// 結び付いた行は引かない。
#[test]
fn decide_boot_shell_prefers_shell_alias() {
    let tmp = TempPath::new("boot-resolve-boot-shell-alias");
    let ghost_dir = tmp.child("ghost-a");
    put_descript(&ghost_dir.join("ghost").join("master"), "charset,UTF-8\n");
    put_descript(&ghost_dir.join("shell").join("master"), "charset,UTF-8\n");
    put_descript(&ghost_dir.join("shell").join("dev"), "charset,UTF-8\n");
    put_descript(&ghost_dir.join("shell").join("local"), "charset,UTF-8\n");
    let dev = tmp.child("work").join("dev");
    let default = tmp.child("work").join("master");
    put_descript(&dev, "charset,UTF-8\n");
    put_descript(&default, "charset,UTF-8\n");
    let abs = |p: &Path| Some(p.to_string_lossy().into_owned());

    let roots = shell_aliases("ghost-a", &[&dev, &default]);
    let (none, events) = capture(|| decide_boot_shell(Some(&roots), &ghost_dir));
    assert_eq!(none, abs(&default));
    assert_eq!(count_event(&events, "boot_shell_missing"), 0);
    put_descript(
        &ghost_dir.join("ghost").join("master"),
        "charset,UTF-8\nseriko.defaultsurfacedirectoryname,dev\n",
    );
    assert_eq!(decide_boot_shell(Some(&roots), &ghost_dir), abs(&dev));

    remember_shell(&ghost_dir, "DEV");
    assert_eq!(decide_boot_shell(Some(&roots), &ghost_dir), abs(&dev));

    remember_shell(&ghost_dir, "local");
    assert_eq!(
        decide_boot_shell(Some(&roots), &ghost_dir).as_deref(),
        Some("local")
    );

    let other = shell_aliases("ghost-b", &[&dev, &default]);
    remember_shell(&ghost_dir, "dev");
    assert_eq!(
        decide_boot_shell(Some(&other), &ghost_dir).as_deref(),
        Some("dev")
    );
    assert_eq!(decide_boot_shell(None, &ghost_dir).as_deref(), Some("dev"));
}

/// 記憶の先が無いときも、既定のシェル名のエイリアスがあればそれで起動する（警告は今どおり 1 件）。
#[test]
fn decide_boot_shell_missing_memory_falls_back_to_default_alias() {
    let tmp = TempPath::new("boot-resolve-boot-shell-alias-missing");
    let ghost_dir = tmp.child("ghost-a");
    put_descript(&ghost_dir.join("ghost").join("master"), "charset,UTF-8\n");
    let default = tmp.child("work").join("master");
    put_descript(&default, "charset,UTF-8\n");
    let roots = shell_aliases("ghost-a", &[&default]);

    remember_shell(&ghost_dir, "gone");
    let (decided, events) = capture(|| decide_boot_shell(Some(&roots), &ghost_dir));
    assert_eq!(decided, Some(default.to_string_lossy().into_owned()));
    assert_one_event(&events, "boot_shell_missing", tracing::Level::WARN);
    assert_eq!(decide_boot_shell(None, &ghost_dir), None);
}

/// 組み直しと読み直しのシェルの欄: 今のシェルのフォルダがゴーストの中ならフォルダ名、エイリアスと
/// 最上位なら絶対パス、実行系が無ければ `None`。同じ名前のエイリアスが在っても探し直さない。
#[test]
fn running_shell_field_names_the_running_folder() {
    let tmp = TempPath::new("boot-resolve-running-shell-alias");
    let ghost_dir = tmp.child("ghost-a");
    let dev = tmp.child("work").join("dev");
    put_descript(&dev, "charset,UTF-8\n");
    let roots = shell_aliases("ghost-a", &[&dev]);
    let inner = ghost_dir.join("shell").join("dev");
    let top = tmp.child("shell").join("dev");
    let field = |roots, dir: &Path| running_shell_field(roots, &ghost_dir, Some(dir.to_owned()));
    let absolute = |dir: &Path| Some(dir.to_string_lossy().into_owned());

    for roots in [Some(&roots), None] {
        assert_eq!(field(roots, &dev), absolute(&dev));
        assert_eq!(field(roots, &inner).as_deref(), Some("dev"));
        assert_eq!(field(roots, &top), absolute(&top));
        assert_eq!(running_shell_field(roots, &ghost_dir, None), None);
    }
}

/// 起動の前の読み: App の範囲の鍵を、書いてある値と無い鍵に読み分ける。
#[test]
fn read_app_values_tells_stored_keys_from_missing_ones() {
    let tmp = TempPath::new("boot-resolve-app-values");
    let app_dir = tmp.child("app-profile");
    let keys = [
        PersistKey::AnimatedImageMaxFrames,
        PersistKey::AnimatedImageMaxPixels,
        PersistKey::AnimatedImageMaxTotalPixels,
    ];
    assert_eq!(read_app_values(&app_dir, &keys), vec![None, None, None]);

    let roots = ScopeRoots {
        app: Some(app_dir.clone()),
        ..ScopeRoots::default()
    };
    assert_eq!(
        areka_sylphya::save_scope(
            PersistScope::App,
            &roots,
            &fs_backend(),
            vec![
                (PersistKey::AnimatedImageMaxFrames, "512".to_owned()),
                (PersistKey::AnimatedImageMaxTotalPixels, "1000".to_owned()),
            ],
        ),
        PersistOutcome::Saved
    );
    assert_eq!(
        read_app_values(&app_dir, &keys),
        vec![Some("512".to_owned()), None, Some("1000".to_owned())]
    );
}
