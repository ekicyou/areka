//! 説明書のファイルの決め方と在否の決定論テスト。
//!
//! 開く処理へは差し込んだ送り先（`Opener::from_sender`）で「何を渡したか」だけを見る。
//! 本物の OS を呼ぶテストは置かない。

use crate::ghost_seats_test_support::{seat_for_test, seat_slot_for_test};
use std::sync::mpsc::{self, Receiver, Sender};

use areka_parsers::package::README_NAMES;
use log_capture_kit::{LineFormat, capture_lines};
use temp_path_kit::TempPath;

use super::destination::Target;
use super::opener::{OpenJob, Opener};
use super::*;
use crate::ghost_session::GhostSession;
use areka_placement::seat::GhostSeatId;

/// 説明書の持ち物を World へ直に入れる（判断分岐だけを見るここでは結線 `wire_readme` を
/// 通さない）。送出端は要求を送るために返す。
fn wired(world: &mut World, path: PathBuf) -> Sender<ReadmeRequest> {
    wired_candidates(world, vec![path])
}

/// 候補の列で説明書の持ち物を入れる。
fn wired_candidates(world: &mut World, candidates: Vec<PathBuf>) -> Sender<ReadmeRequest> {
    let (tx, rx) = mpsc::channel::<ReadmeRequest>();
    put_in_seat_map(
        world,
        GhostSeatId::FIRST,
        ReadmeWiring {
            candidates,
            rx,
            missing_logged: Cell::new(false),
        },
    );
    tx
}

/// 置き場にゴーストを据え、開く処理の送り先を差し込む（受信端で「何を渡したか」を見る）。
fn with_opener(world: &mut World, ghost_dir: PathBuf) -> Receiver<OpenJob> {
    seat_for_test(world, GhostSession::for_test(None, ghost_dir));
    let (tx, rx) = mpsc::channel::<OpenJob>();
    world.insert_resource(Opener::from_sender(tx));
    rx
}

/// 開く系の行き先（`\j` の URL）。
fn url_request(url: &str) -> ReadmeRequest {
    ReadmeRequest::Open {
        dest: super::opener_test_support::dest_url(url),
        runner: areka_ghost::sink::TalkRunner::default(),
        impact: None,
    }
}

/// 指定した出来事の行だけを拾う。
fn lines_of<'a>(lines: &'a [String], event: &str) -> Vec<&'a String> {
    lines.iter().filter(|l| l.contains(event)).collect()
}

/// 入力の段に載っている system の数（段がまだ無ければ 0）。
pub(crate) fn input_systems_len(world: &World) -> usize {
    world
        .resource::<Schedules>()
        .get(Input)
        .map_or(0, |input| input.systems_len())
}

// -------------------------------------------------------------------------
// 登録と結線
// -------------------------------------------------------------------------

/// 登録専用の関数は単独で呼べ、入力の段へ取り出しの system をちょうど 1 つ足す。
#[test]
fn register_readme_drain_alone_adds_one_system_to_the_input_schedule() {
    let mut world = World::new();
    world.init_resource::<Schedules>();

    register_readme_drain(&mut world);

    assert_eq!(input_systems_len(&world), 1, "取り出しの 1 本だけが載る");
    assert!(
        world.get_non_send::<GhostSeatMap<ReadmeWiring>>().is_none(),
        "登録は説明書の持ち物を置かない"
    );
    assert!(
        world.get_resource::<Opener>().is_some(),
        "開く専用のスレッドの持ち物が入る"
    );
}

/// 開く専用のスレッドの持ち物が既に在れば起こし直さない（1 度だけ）。
#[test]
fn register_readme_drain_keeps_an_existing_opener() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    let jobs = with_opener(&mut world, PathBuf::from("C:\\ghosts\\sample"));

    register_readme_drain(&mut world);
    let ReadmeRequest::Open { dest, .. } = url_request("https://example.com/") else {
        unreachable!("url_request は Open を返す");
    };
    opener::submit(&world, GhostSeatId::FIRST, dest);

    assert!(
        jobs.try_recv().is_ok(),
        "差し込んだ送り先へ届く＝登録が持ち物を差し替えていない"
    );
}

