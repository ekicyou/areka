//! 捕捉の見張り（`with_default_guard_test.rs`）の例外表と、その件数。

/// ⑴ の例外表（相対パス・理由）。
///
/// 載る理由は各項の理由欄が持つ。件数は [`ALLOWED_DIRECT_CALLS_COUNT`] が逐語で持つ（ここには書かない）。
pub const ALLOWED_DIRECT_CALLS: &[(&str, &str)] = &[
    (
        "crates/areka-placement/src/diag_tests.rs",
        "実濾過（EnvFilter）の観測が要るが capture_under_filter は共有 crate の env-filter \
         フィーチャ下にあり、areka-placement は当該フィーチャを有効にしない（有効にしてよいのは wintf のみ）\
         ため移行不能。窓の直前で ensure_interest_probes() を呼んでおり硬化は保たれている——\
         この呼出を「未使用」として外すと窓が静かに硬化を失う",
    ),
    (
        "crates/areka-placement/src/follow_transition_diag_tests.rs",
        "同上（実濾過が要る・窓の直前の ensure_interest_probes() で硬化を保っている）",
    ),
    (
        "crates/areka-placement/src/follow_window_move_diag_tests.rs",
        "同上（実濾過が要る・窓の直前の ensure_interest_probes() で硬化を保っている）",
    ),
    (
        "crates/log-capture-kit/tests/capture_calibration_test.rs",
        "硬化なしの捕捉が取りこぼすことを別プロセスで示す較正の、意図的な素の呼出。\
         共有機構へ寄せると較正が空振りになり、硬化が要ることの裏づけが無くなる",
    ),
    (
        "crates/areka-actor/src/spawn.rs",
        "窓の中で起こしたアクターのスレッドへ窓の受け手を引き継ぐため、子のスレッドの既定を差す。\
         差すのは起こした側の受け手が開いている捕捉の窓（目印に答える受け手）のときだけで、\
         本番では差さない",
    ),
    (
        "crates/areka-actor/tests/ui_span_test.rs",
        "UI アクターの区間が poll の間だけ入ることを、区間の出入りを数える受け手で見る。共有の捕捉の受け手は区間を数えないので素の set_default が要る",
    ),
    (
        "crates/areka/src/roots/edit_tests.rs",
        "並びと隠れの記録が呼んだスレッドでなく roots-log で出ることを、記録ごとにスレッドの名を残す\
         受け手で見る。共有の捕捉の記録はスレッドの名を持たないので素の with_default が要る",
    ),
    (
        "crates/areka/src/boot_handoff/hold_tests.rs",
        "見張りと MCP を放す順を、記録が出た時点の様子で見る。共有の捕捉は出た時点に割り込めないので素の with_default が要る",
    ),
    (
        "crates/alloc-count-kit/src/lib.rs",
        "確保を数える区間の持ち主が、呼んだスレッドの既定を数える窓の受け手（出来事を捨て、区間が\
         作られたスレッドに印を付ける）にする。共有の捕捉の受け手は印を付けないので素の差し替えが要る",
    ),
    (
        "crates/alloc-count-kit/tests/alloc_count_test.rs",
        "窓の中で起こしたアクターに印が付くことを、areka-actor の spawn_actor と同じ順の引き継ぎを\
         再現して較正する（areka-actor へ依存すると輪になる）",
    ),
    (
        "crates/areka-runtime/examples/overflow-probe/allocs.rs",
        "確保を数える区間を別のスレッドが持つので、UI スレッドへ印を付けるときと、数を元の受け手へ記録するときに差す。記録を捕まえて確かめる窓ではない",
    ),
    (
        "crates/areka-runtime/tests/alloc_count.rs",
        "確保を数える窓の受け手を包み、所要の観測の線を消したままにして記録の確保を数に入れない。共有の捕捉の受け手は出来事を溜めて確保するので数える窓の中では使えない",
    ),
    (
        "crates/areka-seriko/tests/alloc_count.rs",
        "同上（確保を数える窓の受け手を包んで診断の線を消す）",
    ),
    (
        "crates/areka-session/src/spine_tests/alloc_idle_tests.rs",
        "同上（確保を数える窓の受け手を包んで診断の線を消す）",
    ),
    (
        "crates/areka/src/talk_alloc_tests/alloc_talk_test_support.rs",
        "同上（確保を数える窓の受け手を包んで診断の線を消す）",
    ),
    (
        "crates/wintf/tests/support/diag_channels_off.rs",
        "同上（確保を数える窓の受け手を包んで診断の線を消す）",
    ),
    (
        "crates/nicxlive/tests/puppet/log_test.rs",
        "nicxlive のログと失敗の文が tracing へ届くことを見る。crates.io に出すクレートは、テスト用の依存でも\
         共有 crate に依存できないので、受け手を直に差す。このテストのバイナリでは、nicxlive の出来事は実行時の\
         錠の中でだけ出るので、窓の途中でほかのスレッドが発行点を先に登録することは無い",
    ),
    (
        "crates/nicxlive/src/renderer_tests.rs",
        "受け手が panic しても、ホストの失敗と panic が呼び手へ届くことと、後始末まで残ったホストの誤りがログへ出る\
         ことを見る。後者は、非公開の中継に誤りを控えさせるので、単体テストに置く。共有の捕捉の受け手は panic せず、\
         上と同じ理由で共有 crate にも依存できない",
    ),
];

/// [`ALLOWED_DIRECT_CALLS`] の件数（逐語）。表を増やすときはここも編集する。
pub const ALLOWED_DIRECT_CALLS_COUNT: usize = 18;

/// ⑵ の別表（相対パス・理由）。
pub const ALLOWED_GLOBAL_CAPTURE: &[(&str, &str)] = &[
    (
        "crates/areka-ghost/tests/ghost/spine_e2e_test_global_log_probe.rs",
        "観測したいログが別スレッド（areka-actor のアクター）で発火するため、スレッド局所の\
         既定 API では原理的に捕まらない。そのために既定と区別して設けた別の API の利用",
    ),
    (
        "crates/areka-seriko/tests/loop_integration.rs",
        "同上（seriko のループがアクタースレッドで回るため全スレッド捕捉が要る）",
    ),
    (
        "crates/areka-kanade/tests/kanade/failure_test.rs",
        "同上（エラー応答の記録 shiori_error_response は kanade のアクタースレッドで出るため\
         全スレッド捕捉が要る）",
    ),
    (
        "crates/areka-shiori-client/tests/v4_inproc.rs",
        "同上（問い合わせの締め切りの記録 host_query_failed・host_query_expired は受信窓の\
         専用スレッドで出るため全スレッド捕捉が要る）",
    ),
];

/// [`ALLOWED_GLOBAL_CAPTURE`] の件数（逐語）。
pub const ALLOWED_GLOBAL_CAPTURE_COUNT: usize = 4;
