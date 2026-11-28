//! どっとさくらの実機で、シェルの別名のファイルの `\0\s[9]` が面 7・`\1\s[13]` が面 11 になる証跡。
//!
//! 華和梨は 32 ビットなので、仲介（i686）は窓口 `real-run-kit` が用意する。検体の写しと根は
//! `sample-ghost-kit` がワークツリーの `target\` の下に作る。答えの文は標準エラーへ証跡として出す。

use std::time::Duration;

use real_run_kit::{EndedBy, Launch, RealRun, Run};

/// 起動の終わりの目印（履歴に残る info）。
const REAL_WINDOWS: &str = "本物のゴースト窓を開きました";
/// 起動のトークの後の実行状態（talking が無くバルーンが在る）。`kanade=trace` の要求の記録に出る。
const BOOT_TALK_ENDED: &str = "status=Some(\"balloon(";
/// 別名だけで面 7・11 になる台本（JSON の文の中の逆斜線は 2 つ）。
const ALIAS_SCRIPT_ARGS: &str = r#"{"script":"\\0\\s[9]\\1\\s[13]\\e"}"#;
/// 解決できなかったときの seriko の記録（出てはならない）。
const UNRESOLVED: &str = "surface を解決できず";

fn exited(run: &Run, status: impl std::fmt::Debug) -> String {
    format!("子が終わりました（{status:?}）。\n{}", run.output())
}

fn shown(scope: u32, surface: u32) -> String {
    format!("OK:scope {scope}, surface {surface} as currently shown")
}

fn dump(run: &mut Run, scope: u32) -> String {
    run.call("dump_surface", &format!(r#"{{"scope":{scope}}}"#))
        .unwrap_or_else(|e| panic!("dump_surface を呼べませんでした: {e}\n{}", run.output()))
        .text
}

#[test]
#[ignore = "実機: 窓を開き、32 ビットの仲介で華和梨を起こす（排他テストの机で回す）"]
fn dot_sakura_alias_file_maps_s9_to_7_and_s13_to_11_on_real_boot() {
    let mut run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Sample {
            name: "dot_sakura".into(),
            balloon: Some("bottle".into()),
        })
        // 別名の読み込み（shell_target）と面の解決（seriko）の分岐、起動のトークの終わり（kanade）を見る。
        .rust_log("warn,areka_emo_present::shell_target=debug,areka_seriko=debug,kanade=trace")
        // 初回起動のトークが 60 秒を超える。締切は待ちごとに分けられず、どの待ちにも掛かる。
        .deadline(Duration::from_secs(240))
        .safety_exit(Duration::from_secs(300))
        .spawn();

    run.call_until("get_log", r#"{"log_type":"status"}"#, REAL_WINDOWS)
        .unwrap_or_else(|e| panic!("起動の終わりを読めませんでした: {e}\n{}", run.output()));
    // 再生中の台本は断られ、起動のトークの面が後から上書きもするので、トークの終わりを待つ。
    run.wait_for(BOOT_TALK_ENDED)
        .unwrap_or_else(|e| panic!("{}", exited(&run, e.status)));

    let before = [dump(&mut run, 0), dump(&mut run, 1)];
    let before_send = run.stdout().len();
    run.call_until("sakurascript", ALIAS_SCRIPT_ARGS, "OK")
        .unwrap_or_else(|e| panic!("sakurascript を呼べませんでした: {e}\n{}", run.output()));
    let sakura = run
        .call_until("dump_surface", r#"{"scope":0}"#, &shown(0, 7))
        .unwrap_or_else(|e| panic!("dump_surface を呼べませんでした: {e}\n{}", run.output()))
        .text;
    let kero = run
        .call_until("dump_surface", r#"{"scope":1}"#, &shown(1, 11))
        .unwrap_or_else(|e| panic!("dump_surface を呼べませんでした: {e}\n{}", run.output()))
        .text;
    let after_send = run
        .stdout()
        .get(before_send..)
        .unwrap_or_default()
        .to_owned();

    let ended = run.close();
    eprintln!("evidence: before scope 0: {}", before[0]);
    eprintln!("evidence: before scope 1: {}", before[1]);
    eprintln!("evidence: after \\0\\s[9]: {sakura}");
    eprintln!("evidence: after \\1\\s[13]: {kero}");
    assert_eq!(
        ended.by,
        EndedBy::UserClose,
        "利用者と同じ閉じ方で終わるはず。\n{}",
        run.output()
    );
    assert!(
        !before[0].starts_with(&shown(0, 7)) && !before[1].starts_with(&shown(1, 11)),
        "台本を流す前から面 7・11 だった（別名の証跡にならない）。\n{}",
        run.output()
    );
    assert!(
        !after_send.contains(UNRESOLVED),
        "台本の面を解決できなかった記録がある。\n{}",
        run.output()
    );
}