/// 結線は持ち物を預けるだけで系は登録せず（登録は `ghost_session::register_systems`）、席を据えるとその席の表へ移る。
#[test]
fn wire_readme_holds_the_wiring_until_the_seat_binds_it() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    let (_tx, rx) = mpsc::channel::<ReadmeRequest>();

    wire_readme(&mut world, vec![PathBuf::from("readme.txt")], rx);

    assert_eq!(input_systems_len(&world), 0, "結線は系を登録しない");
    assert!(
        world.get_non_send::<GhostSeatMap<ReadmeWiring>>().is_none(),
        "席を据えるまでは席の表に置かない"
    );
    bind_pending_readme(&mut world, GhostSeatId::FIRST);
    let wiring =
        in_seat_map::<ReadmeWiring>(&world, GhostSeatId::FIRST).expect("席を据えると席の表へ移る");
    assert_eq!(wiring.path(), Path::new("readme.txt"), "決めた経路を持つ");
}

/// 汲まれていない要求を持つ席の説明書の持ち物を据え直すと、捨てた数が記録に残る。
#[test]
fn rebinding_a_seat_with_unread_requests_logs_what_it_drops() {
    let mut world = World::new();
    let (old_tx, old_rx) = mpsc::channel::<ReadmeRequest>();
    wire_readme(&mut world, vec![PathBuf::from("readme.txt")], old_rx);
    bind_pending_readme(&mut world, GhostSeatId::FIRST);
    old_tx
        .send(ReadmeRequest::Readme)
        .expect("受信端が生きている");
    old_tx
        .send(ReadmeRequest::Readme)
        .expect("受信端が生きている");

    let (_new_tx, new_rx) = mpsc::channel::<ReadmeRequest>();
    wire_readme(&mut world, vec![PathBuf::from("readme.txt")], new_rx);
    let ((), events) =
        log_capture_kit::capture(|| bind_pending_readme(&mut world, GhostSeatId::FIRST));

    let dropped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("readme_requests_dropped"))
        .collect();
    assert_eq!(dropped.len(), 1, "{events:?}");
    assert_eq!(dropped[0].level, tracing::Level::WARN);
    assert_eq!(
        dropped[0].field("seat"),
        Some(GhostSeatId::FIRST.to_string().as_str())
    );
    assert_eq!(dropped[0].field("requests"), Some("2"));
}

// -------------------------------------------------------------------------
// resolve_path
// -------------------------------------------------------------------------

/// `readme` キーの値を先頭に、既定の名前を続けて、どれもゴーストのフォルダの根の直下で解決する。
#[test]
fn resolve_path_puts_the_readme_key_before_the_default_names() {
    let root = Path::new("C:\\ghosts\\sample");
    let defaults: Vec<PathBuf> = README_NAMES.iter().map(|name| root.join(name)).collect();

    assert_eq!(
        resolve_path(root, None),
        defaults,
        "キーが無ければ既定の名前だけ"
    );
    let with_key = resolve_path(root, Some("manual.txt"));
    assert_eq!(with_key[0], root.join("manual.txt"));
    assert_eq!(with_key[1..], defaults);
}

/// `readme.md` だけが在れば、選べて、開く処理と窓の読み口はどちらも md を指す。
#[test]
fn readme_md_alone_is_available_opened_and_existing() {
    let dir = TempPath::new("readme-md-only");
    let md = dir.child("readme.md");
    std::fs::write(&md, "# 説明書").expect("一時ディレクトリへ書けるはず");
    let mut world = World::new();
    let _tx = wired_candidates(&mut world, resolve_path(dir.path(), None));
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    assert!(is_available(&world, GhostSeatId::FIRST));
    assert_eq!(existing_path(&world, GhostSeatId::FIRST), Some(md.clone()));
    open_from_world(&world, GhostSeatId::FIRST, MENU_TAG);
    let abs = std::path::absolute(&md)
        .expect("絶対パスにできる")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        jobs.try_recv().expect("1 件渡す").destination.target,
        Target::Path(abs)
    );
}

