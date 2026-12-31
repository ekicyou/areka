# Brief: file-watch-directives

> 2026-12-22 `/kiro-discovery` で起票。SSP で動いている「悪役令嬢クローディア」（検体 `claudia`）が使うイベントとタグを areka と突き合わせ、担当の無いものから選んだ 6 本の 3 本目。開発者が 6 本の起票を承認した。

## Problem

- **利用者**: クローディアの売りである「Claude Code の様子を見て声をかける」機能が、areka では動かない。返事待ちや作業の終わりを知らせない。
- **ゴーストの作者**: 外のアプリが書くファイルの変化を、台本だけで受け取れない。

クローディアは起動のときに `%USERPROFILE%\.claude\sessions` のフォルダと、その中のセッションごとのファイルに見張りを立てる（`ghost/master/dic/normal/yaya_claudecode.dic`）。

## Current State

起票のときの実測（main `bd05caa76`）:

- `\![execute,filewatch]` は、出どころで実行を制限するタグの表 `crates/areka-runtime/src/script_restriction.rs` に「未実装」の行として載っているだけ。働きは無い。完了 `areka-P0-script-security-level` の要件は、タグの実装と失敗のイベントを「そのタグを実装する spec が作る」と書いている。
- `\![cancel,filewatch]`・`OnExecuteFileWatchChange`・`OnExecuteFileWatchFailure` は `crates/` に 0 件。
- ファイルの変化を OS から受け取る仕組みは areka に無い（`ReadDirectoryChanges`・`FindFirstChangeNotification` を `crates/` で検索して 0 件）。
- 網羅台帳には行を足せない。正典の写し `doc/ukadoc-coverage/catalog.toml` は 2026-08-24 のもので、この 4 項目が入っていない。写しの更新は `ukadoc-catalog-refresh` が持つ。

正典（ukadoc を 2026-12-22 に引いた・要旨・SSP 2.8.91）:

- `\![execute,filewatch,パス,オプション…]`（https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-execute-filewatch ）
  - 相対パスは `ghost/master/` からの相対。
  - `--async=イベントまたは識別子`: `On` で始まる文字列なら、そのイベントが代わりに起きる。
  - `--debounce=ミリ秒`: 変化が止んでからこの時間だけ待ち、1 回にまとめて知らせる。変化が止まなくても、最初の変化から指定した時間の 3 倍で知らせる。省略は 500、0 は待たない。
  - ファイルは、更新・作成・削除を知らせる。まだ無いファイルも指定できるが、置き場のフォルダは要る。
  - フォルダは、直下の作成・削除・名前の変更・更新があったことだけを知らせる。どのファイルかは知らせず、下のフォルダの中も見ない。
  - 同じパスをもう一度指定すると、前の指定が置き換わる。ゴーストの終了ですべて解除される。
  - 外部から来た台本では実行できない。
- `\![cancel,filewatch,パス]`: 見張りを解く。該当が無ければ無視する。
- `OnExecuteFileWatchChange`: Reference0＝`--async` の文字列、1＝指定したパスの文字列そのもの、2＝変化の種類（ファイルは `modified`・`created`・`deleted`、フォルダは `changed`・`deleted`）、3＝フルパス。
- `OnExecuteFileWatchFailure`: Reference0 と 1 は同じ、2＝理由（`notauthorized`・`invalid`・`notfound`・`limit`）。`--async` に `On` で始まる名前を付けたときは、その名前の後ろに `Failure` を付けたイベントになる。`limit` は SSP 全体で見張るフォルダの種類が 63 を超えるとき。

## Desired Outcome

- 上の決まりどおりに、変化と失敗が正しい名前と Reference で届く。
- 返った台本が、ふつうの返事と同じに再生される。
- ゴーストの終了と切り替えで、見張りがすべて解かれる。
- areka でクローディアを動かし、Claude Code のセッションの開始と返事待ちに声をかけることを実機で確かめる。

## Approach

提案（未決）:

- OS の変化の知らせを受け取る。変わった時点を OS が知らせるので、周期で見に行かない。
- 見張りの部品を 1 つ作り、見張るフォルダごとに 1 つの登録を持つ。同じフォルダの中のファイルの見張りは、その登録を分け合う。
- 「続く変化を 1 回にまとめる」の判定は、時刻と変化の並びを受け取る純粋な関数にし、偽の時刻でテストする。
- パスは Windows の決まりで正規化し、2 つの指定が同じ場所かを比べる。Reference1 には、台本が書いた文字列をそのまま返す。

採らなかった案: 外部クレート `notify` を使う。Win32 の関数は `crates/tool-bindings` の一覧から作る決まりがあり、必要な関数は数個で足りる見込み。要件の段でもう一度比べる。

## Scope

- **In**: `\![execute,filewatch]`・`\![cancel,filewatch]`・2 つのイベントと `--async` の名前・`--debounce`・失敗の理由 4 つ・制限の表の行を働かせること・終了と切り替えでの片付け・受け口の表の行・決定論のテスト・クローディアでの実機の確かめ。
- **Out**: `\![execute,schedule-add]`・`\![execute,schedule-delete]` など、同じ版で増えたほかのタグ。見張ったファイルの中身を読むこと（読むのは SHIORI）。網羅台帳の行（写しが古い間は足せない）。

