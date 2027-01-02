//! 共有機構を迂回する捕捉の新設を検知する見張り。
//!
//! # 何を見張るか（4 つ）
//!
//! 1. **捕捉先を直接差す呼出**（3 つの関数の、`(` つきの裸の綴り・`subscriber::` つきの綴り・`as` で別名にする綴り）が、共有 crate の定義（`crates/log-capture-kit/src/`）と
//!    例外表 [`ALLOWED_DIRECT_CALLS`] の外に 1 件も無いこと。
//! 2. **全スレッド捕捉の窓口**の利用が、別表 [`ALLOWED_GLOBAL_CAPTURE`] に載ったファイルだけで
//!    あること（既定の捕捉 API と混同させないための明示表）。
//! 3. 各 crate の**製品側依存**（`[dependencies]`・`[build-dependencies]`・`[target.*.dependencies]`）に
//!    共有 crate が現れないこと＝dev-dependency 限定。
//! 4. `env-filter` フィーチャを宣言する crate が **`wintf` だけ**であること。
//!    フィーチャはワークスペースで統合されるので、他 crate が宣言すると全 crate に
//!    `capture_under_filter` が届き、「有効にするのは wintf のみ」という設計の宣言が崩れる
//!    （コンパイラは強制しない＝見張りが唯一の担保）。
//!
//! # 走査語を逐語で書かない約束
//!
//! 本ファイルは `crates/` の下にあるので、上の ⑴⑵ の走査対象そのものでもある。走査語を
//! 開き括弧の有無を問わず逐語で書くと ⒜ 見張りが自分自身を違反として拾い ⒝
//! `rg -l` による捕捉サイト計数の母数が動く。そこで走査語は `concat!` で 2 片から組み立て、
//! ファイルの字面には 1 度も現れないようにする（`workspace_scan/mod.rs` の冒頭の「走査語を、開き括弧の有無を問わず 1 度も逐語で書かない」約束と同じ）。
//! **約束そのもの**（コメントの中にも逐語で置かないこと）は
//! [`the_guard_files_never_spell_the_tokens_out_not_even_inside_comments`] が、見張りの置き場
//! （共有 crate の `tests/`）のうち例外表に載らない全ファイルを生テキストで見て縛る。
//! [`scan_tokens`] はコメントを除去するので、コメントへ逐語で植えても見張りは 1 件も
//! 拾わないまま `rg -l` の母数だけが動く。
//!
//! # 例外表が暗黙に増えない形
//!
//! 例外表は `const` なのでソースの編集でしか増えないが、それだけでは「ついでに 1 行足す」を
//! 止められない。そこで次の 3 つを併せて要求する。
//!
//! - 件数を別の定数（[`ALLOWED_DIRECT_CALLS_COUNT`]・[`ALLOWED_GLOBAL_CAPTURE_COUNT`]）に
//!   逐語で持ち、表と一致しなければ赤にする。項目の追加は**表と件数の 2 箇所**の編集になる。
//! - 各項目に理由（空でない文字列）を要求し、ファイル 1 件を逐語で指すことを要求する。
//! - 表に載っているのに実際には当たりが無い項目（陳腐化した例外）を赤にする。
//!   例外は「今そこにある事情」だけを表すので、事情が消えたら表からも消える。
//!
//! # 「0 件なら緑」への較正
//!
//! ⑴⑵⑶ はいずれも「違反 0 件なら緑」の形で、**道具が壊れていても緑**になる。よって
//! 判定に使う関数はすべて純関数として切り出し、見本で両側（当たる／当たらない）を固定する。
//! 加えて実データ側にも陽性を要求する——例外表の全項目に実際の当たりがあること、
//! 除外した共有 crate の定義には確かに当たりがあること、
//! 既知の crate が確かに dev-dependency として共有 crate を引いていること。

mod workspace_scan;

use std::collections::{BTreeMap, BTreeSet};

use workspace_scan::{
    Hit, allowed_paths, files_that_must_not_spell_the_tokens, has_dev_dependency_on,
    manifest_fixture, manifest_lines, mentions_crate, production_dependencies_on, raw_occurrences,
    raw_scan_sources, read_source, render, scan_sources, scan_tokens, stale_entries, unlisted,
    walk_workspace_sources, workspace_manifests,
};

// ---------------------------------------------------------------------------
// 走査語（逐語で置かないため 2 片に割る。module doc を参照）
// ---------------------------------------------------------------------------

