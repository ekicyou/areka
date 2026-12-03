//! 強制 kill 注入 → 異常検出 → 有限復帰 → 冪等二重 kill の end-to-end テスト。
//!
//! **実 i686 helper プロセス**を spawn し、**実 i686 testdll（`shiori.dll`）**を
//! `LoadLibraryExW` させたうえで、ベースラインの GET 往復成功（healthy round-trip）を確認した後、
//! **強制終了（`TerminateProcess` 相当）を注入**し、以下を **1 つの `#[test]` 関数**で実証する:
//! - ① kill 後、bounded ポーリングで **異常な終了種別**（helper プロセス由来の非正常終了）が検出される。
//! - ② その後の request が **無限待ちにならず**、有限時間内に **観測可能なエラー**として返る。
//! - ③ **二重の強制終了要求が冪等に成功**として扱われる。
//! - ④ 異常後の後始末の決定性: 既終了への `request_clean_shutdown` は
//!   UNLOAD を送出せず観測済み非 Clean kind へ短絡する。
//!
//! 検証フロー:
//! ```text
//! status()==Running → terminate()（kill 注入）→ bounded poll status()→Exited(Abnormal(1))
//! → get(dummy)→Err(Ipc|Timeout)（SMTO 有限復帰）
//! → 二重 terminate()→Ok（冪等）→ request_clean_shutdown→Ok(非 Clean kind)（短絡）
//! ```
//!
//! **有限復帰の worst-case を短く決定化する env**: SMTO が dead HWND 上で即時 fast-fail せず timeout まで
//! 待つ場合に備え、テスト先頭で `AREKA_SHIORI_REQUEST_TIMEOUT_MS=3000` を設定し worst-case を 3s に縛る
//! （`Shiori3Client` の実効 timeout がこの env を読む）。本テストは単一テストバイナリ（別プロセス）ゆえ、
//! この process-global な `set_var` は他テストバイナリへ漏れない（`cargo test --test <name>` は各統合
//! テストバイナリを別プロセスで実行する）。
//!
//! fixture 契約値は testdll 側 `TEST_GET_ID`／固定 Value と一致するが、host テストクレートは testdll へ
//! 依存しないため、**文字列 ID と期待 Value をハードコード**する（testdll の契約に忠実追随）。
//!
//! ## testdll / helper の所在解決（無言スキップで緑を偽装しない）
//! env override 最優先 → `CARGO_MANIFEST_DIR` から `target/i686-pc-windows-msvc/{debug,release}/`
//! を探索 → 不在は**明確な panic**（i686 未ビルドの指摘）。silent-skip（緑の偽装）を禁ずる。
//!
//! ## 実行前提（PowerShell・Git Bash 不可・2 段ビルド→x64 test）
//! ```powershell
//! cargo build -p areka-shiori-testdll --target i686-pc-windows-msvc
//! cargo build -p areka-shiori-host  --target i686-pc-windows-msvc
//! cargo test  -p areka-shiori-client    --test lifecycle_kill_e2e
//! ```

use std::time::{Duration, Instant};

use areka_shiori_client::process_host::LOAD_ACK_TIMEOUT;
use areka_shiori_client::{
    Charset, CharsetNegotiator, ExitKind, HelperLifecycle, HelperStatus, ParentMessageWindow,
    RequestError, Shiori3Client, spawn,
};
use areka_shiori_host_ipc::MsgTag;

mod common;
use common::{TestRoot, handshake, resolve_helper_exe, resolve_testdll};

/// GET(`OnTestValue`) への fixture 固定 Value（testdll の `RESP_GET_200` の `Value:` 行と一致）。
///
/// さくらスクリプトリテラル（バックスラッシュは通常 ASCII バイト）。raw 文字列で literal backslash を保つ。
/// host テストクレートは testdll へ依存しないため契約値をここへハードコードする。
const EXPECTED_GET_VALUE: &str = r"\0\s[0]shiori host request roundtrip ok\e";

/// GET request の `ID`（testdll `TEST_GET_ID` と一致・ハードコード・イベント意味論を持たないダミー ID）。
const TEST_GET_ID: &str = "OnTestValue";

