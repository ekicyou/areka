//! 期限つきの降ろしと見張りの張りの呼び手を、呼び手の側の 4 crate（本体・`areka-runtime`・`areka-input`・`areka-session`）の `src` を歩いて固める構造の試験。`areka-ghost` の実装の中は数えない。

use std::collections::BTreeSet;
use std::path::Path;

// ============================ 期限つきの降ろしと見張りの張りを呼ぶ所

/// 走査の字面: 期限つきの降ろし・見張りの張り・予算を受ける入口の呼び出し・上限の定数を渡す所と、全部の席を降ろす繰り返しへ期限を渡す所。
const DEADLINE_CALL_TOKENS: [&str; 6] = [
    ".shutdown_within(",
    ".arm(",
    "end_session_from(",
    "end_session(",
    "limit: SESSION_END_SHIORI_LIMIT",
    "Some(WaitBudget",
];

/// 本番ソースでそれらを呼んでよい行（`crates/` からの相対パス＝`<crate>/<src の中のパス>`・前後の空白を落とした行）。
/// OS のセッションの終了の受け手が定数で予算を作り、土台を止める関数と一緒に渡して後始末を呼ぶ 3 行・
/// 後始末が全部の席の降ろしへ期限を渡す 1 行・全部の席を降ろす繰り返しが期限つきで降ろす 1 行・
/// `GhostSession` の委譲の 6 行だけ。
const ALLOWED_DEADLINE_CALLS: [(&str, &str); 6] = [
    (
        "areka-session/seat_reaper.rs",
        "let (result, fired) = runtime.shutdown_within(reason, budget);",
    ),
    (
        "areka/session_end_body.rs",
        "limit: SESSION_END_SHIORI_LIMIT,",
    ),
    (
        "areka/session_end_body.rs",
        "end_session(world, budget, reactor::stop);",
    ),
    (
        "areka/session_end_body.rs",
        "let Some(end) = end_session_from(world, budget) else {",
    ),
    (
        "areka-session/session_end.rs",
        "Some(WaitBudget { started, limit }),",
    ),
    (
        "areka-session/ghost_seats_shutdown.rs",
        "Some(budget) => session.shutdown_within(reason, budget),",
    ),
];

/// 本体（`crates/areka/src/`）・`crates/areka-runtime/src/`・`crates/areka-input/src/`・`crates/areka-session/src/` の本番 `.rs`（テストとテストの土台＝
/// `_tests.rs`・`_support.rs` を除く）を `(<crate>/<src の中のパス>, 本文)` で集める。定義の側の `areka-ghost` は歩かない。
fn production_sources() -> Vec<(String, String)> {
    fn walk(krate: &str, root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        let entries = std::fs::read_dir(dir).unwrap_or_else(|e| {
            panic!("木を歩けない（走査が空振りする）: {} — {e}", dir.display())
        });
        for entry in entries {
            let path = entry.expect("ディレクトリ項目が読めない").path();
            if path.is_dir() {
                walk(krate, root, &path, out);
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !name.ends_with(".rs")
                || name.ends_with("_tests.rs")
                || name.ends_with("_support.rs")
            {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .expect("走査の根の下に無い")
                .to_string_lossy()
                .replace('\\', "/");
            let src = std::fs::read_to_string(&path).expect("本番ファイルが読めない");
            out.push((format!("{krate}/{rel}"), src));
        }
    }
    let mut out = Vec::new();
    for (krate, root) in [
        ("areka", Path::new(env!("CARGO_MANIFEST_DIR")).join("src")),
        (
            "areka-runtime",
            areka_session::crate_source_test_support::crate_path("areka-runtime", "src"),
        ),
        (
            "areka-input",
            areka_session::crate_source_test_support::crate_path("areka-input", "src"),
        ),
        (
            "areka-session",
            areka_session::crate_source_test_support::crate_path("areka-session", "src"),
        ),
    ] {
        let before = out.len();
        walk(krate, &root, &root, &mut out);
        assert!(
            out.len() > before,
            "{krate} の src に本番ファイルが 1 つも無い（走査が空振りしている）"
        );
    }
    out
}

/// 走査の当たり: 字面を含む行（註釈の行と関数の定義の行を除く）を `(相対パス, 行)` で集める。
fn deadline_call_sites(files: &[(String, String)]) -> BTreeSet<(String, String)> {
    files
        .iter()
        .flat_map(|(rel, src)| {
            src.lines()
                .map(str::trim)
                .filter(|line| !line.starts_with("//") && !line.contains("fn "))
                .filter(|line| DEADLINE_CALL_TOKENS.iter().any(|t| line.contains(t)))
                .map(move |line| (rel.clone(), line.to_owned()))
        })
        .collect()
}

/// 当たりと許可の差（表に無い当たり・当たりの無い表の行）。
fn deadline_call_mismatch(
    found: &BTreeSet<(String, String)>,
) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let allowed: BTreeSet<(String, String)> = ALLOWED_DEADLINE_CALLS
        .iter()
        .map(|(rel, line)| ((*rel).to_owned(), (*line).to_owned()))
        .collect();
    (
        found.difference(&allowed).cloned().collect(),
        allowed.difference(found).cloned().collect(),
    )
}

/// 本番ソースで期限つきの降ろしと見張りの張りを呼ぶのは、OS のセッションの終了の受け手（全部の席を降ろす繰り返しを経て）と
/// `GhostSession` の委譲だけ（表に無い当たりも、当たりの無い表の行も赤）。
#[test]
fn only_session_end_calls_the_bounded_shutdown() {
    let found = deadline_call_sites(&production_sources());
    assert_eq!(
        deadline_call_mismatch(&found),
        (vec![], vec![]),
        "期限つきの降ろし・見張りの張りの呼び出しが許可表と合わない（表に無い当たり・当たりの無い表の行）: {found:?}"
    );
}

/// 走査の較正: 本番ソースの写しから許可の行を 1 行消すと「当たりの無い表の行」、見張りの張りを
/// 1 行足すと「表に無い当たり」で赤になる（検査が空振りしていない）。
#[test]
fn deadline_call_scan_turns_red_on_one_line_removed_or_added() {
    let files = production_sources();

    let removed: Vec<(String, String)> = files
        .iter()
        .map(|(rel, src)| {
            let src = if rel == "areka/session_end_body.rs" {
                src.replace("limit: SESSION_END_SHIORI_LIMIT,", "")
            } else {
                src.clone()
            };
            (rel.clone(), src)
        })
        .collect();
    let (extra, missing) = deadline_call_mismatch(&deadline_call_sites(&removed));
    assert_eq!(
        (extra, missing),
        (
            vec![],
            vec![(
                "areka/session_end_body.rs".to_owned(),
                "limit: SESSION_END_SHIORI_LIMIT,".to_owned()
            )]
        ),
        "許可の行を 1 行消しても赤にならない"
    );

    let mut added = files.clone();
    added.push((
        "areka/main.rs".to_owned(),
        "let guard = probe.arm(budget);".to_owned(),
    ));
    let (extra, missing) = deadline_call_mismatch(&deadline_call_sites(&added));
    assert_eq!(
        (extra, missing),
        (
            vec![(
                "areka/main.rs".to_owned(),
                "let guard = probe.arm(budget);".to_owned()
            )],
            vec![]
        ),
        "見張りの張りを 1 行足しても赤にならない"
    );
}
