// tests/ghost.rs — ghost 統合テストのエントリポイント（#[path] mod 束ねのみ）。
//
// 本ファイルにテストロジックは置かず、実体は `tests/ghost/` 配下の各 `*_test.rs` に持つ。
//
// `spine_e2e_test.rs` は `ScriptedShioriBackend`/`RecordingSink` を定義し、boot〜close の各シナリオ（S1〜S7）の
// `#[test]` は子モジュール `spine_e2e_test_s*.rs` に置く。`real_pasta_test.rs`（env ゲート実 pasta 追験）は
// `spine_e2e_test` の `RecordingSink` を再利用する（`crate::spine_e2e_test::RecordingSink`）。
// `common` はテスト支援モジュール（i686 helper の解決 `resolve_helper_exe`／`resolve_helpers`・有界実行
// `run_bounded`／`run_bounded_shutdown`・システム変数 `test_system_vars`）。
#[path = "ghost/common.rs"]
mod common;
#[path = "ghost/emo2_greeting_e2e_test.rs"]
mod emo2_greeting_e2e_test;
#[path = "ghost/emo2_greeting_fixture.rs"]
mod emo2_greeting_fixture;
#[path = "ghost/real_pasta_test.rs"]
mod real_pasta_test;
#[path = "ghost/spine_e2e_test.rs"]
mod spine_e2e_test;
// `recorder`（交信記録デコレータ `Recorder`／`BoxedBackend`）はテスト支援モジュール。`emo2_greeting_e2e_test`
// と `snapshot_capture_test` が `crate::recorder::*` を使う。
#[path = "ghost/recorder.rs"]
mod recorder;
// `snapshot_capture_test`（env-gate 採取ハーネス）は `recorder` の `ExchangeRecord`／
// `ExchangeOutcome` を消費し、出力形式生成ロジック（`reconstruct_envelope`／
// `collect_first_get_snapshots`）を純関数として単体テストする。実採取は
// `AREKA_SHIORI_PASTA_DLL`＋`AREKA_SNAPSHOT_OUT` 両設定時のみ動作（欠落は silent skip）。
#[path = "ghost/snapshot_capture_test.rs"]
mod snapshot_capture_test;
// `sylphya_integration_test`（sylphya × ghost 結線 end-to-end）は
// `spine_e2e_test::RecordingSink` を再利用し、実 boot（mock shiori backend）を駆動して
// (1) boot 後の reader 実値解決（selfname 系／baseware）・(2) shutdown 全段成功（sylphya 段含む）・
// (3) username=Value → 初回 talk スナップショット包含（barrier フェンス・レース非依存）を確かめる。
#[path = "ghost/sylphya_integration_test.rs"]
mod sylphya_integration_test;
// `shiori4_fixture`（試験用の v4 DLL を置いたゴーストと、明示のターゲットで建てた helper の置き場）は
// テスト支援モジュール。`shiori4_helper_e2e_test` が使う。
#[path = "ghost/shiori4_fixture.rs"]
mod shiori4_fixture;
// `shiori4_helper_e2e_test`（実際の helper のプロセスと試験用の v4 DLL を `real_connect` で結ぶ e2e）。
#[path = "ghost/shiori4_helper_e2e_test.rs"]
mod shiori4_helper_e2e_test;
// `script_raise_e2e_test`（台本の `\![raise]`・`\![notify]` が本番の結線で SHIORI へ届き、返事が置き換える e2e）。
#[path = "ghost/script_raise_e2e_test.rs"]
mod script_raise_e2e_test;
// `shiori4_host_sink_e2e_test`（本番の結線の受け側を通す、問い合わせ・post・`OnHostComplete` の e2e）。
#[path = "ghost/shiori4_host_sink_e2e_test.rs"]
mod shiori4_host_sink_e2e_test;
// `sstp_query_test`（組つきの問い合わせが本番の結線で事実を持って返る e2e）。
#[path = "ghost/sstp_query_test.rs"]
mod sstp_query_test;
// `makoto_fixture`（試験用の MAKOTO の DLL を置いたゴーストと、本物の補助のプロセスでの起動）はテスト支援モジュール。
#[path = "ghost/makoto_fixture.rs"]
mod makoto_fixture;
// `makoto_helper_e2e_test`（本物の補助のプロセスと MAKOTO の DLL で、読み込みから変換、終了までを通す e2e）。
#[path = "ghost/makoto_helper_e2e_test.rs"]
mod makoto_helper_e2e_test;