/// 捕捉先をスレッドへ差す素の呼出。
const TOKEN_WITH_DEFAULT: &str = concat!("with_", "default(");
/// スレッドの既定を差す素の呼出。`tracing::subscriber` 側と `tracing::dispatcher` 側の
/// 両方の関数に当たる。
const TOKEN_SET_DEFAULT: &str = concat!("set_", "default(");
/// プロセス全体へ捕捉先を据える呼出。
const TOKEN_SET_GLOBAL_DEFAULT: &str = concat!("set_global_", "default(");
/// 上の 3 つの `subscriber::` つきの綴り。`(` を付けないので、呼出のほか `use … as` の別名と、
/// 呼ばずに渡す形にも当たる。
const TOKEN_SUBSCRIBER_WITH_DEFAULT: &str = concat!("subscriber::with_", "default");
/// 同上。
const TOKEN_SUBSCRIBER_SET_DEFAULT: &str = concat!("subscriber::set_", "default");
/// 同上。
const TOKEN_SUBSCRIBER_SET_GLOBAL_DEFAULT: &str = concat!("subscriber::set_global_", "default");
/// 上の 3 つの関数を `as` で別名にする綴り。`subscriber::` を前に置かない形
/// （`use tracing::subscriber::{…}` の波括弧の中と、`tracing::dispatcher` 側の別名）に当たる。
const TOKEN_WITH_DEFAULT_ALIAS: &str = concat!("with_", "default as");
/// 同上。
const TOKEN_SET_DEFAULT_ALIAS: &str = concat!("set_", "default as");
/// 同上。
const TOKEN_SET_GLOBAL_DEFAULT_ALIAS: &str = concat!("set_global_", "default as");
/// 共有 crate の全スレッド捕捉の窓口。`(` を付けないので、取り込み（`use`）と、呼ばずに渡す形にも当たる。
const TOKEN_INSTALL_GLOBAL_CAPTURE: &str = concat!("install_global_capture_", "all");

/// ⑴ の走査語。
// shortcut: 波括弧の中で別名を付けずに取り込み（`use …::{…}`）、呼ばずに渡す形は当たらない
// （どの行にも修飾も `(` も `as` も現れない）。関数名だけの語を足すと説明や別の識別子に当たって
// 偽陽性が膨らむので足さない。走査器が `use` の木を読むようになったら塞ぐ。
fn direct_call_tokens() -> Vec<&'static str> {
    vec![
        TOKEN_WITH_DEFAULT,
        TOKEN_SET_GLOBAL_DEFAULT,
        TOKEN_SET_DEFAULT,
        TOKEN_SUBSCRIBER_WITH_DEFAULT,
        TOKEN_SUBSCRIBER_SET_GLOBAL_DEFAULT,
        TOKEN_SUBSCRIBER_SET_DEFAULT,
        TOKEN_WITH_DEFAULT_ALIAS,
        TOKEN_SET_GLOBAL_DEFAULT_ALIAS,
        TOKEN_SET_DEFAULT_ALIAS,
    ]
}

/// ⑵ の走査語。
fn global_capture_tokens() -> Vec<&'static str> {
    vec![TOKEN_INSTALL_GLOBAL_CAPTURE]
}

// ---------------------------------------------------------------------------
// 例外表
// ---------------------------------------------------------------------------

/// 共有機構の**定義**が置かれた領域。⑴⑵ の走査から外す唯一の領域。
///
/// 外すのは `src/` だけで、共有 crate の `tests/` は走査する（`tests/` の較正が持つ
/// 意図的な素の呼出は、例外表の項目として扱うのが正しい）。
const KIT_DEFINITION_PREFIX: &str = "crates/log-capture-kit/src/";