/// 窓の読み口は候補のうち最初に在るものを返し、持ち物が無い・どれも無いときは None。
#[test]
fn existing_path_prefers_md_and_is_none_when_nothing_exists() {
    let dir = TempPath::new("readme-existing-path");
    let mut world = World::new();
    assert_eq!(
        existing_path(&world, GhostSeatId::FIRST),
        None,
        "持ち物なし"
    );
    let _tx = wired_candidates(&mut world, resolve_path(dir.path(), None));
    std::fs::create_dir(dir.child("README")).expect("一時ディレクトリへ作れるはず");
    assert_eq!(
        existing_path(&world, GhostSeatId::FIRST),
        None,
        "フォルダは説明書に数えない"
    );
    assert!(!is_available(&world, GhostSeatId::FIRST));

    std::fs::write(dir.child("readme.md"), "m").expect("一時ディレクトリへ書けるはず");
    std::fs::write(dir.child("readme.txt"), "t").expect("一時ディレクトリへ書けるはず");
    assert_eq!(
        existing_path(&world, GhostSeatId::FIRST),
        Some(dir.child("readme.md")),
        "両方在れば md"
    );
}

/// `files` を置いたゴーストの説明書を関連付けの道で開き、渡したファイルの名前と記録を返す。
///
/// 開く前に、項目を選べることと、選べるかの照会が記録を残さないことも確かめる。
fn open_by_association(tag: &str, key: Option<&str>, files: &[&str]) -> (String, Vec<String>) {
    let dir = TempPath::new(tag);
    for name in files {
        std::fs::write(dir.child(name), "r").expect("一時ディレクトリへ書けるはず");
    }
    let mut world = World::new();
    let _tx = wired_candidates(&mut world, resolve_path(dir.path(), key));
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    let ((), asked) = capture_lines(LineFormat::LevelFields, || {
        assert!(is_available(&world, GhostSeatId::FIRST));
    });
    assert!(
        asked.is_empty(),
        "選べるかの照会は記録を残さない: {asked:?}"
    );
    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        open_from_world(&world, GhostSeatId::FIRST, MENU_TAG)
    });

    let Target::Path(path) = jobs.try_recv().expect("1 件渡す").destination.target else {
        panic!("説明書はパスで渡す");
    };
    let name = Path::new(&path).file_name().expect("名前がある");
    (name.to_string_lossy().into_owned(), lines)
}

/// 関連付けの道は、既定の名前を Markdown でない方から先に、それぞれの中は元の順で選ぶ。
#[test]
fn association_path_prefers_names_that_are_not_markdown() {
    for (tag, files, chosen) in [
        (
            "readme-assoc-both",
            ["readme.md", "readme.txt"],
            "readme.txt",
        ),
        (
            "readme-assoc-last",
            ["readme.md", "はじめにお読みください.txt"],
            "はじめにお読みください.txt",
        ),
        (
            "readme-assoc-txt",
            ["read me.txt", "readme.1st"],
            "readme.1st",
        ),
        (
            "readme-assoc-md",
            ["readme.markdown", "read me.md"],
            "read me.md",
        ),
    ] {
        let (name, lines) = open_by_association(tag, None, &files);
        assert_eq!(name, chosen);
        assert!(
            lines_of(&lines, "readme_key_missing").is_empty(),
            "{lines:?}"
        );
    }
}

/// キーの指すファイルが在れば、Markdown でもそれを渡し、警告は残さない。
#[test]
fn association_path_keeps_the_key_first_even_if_markdown() {
    let (name, lines) = open_by_association(
        "readme-assoc-key",
        Some("guide.md"),
        &["guide.md", "readme.txt"],
    );
    assert_eq!(name, "guide.md");
    assert!(
        lines_of(&lines, "readme_key_missing").is_empty(),
        "{lines:?}"
    );
}

