//! areka 側で次の tick を起こす側（wintf の公開の口 `TickWaker`・`WakingSender` を使う所）が
//! 現に在るかの字面検査。
//!
//! 判断の中身は見ない——回すか省略するかの正しさは wintf の純関数の全組合せが見ており、
//! ここが守るのは**配線の抜け**だけである。起こし忘れると、門は正しく判断したまま
//! 反応しない画面更新を作ってしまう（発話中に表示が固まる形）。
//!
//! 「起きていないはず」は**主張しない**。起こした跡はプロセスで 1 組しか無く、本番経路が
//! 同じ跡を残すため、そちらの主張は他の検査の巻き添えで揺れる。

use areka_runtime::crate_source;
use areka_runtime::source_text_test_support::code_only;
use std::path::{Path, PathBuf};

/// 起こす側の一覧（見出し・中身・期待する呼出の字面）。並びは見出しの辞書順。
///
/// 見出しは `crates/` からの相対（crate の名前＋その `src/` の中のパス）である。1 つのファイルが
/// 起こし方を 2 つ使うときは**呼出ごとに 1 行**を置く。
const AREKA_PRODUCERS: [(&str, &str, &str); 71] = [
    (
        "areka-emo-text/actor_held.rs",
        crate_source!("areka-emo-text", "src/actor_held.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-emo-text/actor_present.rs",
        crate_source!("areka-emo-text", "src/actor_present.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-input/char_watch.rs",
        crate_source!("areka-input", "src/char_watch.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka-input/lib.rs",
        crate_source!("areka-input", "src/lib.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka-input/link_hover.rs",
        crate_source!("areka-input", "src/link_hover.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka-input/user_response.rs",
        crate_source!("areka-input", "src/user_response.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-placement/chain_realign.rs",
        crate_source!("areka-placement", "src/chain_realign.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-placement/dpi_sync.rs",
        crate_source!("areka-placement", "src/dpi_sync.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-placement/follow/move_shift.rs",
        crate_source!("areka-placement", "src/follow/move_shift.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-placement/follow/osuwari_watch.rs",
        crate_source!("areka-placement", "src/follow/osuwari_watch.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/adapter.rs",
        crate_source!("areka-runtime", "src/adapter.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/balloon_visibility_phase.rs",
        crate_source!("areka-runtime", "src/balloon_visibility_phase.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/balloon_visibility_phase.rs",
        crate_source!("areka-runtime", "src/balloon_visibility_phase.rs"),
        "TickWaker::new().wake_at(",
    ),
    (
        "areka-runtime/call_cue.rs",
        crate_source!("areka-runtime", "src/call_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/change_cue.rs",
        crate_source!("areka-runtime", "src/change_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/attach.rs",
        crate_source!("areka-runtime", "src/frame/attach.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/default_pos_query.rs",
        crate_source!("areka-runtime", "src/frame/default_pos_query.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/display_scaling.rs",
        crate_source!("areka-runtime", "src/frame/display_scaling.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/drain_fold.rs",
        crate_source!("areka-runtime", "src/frame/drain_fold.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/drain_resnap_defer.rs",
        crate_source!("areka-runtime", "src/frame/drain_resnap_defer.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/keyframe_motion.rs",
        crate_source!("areka-runtime", "src/frame/keyframe_motion.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/move_hold.rs",
        crate_source!("areka-runtime", "src/frame/move_hold.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/move_hold.rs",
        crate_source!("areka-runtime", "src/frame/move_hold.rs"),
        "TickWaker::new().wake_at(",
    ),
    (
        "areka-runtime/frame/scale_text.rs",
        crate_source!("areka-runtime", "src/frame/scale_text.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/frame/scale_text.rs",
        crate_source!("areka-runtime", "src/frame/scale_text.rs"),
        "TickWaker::new().wake_at(",
    ),
    (
        "areka-runtime/frame/timed_window.rs",
        crate_source!("areka-runtime", "src/frame/timed_window.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/hold.rs",
        crate_source!("areka-runtime", "src/hold.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka-runtime/hover_inject.rs",
        crate_source!("areka-runtime", "src/hover_inject.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/move_cue.rs",
        crate_source!("areka-runtime", "src/move_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/other_ghost_cue.rs",
        crate_source!("areka-runtime", "src/other_ghost_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/reload_cue.rs",
        crate_source!("areka-runtime", "src/reload_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/scaling_write.rs",
        crate_source!("areka-runtime", "src/scaling_write.rs"),
        "waking_channel()",
    ),
    (
        "areka-runtime/scope_build.rs",
        crate_source!("areka-runtime", "src/scope_build.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/scope_cue.rs",
        crate_source!("areka-runtime", "src/scope_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/seat_hidden.rs",
        crate_source!("areka-runtime", "src/seat_hidden.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/switch_assets.rs",
        crate_source!("areka-runtime", "src/switch_assets.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/switch_cue.rs",
        crate_source!("areka-runtime", "src/switch_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/talk_lifecycle.rs",
        crate_source!("areka-runtime", "src/talk_lifecycle.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/user_break_cue.rs",
        crate_source!("areka-runtime", "src/user_break_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/window_state_cue.rs",
        crate_source!("areka-runtime", "src/window_state_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-runtime/zorder_cue.rs",
        crate_source!("areka-runtime", "src/zorder_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-session/boot_guard/inbox.rs",
        crate_source!("areka-session", "src/boot_guard/inbox.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-session/ghost_seats.rs",
        crate_source!("areka-session", "src/ghost_seats.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-session/ghost_swap/director.rs",
        crate_source!("areka-session", "src/ghost_swap/director.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka-session/ghost_swap/director.rs",
        crate_source!("areka-session", "src/ghost_swap/director.rs"),
        "TickWaker::new().wake_at(",
    ),
    (
        "areka-session/ghost_swap/handover.rs",
        crate_source!("areka-session", "src/ghost_swap/handover.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-session/ghost_swap/mod.rs",
        crate_source!("areka-session", "src/ghost_swap/mod.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-session/readme/readme_cue.rs",
        crate_source!("areka-session", "src/readme/readme_cue.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-session/seat_reaper.rs",
        crate_source!("areka-session", "src/seat_reaper.rs"),
        "waking_channel()",
    ),
    (
        "areka-session/shell_balloon_switch.rs",
        crate_source!("areka-session", "src/shell_balloon_switch.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka-session/switch_copy.rs",
        crate_source!("areka-session", "src/switch_copy.rs"),
        "waking_channel()",
    ),
    (
        "areka/boot_handoff/desk.rs",
        crate_source!("areka", "src/boot_handoff/desk.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka/install/desk.rs",
        crate_source!("areka", "src/install/desk.rs"),
        "waking_channel()",
    ),
    (
        "areka/install/fetch_url.rs",
        crate_source!("areka", "src/install/fetch_url.rs"),
        "WakingSender<",
    ),
    (
        "areka/install/worker.rs",
        crate_source!("areka", "src/install/worker.rs"),
        "WakingSender<",
    ),
    (
        "areka/mcp/mod.rs",
        crate_source!("areka", "src/mcp/mod.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka/mcp/wait_user_response.rs",
        crate_source!("areka", "src/mcp/wait_user_response.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka/menu/readme_load.rs",
        crate_source!("areka", "src/menu/readme_load.rs"),
        "WakingSender<",
    ),
    (
        "areka/menu/readme_window.rs",
        crate_source!("areka", "src/menu/readme_window.rs"),
        "waking_channel()",
    ),
    (
        "areka/menu/thumbnail.rs",
        crate_source!("areka", "src/menu/thumbnail.rs"),
        "TickWaker::new().wake_at(",
    ),
    (
        "areka/menu/trigger.rs",
        crate_source!("areka", "src/menu/trigger.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka/os_notification/mod.rs",
        crate_source!("areka", "src/os_notification/mod.rs"),
        "waking_channel()",
    ),
    (
        "areka/reactor/desk.rs",
        crate_source!("areka", "src/reactor/desk.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka/reactor/tooltip.rs",
        crate_source!("areka", "src/reactor/tooltip.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka/reactor/trial.rs",
        crate_source!("areka", "src/reactor/trial.rs"),
        "TickWaker::new().wake_after(",
    ),
    (
        "areka/roots/desk.rs",
        crate_source!("areka", "src/roots/desk.rs"),
        "waking_channel()",
    ),
    (
        "areka/seat_cues.rs",
        crate_source!("areka", "src/seat_cues.rs"),
        "waking_channel()",
    ),
    (
        "areka/settings/mod.rs",
        crate_source!("areka", "src/settings/mod.rs"),
        "WakingSender<",
    ),
    (
        "areka/tick_gate_config.rs",
        crate_source!("areka", "src/tick_gate_config.rs"),
        "TickWaker::new().wake()",
    ),
    (
        "areka/update/desk.rs",
        crate_source!("areka", "src/update/desk.rs"),
        "waking_channel()",
    ),
    (
        "areka/update/worker.rs",
        crate_source!("areka", "src/update/worker.rs"),
        "WakingSender<",
    ),
];

#[test]
fn every_areka_producer_wakes_the_tick() {
    for (label, src, call) in AREKA_PRODUCERS {
        assert!(
            code_only(src).contains(call),
            "{label}: 起こす呼出（{call}）が無い"
        );
    }
}

/// wintf に依存できない背景のエンジンで、線へ届けた後に配送の知らせ（`areka_actor::delivered`）を
/// 出す所（見出し・中身・呼出の数）。知らせは本体の `tick_gate_config` が次の tick の起床へ結ぶ。
const DELIVERY_REPORTERS: [(&str, &str, usize); 4] = [
    (
        "areka-kanade/actor_stop.rs",
        crate_source!("areka-kanade", "src/actor_stop.rs"),
        2,
    ),
    (
        "areka-mcp/tools/bridge.rs",
        crate_source!("areka-mcp", "src/tools/bridge.rs"),
        1,
    ),
    (
        "areka-reactor/reactor_thread/mod.rs",
        crate_source!("areka-reactor", "src/reactor_thread/mod.rs"),
        1,
    ),
    (
        "areka-sylphya/guardian.rs",
        crate_source!("areka-sylphya", "src/guardian.rs"),
        1,
    ),
];

#[test]
fn every_background_engine_reports_its_deliveries() {
    for (label, src, calls) in DELIVERY_REPORTERS {
        assert_eq!(
            code_only(src).matches("areka_actor::delivered()").count(),
            calls,
            "{label}: 届けた後の知らせの数が違う"
        );
    }
}

// 上の検査は表に載っている行しか見ない。ここから下は逆向きに、木の中で公開の口を使う
// ファイルが全部名簿に載っているかを見る。

/// `dir` 配下の本番 `.rs` を集める（テストのファイルは除く）。
fn production_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("木を歩けない（検査が空振りする）: {} — {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("ディレクトリ項目が読めない").path();
        if path.is_dir() {
            production_rs_files(&path, out);
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".rs")
            || name.ends_with("_tests.rs")
            || name.ends_with("test_support.rs")
        {
            continue;
        }
        out.push(path);
    }
}

/// この本文が wintf の起こす口を使っているか。
fn uses_the_waker(code: &str) -> bool {
    ["TickWaker", "WakingSender", "waking_channel"]
        .iter()
        .any(|name| code.contains(name))
}

/// 本体・`areka-emo-text`・`areka-runtime`・`areka-input`・`areka-session`・`areka-placement` の `src` を歩く。
fn walk_roots() -> [(&'static str, PathBuf); 6] {
    [
        ("areka", Path::new(env!("CARGO_MANIFEST_DIR")).join("src")),
        (
            "areka-emo-text",
            areka_runtime::source_text_test_support::crate_path("areka-emo-text", "src"),
        ),
        (
            "areka-runtime",
            areka_runtime::source_text_test_support::crate_path("areka-runtime", "src"),
        ),
        (
            "areka-input",
            areka_runtime::source_text_test_support::crate_path("areka-input", "src"),
        ),
        (
            "areka-session",
            areka_runtime::source_text_test_support::crate_path("areka-session", "src"),
        ),
        (
            "areka-placement",
            areka_runtime::source_text_test_support::crate_path("areka-placement", "src"),
        ),
    ]
}

/// `crates/` からの相対パス（`<crate>/<src の中のパス>`・区切りは `/`）で、起こす口を使う
/// 本番ファイルを列挙する。
fn files_waking() -> Vec<String> {
    let mut found = Vec::new();
    for (krate, root) in walk_roots() {
        let mut files = Vec::new();
        production_rs_files(&root, &mut files);
        assert!(
            !files.is_empty(),
            "{krate} の src に本番ファイルが 1 つも無い（走査の根が空振りしている）"
        );
        found.extend(
            files
                .iter()
                .filter(|path| {
                    let src = std::fs::read_to_string(path).expect("本番ファイルが読めない");
                    uses_the_waker(&code_only(&src))
                })
                .map(|path| {
                    let rel = path
                        .strip_prefix(&root)
                        .expect("走査の根の下に無い")
                        .to_string_lossy()
                        .replace('\\', "/");
                    format!("{krate}/{rel}")
                }),
        );
    }
    found.sort();
    found.dedup();
    found
}

/// 木の中で起こす口を使う本番ファイルは、1 つ残らず `AREKA_PRODUCERS` に載っている。
///
/// 逆向きも同時に見る——表の行が現物のどのファイルにも当たらなければ、走査が壊れて
/// 0 件を返している（そのときは何を消しても緑になる）。
#[test]
fn the_areka_table_lists_every_file_that_wakes_the_tick() {
    let found = files_waking();
    assert!(
        !found.is_empty(),
        "走査が 1 件も見つけていない（検査そのものが壊れている）"
    );
    for rel in &found {
        assert!(
            AREKA_PRODUCERS.iter().any(|(label, _, _)| rel == label),
            "起こす口を使っているのに AREKA_PRODUCERS に載っていない: {rel}"
        );
    }
    for (label, _, _) in AREKA_PRODUCERS {
        assert!(
            found.iter().any(|rel| rel == label),
            "AREKA_PRODUCERS の行が現物のどのファイルにも当たらない: {label}"
        );
    }
}
