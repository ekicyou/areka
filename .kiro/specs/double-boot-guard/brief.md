# Brief: double-boot-guard

> 起票: 2026-12-12。区分 A・版に縛らない。

## Problem
areka を 2 回起こすと、何も言わずに 2 つ立つ。利用者は、ゴーストが隠れているのに気付かずもう 1 度起こしただけのことが多い。2 つの areka は同じ記憶の置き場を読み書きするので、見た目が増えるだけでは済まない（下の Current State）。スタートメニューに出る（`start-menu-entry`）と、2 回起こす機会はさらに増える。

## Current State
- 二重起動の確かめは無い。`--option bootunlock`（SSP の「二重起動チェックをスキップ」）と `standalone`（「起動中の SSP へ処理を任せない」）は、受けて何もしない語として記録だけする（`crates/areka/src/cli/parse.rs` の `WordNoop`）。
- 2 つ目が同じ記憶の置き場（`default_app_profile_dir()`＝`AREKA_PROFILE_DIR`／利用者ごとの置き場の `profile\areka`／exe の隣の `profile\areka`）で立つと、コードの読みでは次が起きる（実機では確かめていない）:
  - 1 つ目の「起動中の印」（`PersistKey::LastRunning`・`boot_resolve.rs` の `read_session_mark`）を見て「前回きれいに終わらなかった」と取り違え、最後に使ったゴーストでなく emo2 で立つ。
  - 2 つが同じ印・同じ窓の位置・同じ「最後に使ったもの」を書き合い、後に書いた方が勝つ。先に終わった方が、もう片方の印を消しうる。
  - MCP の番号は、空いている隣へずれる（2 つとも待ち受ける）。
- 起動の順（`crates/areka/src/main.rs` の `main`）: 起動オプションを読む → `--help`・`--offline-dump` は先に戻る → `readonly::engage` → `install::startup::resolve_boot`（`--install` と `initial_install.nar` をここで入れる＝置き場へ書く）→ 書けるかの確かめ → MCP の待受 → 窓。**確かめは `resolve_boot` より前に要る。**
- ゴーストを呼ぶ（`areka_session::ghost_call`）・`.nar` を入れる（`install::desk`）・窓を前へ出す道は、動いている areka の中には在る。外から頼む口は MCP だけ（番号は起動ごとに変わりうる）。

### 並べて起こしているテスト
- 実機のテストは `RealRun`（`crates/real-run-kit/src/launch.rs`）を通り、記憶の置き場の既定が走りごとに別のフォルダ（`<回>\profile`）。自分で渡す 4 本（`ghost_call_real_run`・`smoke_boot_loop_exit`・`stay_on_top_real_run`・`window_link_real_run`）も、それぞれ別のフォルダで、同じフォルダを使う走りは前の走りが終わってから次を起こす。`RealRun` を通らない `offline_dump_exe_test` は窓を出す前に戻る。
- 全体テストで同時に 2 つ立つのは、`startup_install_real_run.rs` の 2 本（同じ書庫の紺野ややめを入れる・`areka-test-parallel-flakes` の件 2）と、同じ実行ファイルの中に実機のテストが 2 本以上在るもの（`smoke_boot_loop_exit`・`reactor_real_run`・`reactor_menu_real_run` ほか）。**どれも記憶の置き場は別。**
- 測りの道具 `tools/perf/invoke-perf-run.ps1` は、`AREKA_PROFILE_DIR` が無ければ実行ファイルの隣の `profile\areka` を使う。同じ実行ファイルで 2 本を並べなければ当たらない。
- ほかのワークツリーの areka・winget で入れた areka・zip の areka は、それぞれ記憶の置き場が違う。

### 正典（SSP ヘルプ「起動オプション一覧」）
- `bootunlock`: 二重起動チェックをスキップ。
- `standalone`: 起動中の SSP へインストールやゴースト起動の処理を任せる仕組みを無効にし、必ず自分で行う。`bootunlock,standalone` を合わせると、警告なしで複数起こせる。
- `readonly`・`kiosk`: `bootunlock,standalone` が有効になり、二重起動チェックに一切干渉しない。
- `--install`・`--ghost`: 起動中の SSP が在れば、そちらへ引き渡す。
- 警告の文と形は書かれていない。

## Desired Outcome
- 同じ記憶の置き場で areka が動いているときにもう 1 度起こすと、2 つ目は立たず、動いている areka のゴーストが手前に出る。画面に出ていることが分かるので、警告の窓は出さない。
- 2 つ目に `--ghost`・`--install` が付いていれば、その頼みは動いている areka が引き受ける（黙って捨てない）。
- `--option bootunlock`・`standalone`・`readonly` は SSP と同じに効く。`bootunlock,standalone` か `readonly` を付ければ、今までどおり 2 つ目が立つ。
- 記憶の置き場が違う areka は、今までどおりいくつでも同時に立つ。全体テストの並べ方は変わらない。