/// キーの指すファイルが無ければ既定の名前から選び、書かれた値と選んだ名前を警告に 1 件残す。
#[test]
fn association_path_warns_once_when_the_key_file_is_missing() {
    let (name, lines) = open_by_association(
        "readme-assoc-key-missing",
        Some("gone.txt"),
        &["readme.md", "readme.txt"],
    );
    assert_eq!(name, "readme.txt");
    let warned = lines_of(&lines, "readme_key_missing");
    assert_eq!(warned.len(), 1, "{lines:?}");
    for part in ["level=WARN", "written=gone.txt", "chosen=readme.txt"] {
        assert!(warned[0].contains(part), "{part}: {warned:?}");
    }
}

thread_local! {
    static BODY_OPENED: std::cell::RefCell<Vec<(GhostSeatId, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// 台本の説明書の要求は本体の口 `open_readme` へ渡し、開く処理へは直に渡さない。
#[test]
fn drain_hands_the_script_readme_request_to_the_body() {
    let dir = TempPath::new("readme-drain-body");
    std::fs::write(dir.child("readme.txt"), "t").expect("一時ディレクトリへ書けるはず");
    let mut world = World::new();
    let tx = wired(&mut world, dir.child("readme.txt"));
    let jobs = with_opener(&mut world, dir.path().to_path_buf());
    world.insert_resource(crate::body_systems::BodySystems {
        open_readme: |_, seat, tag| {
            BODY_OPENED.with(|o| o.borrow_mut().push((seat, tag.to_owned())))
        },
        ..crate::body_systems::NO_BODY
    });

    tx.send(ReadmeRequest::Readme)
        .expect("受信口は生存している");
    drain_readme_requests(&mut world);

    assert_eq!(
        BODY_OPENED.with(|o| std::mem::take(&mut *o.borrow_mut())),
        vec![(GhostSeatId::FIRST, SCRIPT_README_TAG.to_owned())]
    );
    assert!(jobs.try_recv().is_err(), "本体の口が開き方を決める");
}

thread_local! {
    static SETTINGS_OPENED: std::cell::RefCell<Vec<(GhostSeatId, Option<String>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// 台本の設定の窓の頼みは、席と ID のまま本体の口 `open_settings` へ渡す。
#[test]
fn drain_hands_the_settings_request_to_the_body() {
    let mut world = World::new();
    let tx = wired(&mut world, PathBuf::from("readme.txt"));
    world.insert_resource(crate::body_systems::BodySystems {
        open_settings: |_, seat, id| {
            SETTINGS_OPENED.with(|o| o.borrow_mut().push((seat, id.map(str::to_owned))))
        },
        ..crate::body_systems::NO_BODY
    });

    tx.send(ReadmeRequest::Settings { id: None })
        .expect("受信口は生存している");
    tx.send(ReadmeRequest::Settings {
        id: Some("ghost2".to_owned()),
    })
    .expect("受信口は生存している");
    drain_readme_requests(&mut world);

    assert_eq!(
        SETTINGS_OPENED.with(|o| std::mem::take(&mut *o.borrow_mut())),
        vec![
            (GhostSeatId::FIRST, None),
            (GhostSeatId::FIRST, Some("ghost2".to_owned())),
        ]
    );
}

/// 本体を差し込まない走りの既定の口は debug の記録を 1 行残すだけで、落ちない。
#[test]
fn no_body_open_settings_only_records_a_debug_line() {
    let mut world = World::new();
    let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
        (crate::body_systems::NO_BODY.open_settings)(&mut world, GhostSeatId::FIRST, Some("x"))
    });

    assert_eq!(logs.len(), 1, "記録は 1 行: {logs:?}");
    assert!(
        logs[0].contains("level=DEBUG") && logs[0].contains("settings_open_skipped"),
        "{logs:?}"
    );
}

/// 本体の口が無いとき（`NO_BODY`）の `open_readme` は OS の関連付けへ渡す道（`open_from_world`）。
#[test]
fn no_body_open_readme_hands_the_file_to_the_opener() {
    let dir = TempPath::new("readme-no-body");
    std::fs::write(dir.child("readme.txt"), "t").expect("一時ディレクトリへ書けるはず");
    let mut world = World::new();
    let _tx = wired(&mut world, dir.child("readme.txt"));
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    (crate::body_systems::NO_BODY.open_readme)(&mut world, GhostSeatId::FIRST, MENU_TAG);

    assert_eq!(jobs.try_recv().expect("1 件渡す").destination.tag, MENU_TAG);
}

// -------------------------------------------------------------------------
// is_available
// -------------------------------------------------------------------------

/// 持ち物が無ければ「無い」扱い（結線前でも判断を止めない）。
#[test]
fn is_available_is_false_without_wiring() {
    let world = World::new();

    assert!(
        !is_available(&world, GhostSeatId::FIRST),
        "ReadmeWiring 不在は無効（灰色）で扱う"
    );
}

/// ファイルが無ければ無効で、記録は初回だけ。置けば有効に変わる。
#[test]
fn is_available_follows_the_file_and_records_the_absence_only_once() {
    let dir = TempPath::new("readme-availability");
    let path = dir.child("readme.txt");
    let mut world = World::new();
    let _tx = wired(&mut world, path.clone());

    let ((), missing) = capture_lines(LineFormat::LevelFields, || {
        for _ in 0..3 {
            assert!(
                !is_available(&world, GhostSeatId::FIRST),
                "ファイルが無い間は無効"
            );
        }
    });
    assert_eq!(
        lines_of(&missing, "readme_missing").len(),
        1,
        "「無い」の記録は初回だけ（3 回見ても 1 行）: {missing:?}"
    );
    assert!(
        missing
            .iter()
            .any(|l| l.contains("readme_missing") && l.contains("level=DEBUG")),
        "「無い」は debug! で記録する: {missing:?}"
    );

    std::fs::write(&path, "説明書").expect("一時ディレクトリへ書けるはず");

    let ((), after) = capture_lines(LineFormat::LevelFields, || {
        assert!(
            is_available(&world, GhostSeatId::FIRST),
            "ファイルを置けば有効に変わる"
        );
    });
    assert!(
        lines_of(&after, "readme_missing").is_empty(),
        "有効になった後に「無い」の記録は出ない: {after:?}"
    );
}

/// 置き場を差し替えた後に別の無いファイルを指すと、不在の記録がもう 1 件出る。
#[test]
fn set_path_to_another_missing_file_records_the_absence_again() {
    let dir = TempPath::new("readme-set-path-missing");
    let mut world = World::new();
    let _tx = wired(&mut world, dir.child("a.txt"));
    let ((), first) = capture_lines(LineFormat::LevelFields, || {
        assert!(!is_available(&world, GhostSeatId::FIRST))
    });
    assert_eq!(lines_of(&first, "readme_missing").len(), 1, "{first:?}");

    set_path(&mut world, GhostSeatId::FIRST, vec![dir.child("b.txt")]);

    let ((), after) = capture_lines(LineFormat::LevelFields, || {
        assert!(!is_available(&world, GhostSeatId::FIRST))
    });
    assert_eq!(
        lines_of(&after, "readme_missing").len(),
        1,
        "新しい置き場の不在が記録に残る: {after:?}"
    );
}

// -------------------------------------------------------------------------
// 要求の取り出し
// -------------------------------------------------------------------------

/// 持ち物が無ければ取り出しは 0 件で、黙って済ませない。
#[test]
fn take_pending_is_empty_without_wiring_and_records_it() {
    let world = World::new();

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        assert!(take_pending(&world).is_empty(), "ReadmeWiring 不在は 0 件");
    });
    assert_eq!(
        lines_of(&lines, "readme_drain_no_wiring").len(),
        1,
        "不在を記録する（無記録の失敗経路を作らない）: {lines:?}"
    );
}

