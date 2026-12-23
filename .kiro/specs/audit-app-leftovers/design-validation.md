# 設計レビュー: audit-app-leftovers

- 日付: 2026-12-23
- 対象: `design.md`（`d654e57`）
- 判定: **GO**（重大な問題 0 件・小さな指摘 6 件）
- 調べ方: 設計が挙げた場所のソースを開いて読み、正規表現と検索を走らせた。対象のクレートは Windows 専用なので、組み立てもテストの実行もしていない。

## 1. 要約

設計が書いた型・見える範囲・モジュールの道・テストの組み立ては、読んだソースと矛盾しない。要件 1〜7 はどれも、置き場と直し方が決まっている。残る指摘は、使わなくなる取り込みの消し忘れなど、実装の途中で直せるものだけである。

## 2. 重大な問題

無し。

## 3. ソースと突き合わせた結果

| 確かめた事柄 | 結果 |
|---|---|
| 件 1 の行数 | C1 の正規表現を 13 ファイルに当て、67 行だった。範囲を広げた検索（`N.N`・「仕様」・「裁定」・「設計」など）でも、直し漏れになる文字列は見つからなかった。`sample_path_guard_test.rs` 394 行目の「予定タスク」は要件の対象外である |
| テストが字面で引く記録の文 | 「実表示寸で連鎖を再解決」「初期配置を確定」「記憶から戻した組の判断」は、直した後の文にも残る。消す部分を引く所は `crates/`・`tools/`・`doc/` に無い |
| `shut_down_timed` の型 | `GhostSession::shutdown` と `GhostRuntime::shutdown` は `Err` の型が違う（`windows_core` のエラーと `GhostShutdownError`）が、`E` の総称で両方を受けられる。どちらも `self` を取るので `FnOnce` で合う |
| 降ろす所の記録 | 名・段・欄の並び・文・件数は今と同じである。`ghost_switch_down_ms` の出所は `areka_session::ghost_session` の下に変わるが、`RULES` で「状態」に残る。この道は `log_history_tests.rs` 712〜715 行目が固定している。古い出所の名を引く所は無い |
| 取り込みの整理 | `Instant` は `ghost_switch_boot.rs` の `take_down` だけが `ghost_switch.rs` から受けている。`ChangeRequestRaw` は `ghost_switch_entry.rs` が `use super::*` で受けて本番のコードで使うので、私有にしても見え、警告も出ない見込みである |
| T1 | `BalloonMissing` は「結線は成り立たず、`LogSink` の起動は成功する」ための形で、既存のテストも同じ使い方をしている |
| T2 | `boot_with_gate` は最初に `resolve_with_shell` を呼び、descript を読んだ後でシェルのフォルダを確かめる。`seriko.defaultsurfacedirectoryname` が無ければ `master` を選ぶので、`expected` は設計の値と一致する。`is_benign_boot_error` に当たるのは起点の消失だけなので、`fallback_boot_failed` に届く |
| T3 | `unload` の台本が無いと、偽の SHIORI が panic し、SHIORI のアクターの join が失敗して `Err` になる。同じ台本を使う `take_down_reports_down_only_when_shutdown_succeeds` と同じ道である。台本の閉包は起こすたびに 1 回呼ばれるので、回数で切り替えられる |
| T4・T5 | 欄の名の一覧は `message` を含む昇順で、設計の列と合う。`record` は振った番号を返し、番号はプロセスで重ならない |
| `LINE_TAG` の道 | `balloon_visibility::phase::test_support` は `test-support` で公開され、本体のテストは今も同じ所の `notify_timeout` を使っている |
| `BalloonWiring` を外す影響 | 型は `areka-input` に在り、可視性の相は `BalloonHover` だけを読む。`BalloonWiring` を引くのは `areka-input` のポインタと箱の操作の処理で、`frame_system` を回すテストは通らない |
| `event` の 39 か所 | 全部を開き、表の形と合うことを見た。段の条件は後ろの `filter` に残り、借用の寿命も `events_named` の戻りで足りる。引用符つきで比べる 1 か所の `event` は文字列で渡されているので、同じ行に当たる |
| 件 3 の 7 か所 | どこも書ける置き場へ植えていて、失敗をわざと作る所は無い |
| 1,000 行の上限 | 一番長い `with_default_guard_test.rs`（987 行）と `drain_resnap.rs`（973 行）は文字列だけの変更である。`ghost_switch_test_support.rs` は 899 行から約 911 行になる |
| 見張りのテスト | 新しいファイルも依存も無いので、ファイルの一覧と依存の表の見張りは変わらない。直した文字列に、一時パスやログ捕捉の見張りが禁じる語は無い |

## 4. 小さな指摘

どれも GO の条件ではない。

1. **移す関数の範囲が書かれていない**: `ghost_switch_test_support.rs` は機能 `test-support` でも組まれる。`script_without_unload` を `pub(crate)` だけで移すと、テストでない組み立てで「使っていない」警告が出る。`#[cfg(test)] pub(crate) fn` と書く。
2. **C4・C5 で余る取り込み**: `balloon_visibility_phase_notice_tests.rs` 25 行目の `CapturedEvent` は `notice_lines` だけが使う。`ghost_switch_between_tests.rs` 6 行目の `ScriptedShioriBackend`・`ScriptedShioriBackendBuilder` は、移す関数だけが使う。設計が余る取り込みを消すと書いているのは C6 だけなので、C4 と C5 にも書く。
3. **`temp_path_guard_test.rs` 203 行目の「（裁定の背景）」**: 番号を消すと、何の裁定か分からない語だけが残る。要件 1 の目的（文だけで意味が分かる）に合わせ、括弧ごと消すのがよい。要件 1.2 は「残りの字を変えない」と定めるので、消すなら言い直す行が 8 行から 9 行に増える。
4. **`structure.md` の更新**: 507 行目が `expect.rs` の中身を `ExpectField`・`expect_one` と並べている。`events_containing` を足す作業を、完了のときの文書の更新に入れる。
5. **`use` の並び**: `ghost_switch.rs` の `ChangeRequestRaw` の行は、`areka_placement::seat` と `areka_runtime::frame` の間に置く。ほかの位置では整形の確かめで差が出る。
6. **T3 の台本**: `.get("username", Ok(None))` は `build` が補う既定と同じなので、無くても動く。`running_a` とそろえるために残してもよい。

## 5. 設計の良い点

- **置き場の理由がソースの制約から決まっている**: 降ろす部品はログの履歴の規則から、可視性の関数は依存の見張りから置き場を選び、選ばなかった形が何を壊すかも書いてある。
- **確かめられない事柄の扱いが具体的**: 走らせていない前提ごとに、外れたときに直す所と、止めて報告する条件がある。足すテストには、赤にする手が 1 本ずつ付いている。T3 は部品を作る前に今のコードで緑にするので、記録が変わらないことを前後で比べられる。

## 6. 判定

**GO**。要件をすべて満たす形が決まっていて、読んだ範囲のソースと食い違わない。組み立てと実行は Windows でしか確かめられないが、その前提は設計の「確かめていない前提」の表にある。

次の手順: 設計の議論で指摘 1〜5 を反映するかを決め、`/kiro-spec-tasks audit-app-leftovers` でタスクを作る。
