//! 合図の中身（台詞の文字を含む）を記録へ丸ごと書く行を、許可表と突き合わせる見張り。
//!
//! 合図は全部の受け口へ配られるので、担当外を読み飛ばす記録に中身を書くと台詞の文字がログのファイルに
//! 残る。そこでは `dola` の `CueCommand::kind`（種類の名前）を書く。中身を書いてよいのは、自分宛の
//! 命令の書き方の誤りを知らせる記録だけで、[`OWN_ADDRESS`] に載せる。
//!
//! 走査語は本ファイルの字面に逐語で現れないよう `concat!` で 2 片から組む
//! （`workspace_scan/mod.rs` の冒頭の約束と同じ）。

mod workspace_scan;

use workspace_scan::{
    files_that_must_not_spell_the_tokens, raw_scan_sources, render, scan_sources,
    walk_workspace_sources,
};

const TOKENS: [&str; 4] = [
    concat!("?cue", ".command"),
    concat!("?lost", ".command"),
    concat!("?dropped", ".command"),
    concat!("?c", "ue,"),
];

/// 自分宛の誤りの記録を 1 つずつ持つファイル（パスの順）。
const OWN_ADDRESS: [&str; 16] = [
    "crates/areka-ghost/src/prop_get_sink.rs",
    "crates/areka-ghost/src/prop_set_script_sink.rs",
    "crates/areka-ghost/src/prop_sink.rs",
    "crates/areka-ghost/src/script_raise_sink.rs",
    "crates/areka-runtime/src/call_cue.rs",
    "crates/areka-runtime/src/change_cue.rs",
    "crates/areka-runtime/src/move_cue.rs",
    "crates/areka-runtime/src/reload_cue.rs",
    "crates/areka-runtime/src/window_state_cue.rs",
    "crates/areka-runtime/src/zorder_cue.rs",
    "crates/areka-seriko/src/actor.rs",
    "crates/areka-seriko/src/actor_bind.rs",
    "crates/areka-seriko/src/actor_cast.rs",
    "crates/areka-session/src/readme/readme_cue.rs",
    "crates/areka/src/install/install_cue.rs",
    "crates/areka/src/update/update_cue.rs",
];

/// 表に無い所の当たり・同じファイルの 2 つ目の当たり・当たりの無い表の行は、どれも赤になる。
#[test]
fn only_own_address_faults_log_the_whole_cue_command() {
    let hits = scan_sources(&walk_workspace_sources(), &TOKENS);
    let mut found: Vec<&str> = hits.iter().map(|hit| hit.path.as_str()).collect();
    found.sort_unstable();
    assert_eq!(
        found,
        OWN_ADDRESS,
        "担当外の記録には `cue.command.kind()` を書く:\n{}",
        render(&hits)
    );
}

/// 較正: 見張りの置き場のファイルは走査語をコメントの中でも逐語で書かない。
#[test]
fn the_guard_files_never_spell_the_cue_command_tokens() {
    let spelled = raw_scan_sources(&files_that_must_not_spell_the_tokens(&[]), &TOKENS);
    assert!(
        spelled.is_empty(),
        "見張りの置き場に走査語が逐語で書かれている:\n{}",
        render(&spelled)
    );
}