/// 要求が無ければ 0 件（毎 tick 走る取り出しの no-op 経路）。
#[test]
fn take_pending_is_empty_when_nothing_is_queued() {
    let mut world = World::new();
    let _tx = wired(&mut world, PathBuf::from("readme.txt"));

    assert!(take_pending(&world).is_empty(), "要求が無ければ 0 件");
}

/// 溜まった要求は全件取り出され、受け口に 1 件も残らない。
#[test]
fn take_pending_returns_every_queued_request_and_leaves_none() {
    let mut world = World::new();
    let tx = wired(&mut world, PathBuf::from("readme.txt"));
    for _ in 0..3 {
        tx.send(ReadmeRequest::Readme)
            .expect("受信口は生存している");
    }

    assert_eq!(take_pending(&world).len(), 3, "溜まった 3 件を全件返す");
    assert!(
        take_pending(&world).is_empty(),
        "取り出した要求は残らない（同じ要求で二度開かない）"
    );
}

/// 取り出しは説明書と開く系を届いた順に開く処理へ渡す（説明書は台本の綴り）。
#[test]
fn drain_hands_readme_and_open_requests_over_in_arrival_order() {
    let dir = TempPath::new("readme-drain-order");
    let readme = dir.child("readme.txt");
    std::fs::write(&readme, "説明書").expect("一時ディレクトリへ書けるはず");
    let mut world = World::new();
    let tx = wired(&mut world, readme.clone());
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    tx.send(ReadmeRequest::Readme)
        .expect("受信口は生存している");
    tx.send(url_request("https://example.com/a"))
        .expect("受信口は生存している");
    tx.send(ReadmeRequest::Readme)
        .expect("受信口は生存している");
    drain_readme_requests(&mut world);

    let got: Vec<(Target, String)> = jobs
        .try_iter()
        .map(|j| (j.destination.target, j.destination.tag))
        .collect();
    let readme_target = Target::Path(
        std::path::absolute(&readme)
            .expect("絶対パスにできる")
            .to_string_lossy()
            .into_owned(),
    );
    assert_eq!(
        got,
        vec![
            (readme_target.clone(), SCRIPT_README_TAG.to_owned()),
            (
                Target::Url("https://example.com/a".to_owned()),
                "\\j[https://example.com/a]".to_owned()
            ),
            (readme_target, SCRIPT_README_TAG.to_owned()),
        ],
        "届いた順に 3 件を渡す"
    );
    assert_eq!(SCRIPT_README_TAG, "\\![open,readme]", "台本の綴り");
}