## Boundary Candidates

- OS の知らせを受ける部品（登録・解除・フォルダの消失）。
- まとめて知らせる判定（純粋な関数）。
- 台本の受け口と、kanade へイベントを渡す所。

## Out of Boundary

- 台本の出どころの判定の仕組みは変えない。表の 1 行を働かせるだけにする。

## Upstream / Downstream

- **Upstream**: なし。着手の前に検体 `claudia.nar` を差し替える必要も無い（今の検体が filewatch を使っている）。
- **Downstream**: `script-impact-tiers`（影響の段の表に `\![execute,filewatch]` を載せている）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - `ukadoc-catalog-refresh`: 先に着地していたら、この spec が台帳の行の状態と担当を書く。後になるなら、そちらが行を足すときに書く。
  - `timer-raise-directives`・`inputbox-user-input` など `consumer_ledger.rs` に行を足す spec とは同じウェーブに置かない。
  - クローディアの同じ機能は、音（`sound-canon-tags`）・通知領域のアイコン（`tasktray-ghost-icon`）・`\C`（`balloon-append-tags`）・`\![timerraise]`（`timer-raise-directives`）も使う。どれも待たずに着地できる。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M（10〜14 タスク）。要件定義は Opus。
- テストで使うフォルダは `target\` の下に作る。
- `unsafe` には `// SAFETY:` を書く。Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. 見張れるフォルダの数の上限。SSP は全体で 63。areka の作りに合わせて決め、超えたら `limit` を返す。
2. ネットワークのフォルダと、取り外せるドライブの扱い。OS の知らせが届かない場所で `notfound` を返すか。
3. トークの再生中に変化が届いたとき、割り込むか待つか。クローディアの辞書は、話している最中に割り込むことがある前提で `\C` を付けている。SSP で測って確かめる。
4. ゴーストが見張れる場所を絞るか。推奨は絞らない（SHIORI の DLL は同じ場所をすでに読める）。
5. ネットワーク更新と再読込でゴーストを起こし直したときに、見張りを引き継ぐか解くか。推奨は解く（クローディアは `OnBoot` で立て直す）。ただし更新の後に `OnBoot` が届くかを確かめる。

## 申し送り（`script-impact-tiers` より・2026-12-26）

- `design.md` の「見張りの側は何も足さない」は、`script-impact-tiers` が先に着地していたら当たらない。`\![execute,filewatch]` は高なので、受け口 `FileWatchCueSink` が `begin_talk` で控えを作り、線へ送れた後に影響の記録 `record_command` を呼ぶ。
- 中と高の担当を並べたテスト（`impact_table_tests.rs` の `medium_and_high_commands_go_only_to_sinks_that_record`）の一覧に `FileWatchSink` を足す。足さないと赤になる。同じファイルの `no_tag_restricted_by_its_origin_goes_to_a_sink_that_records` は、制限の表に `execute,filewatch` の行が在るので、一覧に足したうえで、この行を例外にする（受け口が制限で断るのは、記録より前だからである）。
- `consumer_ledger_test_support.rs` に `execute,filewatch` の見本を足すと、`crates/areka/src/runtime_tests/script_impact_tests.rs` の `low_tags_reach_every_recording_sink_and_add_no_record` と `each_install_and_update_tag_is_sent_and_leaves_one_impact_record` が赤になる（インストール・更新・説明書の 3 つの受け口だけを登録して、記録の数と、中と高の見本の数（開く系を除く）を数えるため）。`FileWatchCueSink` の登録を足すか、この見本を対象から外す。
- 断ったときは影響の記録を残さない。`\![cancel,filewatch]` は低なので、記録は要らない。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: `script-impact-tiers` は着地済みで、設計は直してある。`crate-tangle-interface` の着地で `install/desk.rs` は 857 行になったが、足す 4 行は収まる。送出の檻の 2 つの関数は `kanade/actor.rs`（968）の 763 行目から先に在る。
- 順の約束: 降ろす理由の型 `Restart` と `take_down` の引数は `timer-raise-directives` が作る。その着地の後に実装し、2 つ目を作らない。
- 触るファイル: 設計のとおり。`crate-tangle-tests-home` が先に着地し、`crates/areka/src/{runtime_tests,session_tests}/` のテストは持ち主のクレートへ移る。新しい `file_watch_session_tests.rs` も移った先に置く。`Cargo.lock` が変わる（クレート `areka-file-watch` の行だけ）。`nicxlive-rs` も変えるので、後から入る側が作り直す。
- 数を固定するテスト: `timer-raise-directives` の後では、受け口は 14 → 15・起動の列は 16 → 17 になる。
- 規模: 40 タスク。先に要るもの: 上の順だけ。優先度の区分: C。要件定義のモデル: 済み（実装から始める）。