## Approach
**見張る単位を「機械に 1 つ」でなく「記憶の置き場に 1 つ」にする。** 壊れる原因が同じ記憶の取り合いなので、原因の単位で断つ。記憶の置き場の正規化したパスから名前を作り、OS の名前つきの物（ミューテックスなど）を起動の初め（`resolve_boot` より前）に取る。取れなければ、動いている areka へ頼みを送って 0 で終わる。持ち主が落ちれば OS が手放すので、残った鍵の掃除は要らない。

採らなかった案:
- **機械に 1 つ（exe の名前や固定の名前で見張る）**: ワークツリーごとの開発・winget 版と zip 版の併用・並べて回す実機のテストが全部止まる。
- **警告の窓を出して選ばせる（SSP の形）**: メッセージボックスは使わない決めに反し、ほとんどの利用者の答えは「やめて今のを見せて」に決まっている。
- **起動中の印（`areka.last.running`）で見分ける**: 落ちた後の印と、動いている最中の印を区別できない。
- **MCP の待ち受けで見つける**: 番号が動き、待ち受けない起動（`--sstp-listen none`）も在る。

## Scope
- **In**: 記憶の置き場ごとの見張り・2 つ目の終わり方・動いている側のゴーストを手前に出すこと・`--ghost`／位置の引数／`--install`（`callghost`・`deletesource` を含む）の引き渡し・`bootunlock`／`standalone`／`readonly` の働き・1 つ目が終わる途中や答えないときの扱い・記録・`dist/README.txt`（起動オプションの表の「今の areka では何も変わりません」の 2 語と、`--install` の「起動中の areka には任せず」の行）・決定論テスト・本物の areka を 2 つ起こす実機のテスト 1 本。
- **Out**: SSP など、ほかのベースウェアが動いているかの確かめ・FMO と SSTP（`sstp-receive`）・`--ssf`・`--ukagaka-link`・`kiosk`・`.nar` の関連付け・記憶の置き場が違う areka どうしの調整。

## Boundary Candidates
- 見張り（記憶の置き場 → 取れた／動いている）。World も窓も知らない。
- 頼みの受け渡し（2 つ目が送る・動いている側が受けて、今ある入口〔ゴーストの呼び出し・インストール・窓を前へ〕へ渡す）。
- 起動オプションの語（`cli/parse.rs`）。

## Out of Boundary
- 起動中の印の決まり（`session_mark.rs`）。見張りが入れば、印を取り違える形は同じ置き場では起きなくなる。
- ゴーストの呼び出しとインストールの中身。
- 同じ areka の中で同じゴーストを 2 つの席に起こさない決まり（`seat_roster`）。

## Upstream / Downstream
- **Upstream**: ✅ `startup-options-core`・✅ `readonly-mode`・✅ `startup-install-option`・✅ `ghost-call`・✅ `user-data-root`。未着地の前提は無い。
- **Downstream**: `start-menu-entry`（2 回起こす機会が増える＝できれば、こちらを同じ版までに）・`sstp-receive`（起動中の areka へ任せる口を別に作らない）。

## Existing Spec Touchpoints
- **Extends**: 完了 `startup-options-core`（`bootunlock`・`standalone` に働きを持たせる）・完了 `startup-install-option`（動いている areka へ任せる）。
- **Adjacent**: `areka-test-parallel-flakes`（件 2 は、この spec が入っても記憶の置き場が別なので今のまま通る＝並べ方の決めは向こうの持ち物）・`tasktray-icon`（`main.rs`・トレイから呼び出せる口）。