// -------------------------------------------------------------------------
// open_from_world（持ち物不在）
// -------------------------------------------------------------------------

/// 持ち物が無ければ開かずに `warn!` で記録する（無記録の失敗経路を作らない）。
#[test]
fn open_from_world_warns_without_wiring() {
    let world = World::new();

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        open_from_world(&world, GhostSeatId::FIRST, MENU_TAG)
    });

    let warned = lines_of(&lines, "readme_open_no_wiring");
    assert_eq!(
        warned.len(),
        1,
        "ReadmeWiring 不在を 1 行記録する: {lines:?}"
    );
    assert!(
        warned[0].contains("level=WARN"),
        "不在は warn! レベル: {warned:?}"
    );
}

/// 説明書が在れば、絶対パスの行き先と綴りを開く処理へ 1 件渡す（OS は直接呼ばない）。
#[test]
fn open_from_world_hands_the_absolute_readme_path_to_the_opener() {
    let dir = TempPath::new("readme-open-present");
    let readme = dir.child("readme.txt");
    std::fs::write(&readme, "説明書").expect("一時ディレクトリへ書けるはず");
    let mut world = World::new();
    let _tx = wired(&mut world, readme.clone());
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    open_from_world(&world, GhostSeatId::FIRST, MENU_TAG);

    let job = jobs.try_recv().expect("1 件渡す");
    let abs = std::path::absolute(&readme)
        .expect("絶対パスにできる")
        .to_string_lossy()
        .into_owned();
    assert_eq!(job.destination.target, Target::Path(abs.clone()));
    assert_eq!(job.destination.written, abs, "書かれた行き先＝説明書のパス");
    assert_eq!(job.destination.tag, MENU_TAG, "メニューの印を綴りに入れる");
    assert!(jobs.try_recv().is_err(), "ちょうど 1 件");
}