/// kill 後の request が有限復帰する上限（無限待ちなし）。
///
/// worst-case は先頭で設定する `AREKA_SHIORI_REQUEST_TIMEOUT_MS=3000`（3s）＋SMTO_ABORTIFHUNG で
/// 縛られるため、10s は安全なマージン付き上界。これを超えたら「有限復帰していない」＝fail。
const BOUNDED_LIMIT: Duration = Duration::from_secs(10);

/// kill 後の終了観測（bounded poll）の上限。helper プロセスの実際の終了までの余裕。
const EXIT_OBSERVE_LIMIT: Duration = Duration::from_secs(10);

/// bounded poll の刻み（実時間 sleep はこれのみ）。
const POLL_INTERVAL: Duration = Duration::from_millis(5);

/// 強制 kill 注入 → 異常検出 → 有限復帰 → 冪等二重 kill の E2E。
///
/// PRIMARY 構造: 単一の親窓＋helper を用い、ベースライン往復成功を確認したうえで強制終了を注入し、
/// 異常検出・有限復帰・冪等二重終了要求のすべてを **1 つの `#[test]`** で実証する。
/// `HelperLifecycle` は handle を単独所有し、panic 経路では中の `HelperHandle` の Drop が
/// helper を終わらせて待つ（親窓は使用後に明示 drop）。
///
/// bounded: pump=HANDSHAKE_TIMEOUT、LOAD ack=LOAD_ACK_TIMEOUT、kill 後 GET=env 3s timeout＋
/// SMTO_ABORTIFHUNG（BOUNDED_LIMIT=10s で assert）、終了観測=EXIT_OBSERVE_LIMIT で必ず有限復帰する
/// ため、テスト全体もハングしない（数秒で完了する）。
#[test]
fn kill_injection_detection_and_reporting() {
    // --- 有限復帰の worst-case を短く決定化: dead HWND 上で SMTO が fast-fail せず timeout
    //     まで待つ場合に備え、request timeout を 3s に縛る。kill 後の GET より前に設定すればよい
    //     （client は往復のたびに env から実効 timeout を解決する）。単一テストバイナリ（別プロセス）
    //     ゆえこの process-global set_var は他テストバイナリへ漏れない。---
    // SAFETY: edition 2024 の set_var は unsafe。このバイナリのテストはこの 1 本だけで、設定は
    // helper の spawn や他のスレッドを起こす前（env を同時に読み書きする相手がいない時点）に行う。
    unsafe {
        std::env::set_var("AREKA_SHIORI_REQUEST_TIMEOUT_MS", "3000");
    }

    let helper_exe = resolve_helper_exe();
    let testdll = resolve_testdll();

    // --- load_dir に testdll を shiori.dll としてコピー（helper は load_dir\shiori.dll を絶対パスで読む・作業フォルダも load_dir）---
    let root = TestRoot::new("kill-e2e-kill");
    let load_dir = root.path();
    let dll_path = load_dir.join("shiori.dll");
    std::fs::copy(&testdll, &dll_path).expect("testdll を load_dir へコピーできない");

    let parent = ParentMessageWindow::create().expect("親 message-only 窓生成に失敗");
    let parent_hwnd = parent.hwnd_u32();

    let handle = spawn(&helper_exe, load_dir, "shiori.dll", parent_hwnd)
        .expect("i686 helper の spawn に失敗（helper exe を確認）");
    // HelperLifecycle は handle を単独所有（by value）。panic 経路でも中の `HelperHandle` の
    // Drop が helper を終わらせて待つ（プロセスリークしない）。
    let mut lifecycle = HelperLifecycle::new(handle);

    let helper_hwnd = handshake(&parent, lifecycle.pid());
    assert!(
        helper_hwnd.is_some(),
        "上限時間内に helper から HELLO を受領できなかった（ハンドシェイク未完・helper 起動を確認）"
    );

    // --- LOAD 先行（helper 内に proxy を確立しないと REQUEST は成立しない）---
    let load_ack = parent
        .send_request(MsgTag::Load, &[], LOAD_ACK_TIMEOUT)
        .expect("LOAD の send_request が失敗（ack 未達・proxy 未確立では REQUEST 不能）");
    assert_eq!(
        load_ack,
        vec![1u8],
        "LOAD 成功 ack [1]（proxy 確立）を先に得る（REQUEST の前提）"
    );

    // 交渉状態は接続の持ち物（本番は `ShioriConnection`）。本テストは接続の値を組まないので
    // 初期値（UTF-8・強制なし）をローカルに置く。testdll は `Charset` を見ない。
    let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
    let mut client = Shiori3Client::new(&parent, &mut negotiator);

    let baseline = client
        .get(TEST_GET_ID, &[], None)
        .expect("baseline GET(OnTestValue) が Err（kill 前は健全に往復するべき）");
    assert_eq!(
        baseline,
        Some(EXPECTED_GET_VALUE.to_string()),
        "baseline GET は fixture 固定 Value を返す（kill 前の healthy round-trip の証明）"
    );
    assert!(
        matches!(lifecycle.status(), HelperStatus::Running),
        "kill 注入前は helper が稼働中である（Running）"
    );

    lifecycle
        .terminate()
        .expect("kill injection should succeed");

    let deadline = Instant::now() + EXIT_OBSERVE_LIMIT;
    let kind = loop {
        if let HelperStatus::Exited(kind) = lifecycle.status() {
            break kind;
        }
        assert!(
            Instant::now() < deadline,
            "kill 注入後、上限時間内に helper の終了を観測できなかった（R4.1）"
        );
        std::thread::sleep(POLL_INTERVAL);
    };
    // Windows std の Child::kill は TerminateProcess(_, 1) → いつも Abnormal(1)（Windows の終了コードは
    // いつも値を持ち Terminated は起きない・process_host.rs の ExitKind）。下の断言は形の上で Terminated も
    // 通すが、どちらにせよ Clean ではない。
    assert!(
        matches!(kind, ExitKind::Abnormal(_) | ExitKind::Terminated),
        "強制終了の種別は Abnormal または Terminated（非正常・R4.1）: got {kind:?}"
    );
    assert_ne!(
        kind,
        ExitKind::Clean,
        "強制終了は正常終了（Clean）ではない（R4.1）: got {kind:?}"
    );
    eprintln!("観測された強制終了種別（R4.1）: {kind:?}");

    let started = Instant::now();
    let err = client
        .get(TEST_GET_ID, &[], None)
        .expect_err("post-kill GET must fail (helper dead)");
    let elapsed = started.elapsed();
    // 観測可能なエラー: transport 送出失敗（Ipc）または wire timeout。
    assert!(
        matches!(err, RequestError::Ipc(_) | RequestError::Timeout),
        "kill 後の GET は観測可能なエラー（Ipc|Timeout）で返る（R4.2）: got {err:?}"
    );
    // 有限復帰: worst-case（env 3s＋SMTO）内に返る。
    assert!(
        elapsed < BOUNDED_LIMIT,
        "kill 後の GET は有限時間内に返る（無限待ちなし・R4.2）: 経過 {elapsed:?} >= 上限 {BOUNDED_LIMIT:?}"
    );
    eprintln!("kill 後 GET の観測エラー（R4.2）: {err:?}（経過 {elapsed:?}）");

    assert!(
        lifecycle.terminate().is_ok(),
        "既終了 helper への 2 回目の terminate は Ok（冪等・R5.2）"
    );
    assert!(
        lifecycle.terminate().is_ok(),
        "既終了 helper への 3 回目の terminate も Ok（冪等・R5.2）"
    );

    // --- 既終了への request_clean_shutdown は UNLOAD を送出せず、観測済み非 Clean kind へ
    //     短絡する（既終了への終了要求を失敗させない）---
    let kind2 = lifecycle
        .request_clean_shutdown(&parent)
        .expect("short-circuit on already-exited");
    assert_ne!(
        kind2,
        ExitKind::Clean,
        "既終了（強制 kill）への request_clean_shutdown は観測済み非 Clean kind へ短絡する（UNLOAD 非送出・R5.3）: got {kind2:?}"
    );

    drop(parent);
}