/// ⑴ の例外表（相対パス・理由）。
///
/// 載る理由は各項の理由欄が持つ。件数は [`ALLOWED_DIRECT_CALLS_COUNT`] が逐語で持つ（ここには書かない）。
const ALLOWED_DIRECT_CALLS: &[(&str, &str)] = &[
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
const ALLOWED_DIRECT_CALLS_COUNT: usize = 17;

/// ⑵ の別表（相対パス・理由）。
const ALLOWED_GLOBAL_CAPTURE: &[(&str, &str)] = &[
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
const ALLOWED_GLOBAL_CAPTURE_COUNT: usize = 4;

// ---------------------------------------------------------------------------
// 走査（⑴⑵）
// ---------------------------------------------------------------------------

/// 見張りの対象（共有 crate の定義を除いた全ソース）。
fn watched_sources() -> Vec<String> {
    walk_workspace_sources()
        .into_iter()
        .filter(|p| !p.starts_with(KIT_DEFINITION_PREFIX))
        .collect()
}

/// 共有 crate の定義（走査から外した領域）。
fn kit_definition_sources() -> Vec<String> {
    walk_workspace_sources()
        .into_iter()
        .filter(|p| p.starts_with(KIT_DEFINITION_PREFIX))
        .collect()
}

// ---------------------------------------------------------------------------
// manifest（⑶⑷）
// ---------------------------------------------------------------------------

/// 共有 crate のパッケージ名。
const KIT_PACKAGE: &str = "log-capture-kit";

/// フィーチャ名。TOML は `"…"` も `'…'` も許すので、引用符を含めずに照らす。
const FEATURE_ENV_FILTER: &str = "env-filter";

/// `env-filter` を宣言してよい唯一の crate。
const ENV_FILTER_OWNER: &str = "wintf";

/// 共有 crate の `env-filter` フィーチャを有効にしているか（純関数）。
///
/// フィーチャ名を含む行が、次のどれかで共有 crate に結び付けば宣言とみる。
///
/// - 行そのものが共有 crate を名指す（1 行の依存宣言と、`[features]` の配列の
///   `"<共有 crate>/env-filter"` の項。配列を複数行に割った形も、項の行が自分で名指す）。
/// - 共有 crate を名指す鍵の行から、次に `=` を含む行までの間にある（インライン表の中の
///   複数行の配列。[`kit_default_enables_env_filter`] と同じ読み方）。
/// - 行のある下位表が共有 crate のもの（見出しが名指すか、名前を変えた下位表の中の
///   `package = ` の行が名指す）。
// shortcut: 鍵の行から続く値は次に = を含む行で終わる（同じインライン表の後ろの鍵でも切れる）。配列を取る鍵が features のほかに増えたら鍵の名で読む
// shortcut: 行そのものの名指しは項を分けて読まない（同じ行に共有 crate の名前と別の crate の env-filter が並んでも当たる＝厳しい側へ倒れる）。偽の当たりが実際に出たら項ごとに読む
fn declares_env_filter_feature(src: &str) -> bool {
    let lines = manifest_lines(src);
    // 名前を変えた下位表（`[dev-dependencies.<別名>]`）は、中の `package = ` の行だけが共有 crate を名指す。
    let renamed: BTreeSet<&str> = lines
        .iter()
        .filter(|l| !l.is_header)
        .filter(|l| {
            l.text.split_once('=').is_some_and(|(key, value)| {
                key.trim() == "package" && mentions_crate(value, KIT_PACKAGE)
            })
        })
        .map(|l| l.section.as_str())
        .collect();
    let mut in_kit = false;
    lines.iter().any(|l| {
        if l.is_header {
            in_kit = false;
            return false;
        }
        let names_kit = mentions_crate(&l.text, KIT_PACKAGE);
        if l.text.contains('=') {
            in_kit = names_kit;
        }
        l.text.contains(FEATURE_ENV_FILTER)
            && (names_kit
                || in_kit
                || mentions_crate(&l.section, KIT_PACKAGE)
                || renamed.contains(l.section.as_str()))
    })
}

/// 共有 crate の自分の `[features]` の `default` が `env-filter` を含むか（純関数）。
///
/// 複数行の配列も読むため、`default` の鍵の行から次の鍵の行までを `default` の値とみる。
// shortcut: default の配列に直に書いた env-filter だけを見る（default が挙げる別のフィーチャが env-filter を含む形は当たらない）。共有 crate の [features] に env-filter を含むフィーチャを足すときは、たどる読みに替える
fn kit_default_enables_env_filter(src: &str) -> bool {
    let mut in_default = false;
    manifest_lines(src).iter().any(|l| {
        if l.is_header || l.section != "features" {
            in_default = false;
            return false;
        }
        if let Some((key, _)) = l.text.split_once('=') {
            in_default = key.trim() == "default";
        }
        in_default && l.text.contains(FEATURE_ENV_FILTER)
    })
}

// ---------------------------------------------------------------------------
// ⑴ 捕捉先を直接差す呼出
// ---------------------------------------------------------------------------

#[test]
fn no_direct_capture_call_lives_outside_the_shared_crate_and_the_allow_table() {
    let hits = scan_sources(&watched_sources(), &direct_call_tokens());
    let violations = unlisted(&hits, ALLOWED_DIRECT_CALLS);
    assert!(
        violations.is_empty(),
        "共有機構を迂回して捕捉先を直接差している箇所がある。\
         共有 crate（log_capture_kit）の窓口を使うか、やむを得ない場合は理由付きで \
         ALLOWED_DIRECT_CALLS へ明示的に追加すること:\n{}",
        render(&violations)
    );
}

#[test]
fn every_direct_call_exception_still_has_a_real_hit() {
    // 「違反 0 件」は道具が壊れていても成立する。表の全項目に実際の当たりがあることを
    // 要求すると、走査が空振りしていれば必ず赤になる（＝上の検査の非空虚性の担保）。
    let hits = scan_sources(&watched_sources(), &direct_call_tokens());
    let stale = stale_entries(&hits, ALLOWED_DIRECT_CALLS);
    assert!(
        stale.is_empty(),
        "例外表に載っているのに当たりが 1 件も無い（走査が空振りしているか、事情が消えた）: {stale:?}"
    );
}

#[test]
fn the_direct_call_allow_table_declares_its_own_size_and_reasons() {
    assert_eq!(
        ALLOWED_DIRECT_CALLS.len(),
        ALLOWED_DIRECT_CALLS_COUNT,
        "例外表の件数が宣言と食い違う。項目の追加は表と件数の 2 箇所を明示的に編集すること"
    );
    for (path, reason) in ALLOWED_DIRECT_CALLS {
        assert!(!reason.trim().is_empty(), "例外には理由が要る: {path}");
        assert!(
            !path.contains('*') && path.ends_with(".rs"),
            "例外はファイル 1 件を逐語で指すこと（総括的な指定は暗黙の増加を許す）: {path}"
        );
    }
}

#[test]
fn the_shared_crate_definition_really_holds_the_direct_calls() {
    // 除外が「効いている」ことの陽性側。除外領域には確かに直接呼出があり、
    // 除外を外せば上の見張りは赤になる（＝除外が飾りでない）。
    let hits = scan_sources(&kit_definition_sources(), &direct_call_tokens());
    let files: BTreeSet<String> = hits.iter().map(|h| h.path.clone()).collect();
    assert_eq!(
        files,
        BTreeSet::from([
            "crates/log-capture-kit/src/capture.rs".to_string(),
            "crates/log-capture-kit/src/filter.rs".to_string(),
            "crates/log-capture-kit/src/global.rs".to_string(),
        ]),
        "共有機構の定義箇所が動いている。ログ捕捉の硬化機構の定義はワークスペースで 1 箇所に保つ決まりである"
    );
}

#[test]
fn the_guard_files_never_spell_the_tokens_out_not_even_inside_comments() {
    let mut tokens = direct_call_tokens();
    tokens.extend(global_capture_tokens());

    // 較正: 生テキスト走査はコメントを除かない。除いてしまうと本検査は恒真になる
    //（コメント除去を通す上の検査は、コメントへ植えた走査語を 1 件も拾わない）。
    let planted = format!(
        "// 説明: かつては tracing::subscriber::{TOKEN_WITH_DEFAULT}sub, || {{}}); と書いていた"
    );
    // 素の部分一致なので、修飾つきの綴りと、それと重なる裸の綴りの両方が当たる。
    assert_eq!(
        raw_occurrences(&planted, &tokens),
        vec![
            (1usize, TOKEN_WITH_DEFAULT.to_string()),
            (1usize, TOKEN_SUBSCRIBER_WITH_DEFAULT.to_string()),
        ],
        "コメントの中でも生テキスト走査は当たらねばならない（当たらないなら本検査は恒真）"
    );

    // 2 つの例外表に載るもの（意図して走査語を書くファイル）だけを除く。
    let mut allowed = allowed_paths(ALLOWED_DIRECT_CALLS);
    allowed.extend(allowed_paths(ALLOWED_GLOBAL_CAPTURE));
    let violations = raw_scan_sources(&files_that_must_not_spell_the_tokens(&allowed), &tokens);
    assert!(
        violations.is_empty(),
        "走査語はコメントの中も含めて逐語で書いてはいけない。\
         ⒜ 見張りが自分自身を違反として拾い ⒝ 着手前インベントリの `rg -l` による\
         捕捉サイト計数の母数が黙って動く（コメントは見張りが除去するが `rg` は除去しない）。\
         concat! で 2 片に割ること:\n{}",
        render(&violations)
    );
}

// ---------------------------------------------------------------------------
// ⑵ 全スレッド捕捉
// ---------------------------------------------------------------------------

#[test]
fn every_use_of_the_all_thread_capture_is_listed_with_a_reason() {
    let hits = scan_sources(&watched_sources(), &global_capture_tokens());
    let violations = unlisted(&hits, ALLOWED_GLOBAL_CAPTURE);
    assert!(
        violations.is_empty(),
        "全スレッド捕捉は既定の捕捉 API と意味論が違う（窓の外・他スレッドのイベントも入る）。\
         利用するファイルは理由付きで ALLOWED_GLOBAL_CAPTURE へ明示的に追加すること:\n{}",
        render(&violations)
    );
}

#[test]
fn every_all_thread_capture_exception_still_has_a_real_hit() {
    let hits = scan_sources(&watched_sources(), &global_capture_tokens());
    let stale = stale_entries(&hits, ALLOWED_GLOBAL_CAPTURE);
    assert!(
        stale.is_empty(),
        "別表に載っているのに当たりが 1 件も無い（走査が空振りしているか、利用が消えた）: {stale:?}"
    );
}

#[test]
fn the_all_thread_capture_table_declares_its_own_size_and_reasons() {
    assert_eq!(
        ALLOWED_GLOBAL_CAPTURE.len(),
        ALLOWED_GLOBAL_CAPTURE_COUNT,
        "別表の件数が宣言と食い違う。項目の追加は表と件数の 2 箇所を明示的に編集すること"
    );
    for (path, reason) in ALLOWED_GLOBAL_CAPTURE {
        assert!(!reason.trim().is_empty(), "別表には理由が要る: {path}");
        assert!(
            !path.contains('*') && path.ends_with(".rs"),
            "別表はファイル 1 件を逐語で指すこと: {path}"
        );
    }
}

// ---------------------------------------------------------------------------
// ⑶ 依存方向
// ---------------------------------------------------------------------------

/// 共有 crate を dev-dependency として引いている crate（実測の陽性側・較正）。
const KNOWN_DEV_DEPENDENTS: &[&str] = &[
    "areka",
    "areka-emo-atlas",
    "areka-emo-compose",
    "areka-emo-present",
    "areka-emo-text",
    "areka-ghost",
    "areka-kanade",
    "areka-seriko",
    "areka-sylphya",
    "wintf",
];

/// 共有 crate を本番の依存に持ってよいテスト専用の crate。それ自身が製品側の依存に現れないことは
/// `alloc_count_guard_test.rs` が見張る。
const TEST_ONLY_KIT_DEPENDENTS: &[&str] = &["alloc-count-kit"];

#[test]
fn the_shared_crate_never_appears_in_a_production_dependency_table() {
    let mut violations: Vec<String> = Vec::new();
    for (name, text) in workspace_manifests(KIT_PACKAGE) {
        let lines = production_dependencies_on(&text, KIT_PACKAGE);
        if TEST_ONLY_KIT_DEPENDENTS.contains(&name.as_str()) {
            assert!(
                !lines.is_empty(),
                "例外の表に載るのに共有 crate を引いていない: {name}"
            );
            continue;
        }
        for line in lines {
            violations.push(format!(
                "  crates/{name}/Cargo.toml:{} [{}] {}",
                line.line, line.section, line.text
            ));
        }
    }
    assert!(
        violations.is_empty(),
        "共有 crate はテスト専用で、製品側の依存に現れてはいけない:\n{}",
        violations.join("\n")
    );
}

#[test]
fn the_shared_crate_is_actually_pulled_in_as_a_dev_dependency() {
    // 較正: 上の検査が「manifest を 1 つも読めていないから空」で通っていないことを示す。
    let manifests = workspace_manifests(KIT_PACKAGE);
    assert!(
        manifests.len() > 15,
        "manifest の列挙が極端に少ない＝走査が空振りしている疑い: {} 件",
        manifests.len()
    );
    let dev: BTreeMap<String, bool> = manifests
        .iter()
        .map(|(name, text)| (name.clone(), has_dev_dependency_on(text, KIT_PACKAGE)))
        .collect();
    for known in KNOWN_DEV_DEPENDENTS {
        assert_eq!(
            dev.get(*known),
            Some(&true),
            "共有 crate を dev-dependency として引いているはずの crate で検出できない: {known}"
        );
    }
}

// ---------------------------------------------------------------------------
// ⑷ env-filter フィーチャ
// ---------------------------------------------------------------------------

#[test]
fn only_one_crate_declares_the_env_filter_feature() {
    let owners: BTreeSet<String> = workspace_manifests(KIT_PACKAGE)
        .into_iter()
        .filter(|(_, text)| declares_env_filter_feature(text))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        owners,
        BTreeSet::from([ENV_FILTER_OWNER.to_string()]),
        "フィーチャはワークスペースで統合されるので、1 crate が env-filter を宣言すると \
         全 crate から capture_under_filter が届く。宣言してよいのは wintf だけ"
    );
    // 各 crate の宣言のほかに 2 つの道がある（どちらも全 crate へ届く）。
    assert!(
        !kit_default_enables_env_filter(&read_source("crates/log-capture-kit/Cargo.toml")),
        "共有 crate の [features] の default に env-filter を入れると全 crate へ届く"
    );
    assert!(
        !declares_env_filter_feature(&read_source("Cargo.toml")),
        "根の [workspace.dependencies] の共有 crate の項で env-filter を付けると \
         workspace = true で引く全 crate へ届く"
    );
}

#[test]
fn the_direct_call_allow_table_has_no_duplicate_entries() {
    // 同じパスが 2 度載ると、件数の宣言を通ったまま実質の例外が 1 件減る。
    let unique: BTreeSet<&str> = allowed_paths(ALLOWED_DIRECT_CALLS).into_iter().collect();
    assert_eq!(
        unique.len(),
        ALLOWED_DIRECT_CALLS_COUNT,
        "例外表に重複した項目がある: {:?}",
        allowed_paths(ALLOWED_DIRECT_CALLS)
    );
}

#[test]
fn the_all_thread_capture_table_has_no_duplicate_entries() {
    let unique: BTreeSet<&str> = allowed_paths(ALLOWED_GLOBAL_CAPTURE).into_iter().collect();
    assert_eq!(
        unique.len(),
        ALLOWED_GLOBAL_CAPTURE_COUNT,
        "別表に重複した項目がある: {:?}",
        allowed_paths(ALLOWED_GLOBAL_CAPTURE)
    );
}

// ---------------------------------------------------------------------------
// 純関数の較正
// ---------------------------------------------------------------------------

fn sample_hits() -> Vec<Hit> {
    vec![
        Hit::new("crates/demo/src/a_tests.rs", 12, TOKEN_WITH_DEFAULT),
        Hit::new("crates/demo/src/b_tests.rs", 34, TOKEN_SET_DEFAULT),
        Hit::new("crates/demo/tests/c_test.rs", 56, TOKEN_SET_GLOBAL_DEFAULT),
    ]
}

#[test]
fn unlisted_is_empty_only_while_every_hit_is_in_the_allow_table() {
    let full = [
        ("crates/demo/src/a_tests.rs", "理由 A"),
        ("crates/demo/src/b_tests.rs", "理由 B"),
        ("crates/demo/tests/c_test.rs", "理由 C"),
    ];
    assert_eq!(
        unlisted(&sample_hits(), &full),
        Vec::new(),
        "全件が表に載っていれば違反は 0 件"
    );
}

#[test]
fn unlisted_returns_the_hit_whose_exception_was_dropped() {
    // 較正: 「0 件なら緑」の検査は道具が壊れていても緑になるので、
    // 例外を 1 件外したときに確かにその 1 件が返ることを固定する。
    let short = [
        ("crates/demo/src/a_tests.rs", "理由 A"),
        ("crates/demo/tests/c_test.rs", "理由 C"),
    ];
    assert_eq!(
        unlisted(&sample_hits(), &short),
        vec![Hit::new(
            "crates/demo/src/b_tests.rs",
            34,
            TOKEN_SET_DEFAULT
        )],
        "例外表から外した 1 件だけが返るはず"
    );
}

#[test]
fn stale_entries_names_the_exception_that_no_longer_has_a_hit() {
    let with_ghost = [
        ("crates/demo/src/a_tests.rs", "理由 A"),
        ("crates/demo/src/b_tests.rs", "理由 B"),
        ("crates/demo/tests/c_test.rs", "理由 C"),
        ("crates/demo/src/gone.rs", "もう当たりが無い"),
    ];
    assert_eq!(
        stale_entries(&sample_hits(), &with_ghost),
        vec!["crates/demo/src/gone.rs".to_string()],
        "当たりを失った例外だけが返るはず"
    );
    assert_eq!(
        stale_entries(&sample_hits(), &with_ghost[..3]),
        Vec::<String>::new(),
        "全項目に当たりがあれば陳腐化は 0 件"
    );
}

#[test]
fn scanning_finds_the_token_only_when_it_is_real_code() {
    // 走査そのものの両側。`scan_tokens` の較正は workspace_scan_test.rs にもあるが、
    // 本見張りが渡す語集合でも成立することをここで固定する。
    let live = format!("    tracing::subscriber::{TOKEN_WITH_DEFAULT}sub, || {{}});");
    assert_eq!(
        scan_tokens(&live, &direct_call_tokens()),
        vec![(1usize, TOKEN_SUBSCRIBER_WITH_DEFAULT.to_string())],
        "素の直接呼出は 1 件として出るはず（修飾つきの綴りが先に当たり、裸の綴りは重ねて数えない）"
    );

    let commented =
        format!("// かつては tracing::subscriber::{TOKEN_WITH_DEFAULT}sub, || {{}}); と書いていた");
    assert_eq!(
        scan_tokens(&commented, &direct_call_tokens()),
        Vec::new(),
        "コメントの中の走査語は違反ではない"
    );

    let global = format!("    let sink = {TOKEN_INSTALL_GLOBAL_CAPTURE}();");
    assert_eq!(
        scan_tokens(&global, &global_capture_tokens()),
        vec![(1usize, TOKEN_INSTALL_GLOBAL_CAPTURE.to_string())],
        "全スレッド捕捉の窓口も 1 件として出るはず"
    );
    assert_eq!(
        scan_tokens(&global, &direct_call_tokens()),
        Vec::new(),
        "⑴ の語集合は全スレッド捕捉の窓口に当たってはいけない（表を取り違える）"
    );
}

#[test]
fn an_uncalled_all_thread_capture_is_detected() {
    let uncalled = format!("    let sink = SINK.get_or_init({TOKEN_INSTALL_GLOBAL_CAPTURE});");
    assert_eq!(
        scan_tokens(&uncalled, &global_capture_tokens()).len(),
        1,
        "呼ばずに関数の値として渡す形を検知できていない"
    );
}

#[test]
fn an_aliased_import_or_an_uncalled_direct_capture_is_detected() {
    // `use … as` の別名と `(` 無しの渡し方。どちらも `(` つきの裸の綴りには当たらない。
    let aliased = format!("use tracing::{TOKEN_SUBSCRIBER_WITH_DEFAULT} as scoped;\n");
    assert_eq!(
        scan_tokens(&aliased, &direct_call_tokens()),
        vec![(1usize, TOKEN_SUBSCRIBER_WITH_DEFAULT.to_string())],
        "`use … as` の別名を検知できていない"
    );
    let uncalled = format!(
        "    let a = tracing::{TOKEN_SUBSCRIBER_SET_DEFAULT};\n    \
         let b = tracing::{TOKEN_SUBSCRIBER_SET_GLOBAL_DEFAULT};\n"
    );
    assert_eq!(
        scan_tokens(&uncalled, &direct_call_tokens()),
        vec![
            (1usize, TOKEN_SUBSCRIBER_SET_DEFAULT.to_string()),
            (2usize, TOKEN_SUBSCRIBER_SET_GLOBAL_DEFAULT.to_string()),
        ],
        "呼ばずに渡す形を検知できていない"
    );
    // `subscriber::` を前に置かない別名（波括弧の中と、dispatcher 側）。
    let braced = format!(
        "use tracing::subscriber::{{{TOKEN_WITH_DEFAULT_ALIAS} scoped, {TOKEN_SET_GLOBAL_DEFAULT_ALIAS} global}};\n\
         use tracing::dispatcher::{TOKEN_SET_DEFAULT_ALIAS} local;\n"
    );
    assert_eq!(
        scan_tokens(&braced, &direct_call_tokens()),
        vec![
            (1usize, TOKEN_WITH_DEFAULT_ALIAS.to_string()),
            (1usize, TOKEN_SET_GLOBAL_DEFAULT_ALIAS.to_string()),
            (2usize, TOKEN_SET_DEFAULT_ALIAS.to_string()),
        ],
        "波括弧の中の別名と dispatcher 側の別名を検知できていない"
    );
}

/// 見本の依存行（共有 crate を引く素の形）。
const KIT_DEP_LINE: &str = "log-capture-kit = { path = \"../log-capture-kit\" }";

#[test]
fn a_production_dependency_on_the_shared_crate_is_a_violation() {
    for section in ["dependencies", "build-dependencies"] {
        let src = manifest_fixture(section, KIT_DEP_LINE);
        let found = production_dependencies_on(&src, KIT_PACKAGE);
        assert_eq!(
            found.len(),
            1,
            "[{section}] の共有 crate 依存は違反として出るはず: {found:?}"
        );
        assert_eq!(found[0].line, 6, "行番号は元の manifest のもの");
        assert_eq!(found[0].section, section);
    }
}

#[test]
fn a_dev_dependency_on_the_shared_crate_is_not_a_violation() {
    for section in ["dev-dependencies", "target.'cfg(windows)'.dev-dependencies"] {
        let src = manifest_fixture(section, KIT_DEP_LINE);
        assert_eq!(
            production_dependencies_on(&src, KIT_PACKAGE),
            Vec::new(),
            "[{section}] は開発側なので違反ではない"
        );
        assert!(
            has_dev_dependency_on(&src, KIT_PACKAGE),
            "[{section}] は開発側の依存として検出されるはず"
        );
    }
}

#[test]
fn a_target_specific_production_dependency_is_still_a_violation() {
    let src = manifest_fixture("target.'cfg(windows)'.dependencies", KIT_DEP_LINE);
    assert_eq!(
        production_dependencies_on(&src, KIT_PACKAGE).len(),
        1,
        "プラットフォーム別の製品側依存も違反"
    );
}

#[test]
fn a_sub_table_production_dependency_is_still_a_violation() {
    // `[dependencies.log-capture-kit]` の形。見出し自身が名前を持つので行の中身には現れない。
    let src = "[package]\nname = \"demo\"\n\n[dependencies.log-capture-kit]\npath = \"../log-capture-kit\"\n";
    let found = production_dependencies_on(src, KIT_PACKAGE);
    assert_eq!(found.len(), 1, "下位表の形も拾うはず: {found:?}");
    assert!(found[0].is_header, "見出し行 1 件として報告されるはず");
}

#[test]
fn a_commented_out_dependency_is_not_a_violation() {
    let src = manifest_fixture(
        "dependencies",
        "# log-capture-kit = { path = \"../log-capture-kit\" }",
    );
    assert_eq!(
        production_dependencies_on(&src, KIT_PACKAGE),
        Vec::new(),
        "コメントアウトされた依存は違反ではない"
    );

    let trailing = manifest_fixture(
        "dependencies",
        "tracing-subscriber = { workspace = true } # log-capture-kit ではない",
    );
    assert_eq!(
        production_dependencies_on(&trailing, KIT_PACKAGE),
        Vec::new(),
        "行末コメントの中の名前を拾ってはいけない"
    );
}

#[test]
fn a_hash_inside_a_quoted_value_is_not_a_comment() {
    // 較正: コメント除去が乱暴だと引用符の中で行が切れ、依存行が消えて違反を見落とす。
    let src = "[dependencies]\ndemo = { git = \"https://example.invalid/x#tag\", package = \"log-capture-kit\" }\n";
    assert_eq!(
        production_dependencies_on(src, KIT_PACKAGE).len(),
        1,
        "引用符の内側の # で行を切ってはいけない"
    );
}

#[test]
fn the_env_filter_feature_is_detected_only_when_it_is_actually_declared() {
    let on = manifest_fixture(
        "dev-dependencies",
        "log-capture-kit = { path = \"../log-capture-kit\", features = [\"env-filter\"] }",
    );
    assert!(declares_env_filter_feature(&on), "宣言を検出できていない");

    // インライン表の中の配列を複数行に割った形。鍵の行にフィーチャ名が無い。
    let multi_line = manifest_fixture(
        "dev-dependencies",
        "log-capture-kit = { path = \"../log-capture-kit\", features = [\n    \"env-filter\",\n] }",
    );
    assert!(
        declares_env_filter_feature(&multi_line),
        "複数行の配列で書いた宣言を見落としている"
    );
    // 次の鍵の行で値は終わる（後ろの別の依存のフィーチャを拾わない）。
    let next_key = manifest_fixture(
        "dev-dependencies",
        "log-capture-kit = { path = \"../log-capture-kit\", features = [\n] }\n\
         tracing-subscriber = { workspace = true, features = [\n    \"env-filter\",\n] }",
    );
    assert!(
        !declares_env_filter_feature(&next_key),
        "次の鍵の行の依存のフィーチャを共有 crate の宣言と誤読している"
    );

    let off = manifest_fixture("dev-dependencies", KIT_DEP_LINE);
    assert!(
        !declares_env_filter_feature(&off),
        "フィーチャ指定の無い依存を宣言と誤読している"
    );

    let commented = manifest_fixture(
        "dev-dependencies",
        "# log-capture-kit = { path = \"../log-capture-kit\", features = [\"env-filter\"] }",
    );
    assert!(
        !declares_env_filter_feature(&commented),
        "コメントアウトされた宣言を拾ってはいけない"
    );

    let other_crate = manifest_fixture(
        "dev-dependencies",
        "tracing-subscriber = { workspace = true, features = [\"env-filter\"] }",
    );
    assert!(
        !declares_env_filter_feature(&other_crate),
        "共有 crate 以外の依存のフィーチャを拾ってはいけない"
    );
}

#[test]
fn the_env_filter_feature_is_detected_in_a_features_array_split_over_lines() {
    // `[features]` の配列を複数行に割った形。鍵の行は共有 crate を名指さず、項の行が名指す。
    let split = "[features]\nfiltered = [\n    \"log-capture-kit/env-filter\",\n]\n";
    assert!(
        declares_env_filter_feature(split),
        "複数行の配列の中の項（共有 crate のフィーチャの名指し）を見落としている"
    );
    // 別の crate のフィーチャの名指しは宣言ではない。
    let other = "[features]\nfiltered = [\n    \"tracing-subscriber/env-filter\",\n]\n";
    assert!(
        !declares_env_filter_feature(other),
        "共有 crate ではない crate のフィーチャの名指しを拾ってはいけない"
    );
}

#[test]
fn the_env_filter_feature_is_detected_in_a_renamed_sub_table() {
    // 下位表の名前を変えて共有 crate を引く形。見出しは名指さず、`package = ` の行だけが名指す。
    // `package = ` の行は features の行の後ろにあってもよい。
    for body in [
        "package = \"log-capture-kit\"\nfeatures = [\"env-filter\"]\n",
        "features = [\n    \"env-filter\",\n]\npackage = \"log-capture-kit\"\n",
    ] {
        let renamed = format!("[dev-dependencies.lck]\n{body}");
        assert!(
            declares_env_filter_feature(&renamed),
            "名前を変えた下位表の宣言を見落としている: {renamed:?}"
        );
    }
    // 別の crate の名前を変えた下位表は宣言ではない。
    let other =
        "[dev-dependencies.ts]\npackage = \"tracing-subscriber\"\nfeatures = [\"env-filter\"]\n";
    assert!(
        !declares_env_filter_feature(other),
        "共有 crate ではない crate の下位表を拾ってはいけない"
    );
    // 印は下位表 1 つの中だけに効く（次の下位表のフィーチャを拾わない）。
    let next_table = "[dev-dependencies.lck]\npackage = \"log-capture-kit\"\n\n\
                      [dev-dependencies.tracing-subscriber]\nfeatures = [\"env-filter\"]\n";
    assert!(
        !declares_env_filter_feature(next_table),
        "次の下位表のフィーチャを共有 crate の宣言と誤読している"
    );
}

/// TOML の 2 つの引用符（基本の文字列と、そのままの文字列）。
const TOML_QUOTES: [char; 2] = ['"', '\''];

#[test]
fn single_quoted_env_filter_is_detected() {
    let on = manifest_fixture(
        "dev-dependencies",
        "log-capture-kit = { path = '../log-capture-kit', features = ['env-filter'] }",
    );
    assert!(
        declares_env_filter_feature(&on),
        "単引用符の宣言を見落としている"
    );
}

#[test]
fn env_filter_in_the_kit_default_features_is_detected() {
    for q in TOML_QUOTES {
        let one_line = format!(
            "[features]\ndefault = [{q}env-filter{q}]\nenv-filter = [{q}dep:tracing-subscriber{q}]\n"
        );
        assert!(
            kit_default_enables_env_filter(&one_line),
            "default の 1 行の配列を見落としている: {one_line:?}"
        );
        let multi_line =
            format!("[features]\ndefault = [\n    {q}env-filter{q},\n]\nenv-filter = []\n");
        assert!(
            kit_default_enables_env_filter(&multi_line),
            "default の複数行の配列を見落としている: {multi_line:?}"
        );
    }
    // 今の形: フィーチャを定義するだけで default には入れない。
    let off = "[features]\ndefault = []\nenv-filter = [\"dep:tracing-subscriber\"]\n";
    assert!(
        !kit_default_enables_env_filter(off),
        "フィーチャの定義を default と誤読している"
    );
}

#[test]
fn env_filter_in_workspace_dependencies_is_detected() {
    for q in TOML_QUOTES {
        let inline = format!(
            "[workspace.dependencies]\nlog-capture-kit = {{ path = {q}crates/log-capture-kit{q}, features = [{q}env-filter{q}] }}\n"
        );
        assert!(
            declares_env_filter_feature(&inline),
            "根の 1 行の項を見落としている: {inline:?}"
        );
        let sub_table = format!(
            "[workspace.dependencies.log-capture-kit]\npath = {q}crates/log-capture-kit{q}\nfeatures = [{q}env-filter{q}]\n"
        );
        assert!(
            declares_env_filter_feature(&sub_table),
            "根の下位表の項を見落としている: {sub_table:?}"
        );
    }
    // 根の今の形: 共有 crate ではない依存が env-filter を付けている。
    let other = "[workspace.dependencies]\ntracing-subscriber = { version = \"0.3\", features = [\"env-filter\"] }\n";
    assert!(
        !declares_env_filter_feature(other),
        "共有 crate ではない根の項を拾ってはいけない"
    );
}

#[test]
fn manifest_lines_track_the_section_and_drop_comments() {
    let src = "# 先頭コメント\n[package]\nname = \"demo\"\n\n[dev-dependencies]\n# 説明\nlog-capture-kit = { path = \"../log-capture-kit\" } # 行末\n";
    let lines = manifest_lines(src);
    let last = lines.last().expect("最終行があるはず");
    assert_eq!(last.line, 7, "行番号は元のソースのもの");
    assert_eq!(last.section, "dev-dependencies");
    assert!(
        !last.text.contains("行末"),
        "行末コメントが残っている: {last:?}"
    );
    assert!(
        !lines.iter().any(|l| l.text.contains("説明")),
        "コメント専用行が残っている"
    );
}