/// 説明書のファイルが無ければ開く処理へ渡さず、パスを添えて `warn!` で 1 行記録する。
#[test]
fn open_from_world_skips_a_missing_file_with_a_warning_and_no_submit() {
    let dir = TempPath::new("readme-open-missing");
    let mut world = World::new();
    let _tx = wired(&mut world, dir.child("readme.txt"));
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        open_from_world(&world, GhostSeatId::FIRST, SCRIPT_README_TAG)
    });

    assert!(jobs.try_recv().is_err(), "無いファイルは渡さない");
    let skipped = lines_of(&lines, "readme_open_skipped_missing");
    assert_eq!(skipped.len(), 1, "要求 1 件につき 1 行: {lines:?}");
    assert!(
        skipped[0].contains("level=WARN") && skipped[0].contains("readme.txt"),
        "warn! でパスを添える: {skipped:?}"
    );
}

// -------------------------------------------------------------------------
// set_path（descript の読み直しで替える値）
// -------------------------------------------------------------------------

/// 置き場を差し替えた後の取り出しは、新しい置き場を開く処理へ渡す（受信端はそのまま使う）。
#[test]
fn set_path_makes_the_drain_open_the_new_readme() {
    let dir = TempPath::new("readme-set-path");
    let old = dir.child("readme.txt");
    let new = dir.child("readme-new.txt");
    std::fs::write(&old, "古い説明書").expect("一時ディレクトリへ書けるはず");
    std::fs::write(&new, "新しい説明書").expect("一時ディレクトリへ書けるはず");
    let mut world = World::new();
    let tx = wired(&mut world, old);
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    set_path(&mut world, GhostSeatId::FIRST, vec![new.clone()]);
    tx.send(ReadmeRequest::Readme)
        .expect("差し替えの後も同じ受信端が生きている");
    drain_readme_requests(&mut world);

    let job = jobs.try_recv().expect("1 件渡す");
    let abs = std::path::absolute(&new)
        .expect("絶対パスにできる")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        job.destination.target,
        Target::Path(abs),
        "新しい置き場を開く"
    );
    assert!(jobs.try_recv().is_err(), "ちょうど 1 件");
}

/// 持ち物が無ければ差し替えずに `warn!` で記録する（無記録の失敗経路を作らない）。
#[test]
fn set_path_warns_without_wiring() {
    let mut world = World::new();

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        set_path(
            &mut world,
            GhostSeatId::FIRST,
            vec![PathBuf::from("readme.txt")],
        )
    });

    let warned = lines_of(&lines, "readme_set_path_no_wiring");
    assert_eq!(warned.len(), 1, "不在を 1 行記録する: {lines:?}");
    assert!(warned[0].contains("level=WARN"), "不在は warn!: {warned:?}");
}

/// 表示中のゴーストが B でも、台本の開く要求は載せた実行するゴースト A の文脈で渡し、
/// 説明書は表示中の B のまま。表示中のゴーストが居なくても台本の要求は捨てない。
#[test]
fn drain_builds_script_context_from_the_runner_and_readme_from_the_displayed_ghost() {
    let dir = TempPath::new("readme-drain-runner");
    let readme = dir.child("readme.txt");
    std::fs::write(&readme, "説明書").expect("一時ディレクトリへ書けるはず");
    let displayed = dir.path().join("b");
    let a = dir.path().join("a");
    let runner_a = areka_ghost::sink::TalkRunner {
        name: "A".to_owned(),
        place: Some(areka_ghost::sink::GhostPlace {
            master: a.join("ghost").join("master"),
            root: a,
        }),
    };
    let script = |url: &str| ReadmeRequest::Open {
        dest: super::opener_test_support::dest_url(url),
        runner: runner_a.clone(),
        impact: None,
    };

    let mut world = World::new();
    let tx = wired(&mut world, readme);
    let jobs = with_opener(&mut world, displayed.clone());
    tx.send(script("https://example.com/a"))
        .expect("受信口は生存している");
    tx.send(ReadmeRequest::Readme)
        .expect("受信口は生存している");
    drain_readme_requests(&mut world);
    let got: Vec<_> = jobs.try_iter().map(|j| j.context.runner).collect();
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0], runner_a, "台本の要求は A");
    let displayed = std::path::absolute(&displayed).expect("絶対パスにできる");
    assert_eq!(
        got[1].place.as_ref().map(|p| &p.root),
        Some(&displayed),
        "説明書は表示中の B"
    );

    seat_slot_for_test(&mut world, None);
    tx.send(script("https://example.com/b"))
        .expect("受信口は生存している");
    drain_readme_requests(&mut world);
    let got: Vec<_> = jobs.try_iter().map(|j| j.context.runner).collect();
    assert_eq!(got, vec![runner_a], "ゴーストが居なくても捨てない");
}

