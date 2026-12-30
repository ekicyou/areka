//! 台本の開く系のタグと、起動で決めた説明書のファイルが、偽の OS に開く要求として届くまでを本物の部品で通す
//! テスト。
//!
//! 親（`runtime_boot_tests.rs`）と同じ組み方で emo2 検体を偽の SHIORI で起こし、`Leave` まで
//! 待ってから文脈（ゴーストの枠と開く口）を据え、本番の取り出しと、説明書を関連付けで開く口を 1 回ずつ呼び、送信端を落として
//! 開く処理（`serve`）をテストのスレッドで回す。偽物は SHIORI と OS の 2 つの端だけである。

use crate::ghost_seats_test_support::seat_for_test;
use std::ffi::OsString;
use std::path::PathBuf;

use super::*;
use crate::ghost_session::GhostSession;
use crate::ghost_switch_test_support::standard_script;
use crate::readme::os_port::{OsCall, Verb};
use crate::readme::{FakeOs, MENU_TAG, Opener, drain_readme_requests, open_from_world, serve};
use log_capture_kit::{LineFormat, capture_lines};

/// 台本が開く行き先。
const URL: &str = "https://example.invalid/a";
/// 外を開いてから区間に入って出る起動の台本（`Leave` が読み終わりの目印）。
const ON_BOOT: &str = r"\0\![open,browser,https://example.invalid/a]\![enter,nouserbreakmode]\![leave,nouserbreakmode]\e";

/// 1 回の通しの結果。
struct Run {
    /// 偽の OS が受けた呼び出し。
    calls: Vec<OsCall>,
    /// 開く 2 つの呼び出しの間だけ捕まえた記録の行。
    open_lines: Vec<String>,
    /// 検体の根の `readme.txt`。
    readme: PathBuf,
}

/// emo2 検体を起こし、台本の要求を本番の取り出しから偽の OS まで流す
/// （`remove_readme` なら起動の前に根の説明書の候補 `readme.txt`・`readme.md` を消す）。
fn run(remove_readme: bool) -> Run {
    let rig = rig();
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let root = sample.folder().to_path_buf();
    let readme = root.join("readme.txt");
    assert!(root.is_absolute(), "検体の根は絶対パス: {}", root.display());
    if remove_readme {
        std::fs::remove_file(&readme).expect("複製の readme.txt を消せる");
        std::fs::remove_file(root.join("readme.md")).expect("複製の readme.md を消せる");
    }
    let (backend, handle) = standard_script(ON_BOOT).build();
    let mut world = World::new();
    let inputs = emo2_inputs(&sample, backend);
    let (runtime, _) = boot_runtime(&mut world, inputs, &rig.sources, mpsc::channel().0, None)
        .expect("偽の SHIORI と emo2 検体で実行系が起きる");
    areka_input::seat_route::bind_pending_input(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );

    // 配送は 1 つの cue を全部の受け口へ配ってから次へ進むので、`Leave` の時点で要求は受信端に在る。
    signals_until_leave(&world, &runtime);

    // 本番では `ghost_session` と `register_readme_drain` が据える文脈（段ではない）。
    seat_for_test(&mut world, GhostSession::for_test(None, root.clone()));
    let (tx, rx) = mpsc::channel();
    world.insert_resource(Opener::from_sender(tx));
    let ((), open_lines) = capture_lines(LineFormat::LevelFields, || {
        drain_readme_requests(&mut world);
        open_from_world(&world, areka_placement::seat::GhostSeatId::FIRST, MENU_TAG);
    });
    world.remove_resource::<Opener>();
    let mut fake = FakeOs::default();
    serve(rx, &mut fake);

    shut_down("readme_script ghost shutdown", runtime, handle);
    drop(sample);
    Run {
        calls: fake.calls,
        open_lines,
        readme,
    }
}

/// 台本の行き先が偽の OS へちょうど 1 件届き、続けて開いた説明書は、根の `readme.txt` を開く形で 1 件届く。
#[test]
fn script_open_and_the_booted_readme_reach_the_fake_os_exactly_once() {
    let run = run(false);
    let opened: Vec<_> = run.calls.iter().map(|c| (c.file.clone(), c.verb)).collect();
    assert_eq!(
        opened,
        [
            (OsString::from(URL), Verb::Open),
            (OsString::from(run.readme.as_os_str()), Verb::Open),
        ]
    );
}

/// 説明書のファイルが無ければ `[readme]` の WARN を 1 行だけ残し、偽の OS へは台本の行き先しか届かない。
#[test]
fn the_booted_readme_without_the_file_warns_once_and_opens_nothing() {
    let run = run(true);
    let warns: Vec<_> = run
        .open_lines
        .iter()
        .filter(|l| l.starts_with("level=WARN") && l.contains("[readme]"))
        .collect();
    assert_eq!(warns.len(), 1, "開く呼び出しの行: {:?}", run.open_lines);
    assert!(
        warns[0].contains("readme_open_skipped_missing"),
        "{warns:?}"
    );
    let opened: Vec<_> = run.calls.iter().map(|c| c.file.clone()).collect();
    assert_eq!(opened, [OsString::from(URL)]);
}