## Constraints
- メッセージボックスは使わない。失敗は黙らない（`error!`・`warn!`）。
- 見張りの仕組みそのものが失敗したら（名前つきの物を作れない など）、起動を止めずに記録して立つ。
- 2 つ目の確かめは、置き場へ何か書く前に済ませる。`--help`・`--offline-dump` は見張りに関わらない。
- `readonly` は見張りを取らず、調べもしない（後から来る areka の邪魔をしない）。
- 記憶の置き場のパスは、大文字小文字・短い名前・リンクの違いで別物と数えない。記憶の置き場が普通のファイルや、まだ無いフォルダのとき（実機のテストが使う形）も落ちない。
- 受け渡しの口は同じ利用者の中だけに開き、外からの長すぎる・壊れた頼みは記録して捨てる。
- テストの手当て: 今のテストは変えずに全部緑のままにする。変えないと通らないテストが出たら、見張りの単位が広すぎないかを先に疑う。
- 実機のテストの置き場は `target\` の下だけ。

## 起票の見積もり（main `586f7da6`）
- **触るファイル**: `crates/areka/src/main.rs`（703・確かめの 1 か所と受け口の据え付け）・`crates/areka/src/cli/parse.rs`（709）と兄弟のテスト（2 語を「何もしない」と固定した `parse_tests.rs`・`parse_readonly_tests.rs`・`mod_tests.rs`）・見張りと受け渡しの新しいファイル・`crates/areka-session/src/boot_request.rs`（24）・呼び出しとインストールの入口の呼び手・`crates/tool-bindings/src/areka.txt` と `bindings.rs`（生成物）・`dist/README.txt`・新しい実機のテスト 1 本。
- **規模**: M（12〜17 タスク）。
- **先に要るもの**: 無し。
- **同じウェーブに置けない**: `main.rs`・`cli/parse.rs` を触る spec（`tasktray-icon`・`resident-ghost-rotation` が触るなら）。
- **優先度の区分**: A（2 つ目が emo2 で立つ取り違えを含む）。
- **要件定義のモデル**: Opus。
- **議題**（答えで作業が変わるものだけ）:
  1. 見張る単位: 推し＝記憶の置き場ごと。winget 版と zip 版は同時に立てる。
  2. 2 つ目を起こしたときの見せ方: 推し＝動いている全部のゴーストを手前に出して、2 つ目は黙って終わる。台詞は足さない（知らせの SHIORI イベントを作るかは別の話）。
  3. `--ghost`・`--install` の引き渡し: 推し＝両方引き渡す。`--ghost` は「他のゴーストを呼ぶ」と同じ動き（今のゴーストは残る）、すでに動いているゴーストなら手前に出すだけ。
  4. 1 つ目が終わる途中のとき: 推し＝数秒だけ待ち、空けばふつうに立つ（終わらせてすぐ起こし直す使い方を壊さない）。待っても空かず、頼みにも答えないときは、記録して立たずに終わる。

## 申し送り（end-task-helper-tree より）

- 起動中の印は、最後の席が止まってきれいな終わりが決まった時点で消える（`session_mark::end_seat_at_exit`）。印が無くても、前の areka がまだ降ろす途中で動いていることがある（普通に閉じたときで約 35 ms）。
- 論点: 見張りを放す時点を、印を消す時点とそろえるか、プロセスの終わりまで持つか。
- 参照: `.kiro/specs/completed/end-task-helper-tree/design.md` の「SessionMarkAtExit」。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）
- **前提の変化**: `log-file-retention` の着地で、`main` は `readonly::engage` の直後、`resolve_boot` より前に `log_file::start()` で記憶の置き場の `logs\` へ書き始める。見張りを `resolve_boot` の直前に置くと、Constraints の「置き場へ何か書く前に済ませる」を守れない。
- **決めること**: 見張りを `log_file::start()` より前に置くか、ログだけは例外にするか。同じ置き場の 2 つの areka が同じ日のログに書き足しても行は混ざらない（`log-file-retention` の要件 8）ので、2 つ目が終わった理由をログに残すには例外にする方がよい。
- **触るファイル**: `crates/areka/src/main.rs` は 726 行・`crates/areka-session/src/boot_resolve.rs` は 729 行になった。ほかは起票の見積もりのまま。
- **先に要るもの**: 無し。
- **規模**: 12〜17。**優先度の区分**: A。**要件定義のモデル**: Opus（プロセスの間の受け渡しは、SHIORI の補助プロセスの `WM_COPYDATA` が先例）。
- **古くなった記述**: Current State の「起動の順」（`log_file::start()` が抜けている）。

## 申し送り（`surface-restore-event` より・2026-12-24）

- 注文の席が `surface-restore-event` の制限モードの間は、引き渡された NAR を入れるが、イベントは送らない。`install/desk.rs` の `send_held` が、`Handoff` の依頼に `RaiseOutcome::NoReply` を返す。
- `sync_door` は、`request_close` から切り出される `close_one` の末尾で呼ぶ。後に着地した側がつなぐ。
- 設計の `HandoffDesk` の「NAR」の箇条には、この場面が無い。`surface-restore-event` が先に着地していれば、実装を始めるときの /kiro-validate-design で足す。
- 出どころ: `surface-restore-event/design.md`「ほかの spec との順」の表「相手の設計へ書き足す文」。

## 申し送り（`msix-app-identity` より・2026-12-26 着地）

- `msix-app-identity` が先に着地した。`main.rs` の起動の順は、`package::run()` → `readonly::engage` → `write_failure::check_user_root()` → `log_file::start()` になった。`main_package_order_tests.rs` がこの並びを本文で固定している。
- 設計の `settle` が使うパスを揃える手順は、`crates/areka-user-data/src/within.rs` の `resolved` に在る。今は非公開なので、設計のとおり公開して呼ぶ。
- 出どころ: `completed/msix-app-identity/design.md`。

## 申し送り（`msix-single-application` より・2026-12-27）

- `areka.exe` に `--mcp-bridge` を付けると、窓もゴーストも出さず、MCP の中継だけが動く。Claude Desktop が起こすので、ゴーストの居る areka と同時に、何個も動く。見張りは、これを「動いている areka」に数えない。
- `main` は、先頭の `cli::bridge::request()` で中継へ分かれて終わる。見張りをその後に置けば、中継は見張りを通らない。`main_package_order_tests.rs` がこの並びを本文で固定している。
- 設計の `UnansweredAlert` の本文にある「タスク マネージャーで areka.exe を終了してください」は、中継の行も `areka.exe` なので、そのままでは中継を終わらせることがある。`--mcp-bridge` の付いていない行を選ぶ案内に直す。見分ける手順は、マニュアルの `book/src/usage.md` に在る。
- 出どころ: `completed/msix-single-application/requirements.md` と `design.md`。