// -------------------------------------------------------------------------
// open_link（説明書の窓のリンク）
// -------------------------------------------------------------------------

/// 控えたゴーストの名前で 1 件だけ送る。席のゴーストが替わった後も居なくなった後も同じ。
#[test]
fn open_link_sends_one_job_as_the_kept_ghost_even_after_it_left_the_seat() {
    let dir = TempPath::new("readme-open-link");
    let mut world = World::new();
    let jobs = with_opener(&mut world, dir.path().join("a"));
    let kept = runner_of(&world, GhostSeatId::FIRST).expect("席にゴーストが居る");
    let a = std::path::absolute(dir.path().join("a")).expect("絶対パスにできる");
    assert_eq!(kept.place.as_ref().map(|p| &p.root), Some(&a));

    let b = GhostSession::for_test(None, dir.path().join("b"));
    for next in [None, Some(b)] {
        seat_slot_for_test(&mut world, next);
        for (url, target) in [
            (
                "https://example.invalid/a",
                Target::Url("https://example.invalid/a".to_owned()),
            ),
            (
                "mailto:a@example.invalid",
                Target::Mail("mailto:a@example.invalid".to_owned()),
            ),
        ] {
            open_link(&world, url, kept.clone());

            let job = jobs.try_recv().expect("1 件渡す");
            assert_eq!(job.destination.target, target);
            assert_eq!(job.destination.written, url);
            assert_eq!(job.destination.tag, "readme:link");
            assert_eq!(job.context.runner, kept, "控えたゴーストのまま");
            assert!(jobs.try_recv().is_err(), "ちょうど 1 件");
        }
    }
}

/// 開いてよい行き先でなければ送らず、行き先とゴーストの名前を `error!` で 1 行記録する。
#[test]
fn open_link_refuses_other_destinations_with_one_error_and_no_job() {
    let dir = TempPath::new("readme-open-link-refused");
    let mut world = World::new();
    let jobs = with_opener(&mut world, dir.path().to_path_buf());

    for url in ["file:///C:/a.exe", "#top", "other.txt", ""] {
        assert!(!is_openable_link(url), "{url}");
        let runner = areka_ghost::sink::TalkRunner {
            name: "控えたゴースト".to_owned(),
            place: None,
        };
        let ((), events) = log_capture_kit::capture(|| open_link(&world, url, runner));

        assert!(jobs.try_recv().is_err(), "送らない: {url}");
        assert_eq!(events.len(), 1, "記録は 1 件: {events:?}");
        let refused = &events[0];
        assert_eq!(refused.level, tracing::Level::ERROR);
        assert_eq!(refused.field_str("event"), Some("readme_link_refused"));
        assert_eq!(refused.field("destination"), Some(url));
        assert_eq!(refused.field("ghost"), Some("控えたゴースト"));
    }
    assert!(is_openable_link("https://example.invalid/"));
}

/// 席にゴーストが居なければ「実行するゴースト」は組めない。
#[test]
fn runner_of_an_empty_seat_is_none() {
    let mut world = World::new();
    assert_eq!(runner_of(&world, GhostSeatId::FIRST), None);
    seat_slot_for_test(&mut world, None);
    assert_eq!(runner_of(&world, GhostSeatId::FIRST), None);
}
