# Brief: reactor-popup-menu

> 起票: 2026-12-09（棚卸54・開発者の決め「暫定でGO」）。先進坑 `pilot-reactor-popup`（2026-12-01 起票）を本番の spec へ畳んだ 3 本の 2 本目。区分 A。

## Problem
右クリックメニューは今、Win32 の標準のメニュー（`TrackPopupMenuEx`）で出している。メニュー・ツールチップ・入力欄は WinUI3 で描ける部品なので、reactor の描画で作り直すと決まっている（2026-10-31 開発者「メニュー関係はreactor解放されたら大改造する」）。メニューを待つ spec（`menu-thumbnail-preview`・`popup-menu-shell-look`）と、メニューに項目を足す `reactor-settings-window` は、メニューが reactor で出るまで動けない。

## Current State
- 並べるもの: `crates/areka/src/menu/plan.rs`（140 行）が、枠（`menu/mod.rs` の `Frame`・14 種）と項目から、表示する構造（項目・サブメニュー・区切り線・チェック・使えない印・1 回の表示で一意な id・アクセスキー `&`）を作る。OS にも World にも触れない純粋な計算。
- 押した後: `menu/*_frame.rs`（ゴースト・シェル・バルーンの切り替え・位置初期化・更新・インストール・置き場・説明書・終了ほか）。項目名は `menu/captions.rs`（SHIORI のリソース `*.caption`）。
- 出し方: `menu/win32.rs`（178 行）が計画から `HMENU` を組み、`TrackPopupMenuEx` で出して選ばれた id を返す（`Ok(Some(id))`／`Ok(None)`／`Err(Build|Track)`）。メニューの `unsafe` はこのファイルと `win32_tests.rs` だけ。持ち主の窓はキャラクター窓そのもので、自前の窓は作らない。
- 呼び手: `menu/trigger.rs`（602 行）の `show_task` が UI スレッドの実行器の上で `run_show(.., win32::show)` を呼ぶ。表示の関数は引数で受ける形で、テストは OS のメニューを出さずに結果だけを返す閉包を渡す。今の表示は閉じるまで戻らない（OS のメニューの中の待ち）。
- 位置: `menu/mod.rs` の `MenuDesk` が `win32::client_to_screen` でクライアント座標を画面座標へ写す。
- 決まり: 生きている決まり 6（メニューは Win32 標準・オーナードローと着せ替えメニューは予約）。`popup-menu-residue` から写した Win32 のメニューの件 11（黒い四角）・件 12（見えずに閉じる）は `popup-menu-shell-look` の brief に在る。

### 先進坑の試しで分かったこと（2026-12-01）
`MenuFlyout.ShowAt` を、2×2 px の `WS_EX_NOACTIVATE` の layered の窓に載せた `DesktopWindowXamlSource` の上で呼び、(700,400) に置くとポップアップの窓が (680,406)-(912,582) に出た（影の余白を含む）。隠せた。開いている間に前面の窓は変わらなかった。**画面の絵と操作（押す・閉じる・キーボード）は見ていない**。土台の事実は `reactor-foundation` の brief。

## Desired Outcome
- 右クリックメニューが `areka-reactor` を通して WinUI3 の `MenuFlyout` で出る。並びと押した後の動きは今と同じ（`plan.rs` と `*_frame.rs` はそのまま）。
- 項目・サブメニュー・区切り線・チェック・使えない項目・アクセスキーが今と同じに働き、外を押す・Esc・別のアプリへ移るで閉じる。
- Win32 の描画（`win32.rs`）は、移し終えたら外す。ただしランタイムの無い機械の逃げ道として残すと要件で決めたときは残す。

## Approach
- `trigger.rs` の表示の関数の差し替え口（`run_show` の引数）に、`areka-reactor` へ計画の記述を渡して選ばれた id を受け取る関数を差す。`areka-reactor` の側は記述（項目・チェック・サブメニュー）を `MenuFlyout` に組んで出し、id を返すだけ。
- 結果は reactor のスレッドから主スレッドへ返る＝閉じるまで戻らない今の形から、結果を待つ形へ変わる。表示中の印（`InFlightGuard`）を結果が届くまで持つ形にする。
- 位置は今の `MenuDesk` の画面座標をそのまま使う。

## Scope
- **In**: メニューの記述の形（`areka-reactor` の公開の型）・`MenuFlyout` での表示と選ばれた id の返し・`trigger.rs` の差し替え・位置・閉じ方・キーボード・表示中の印の持ち方・`win32.rs` の扱い（外すか逃げ道か）・決定論テスト（記述への写し）と実機の確かめ（排他テストの机）。
- **Out**: メニューに並べるものを変えること（`reactor-settings-window` の「設定…」は向こうで足す）・サムネイル（`menu-thumbnail-preview`）・シェルの `menu.*` の見た目と着せ替えのメニュー（`popup-menu-shell-look`）・タスクトレイのメニュー（`tasktray-icon`）・ツールチップ（`shell-tooltip`・`balloon-link-hover`）。

## Boundary Candidates
- メニューの記述の型と、計画（`PlanEntry`）からの写し。
- `MenuFlyout` での表示（`areka-reactor` の中）。
- 結果の受け取りと、表示中の印の寿命（`trigger.rs`）。

## Out of Boundary
- `plan.rs` の並べ方・`*_frame.rs` の動作・`captions.rs` の項目名。
- reactor のスレッド・橋・土台の窓（`reactor-foundation`）。

## Upstream / Downstream
- **Upstream**: `reactor-foundation`。
- **Downstream**: `reactor-settings-window`（メニューに「設定…」を足す）・`menu-thumbnail-preview`・`popup-menu-shell-look`・`tasktray-icon`（トレイのメニューは同じ記述で出す見込み）。

## Existing Spec Touchpoints
- **Extends**: 完了 `popup-menu-minimal`（メニューの土台）。
- **Adjacent**: `popup-menu-shell-look`（件 11・12 は Win32 のメニューの不具合＝移し替えで消えるかを確かめて、あちらの brief に返す）・`menu-thumbnail-preview`（同じ `menu/` を触る＝同じウェーブに置かない）・`tasktray-icon`。

## Constraints
- 生きている決まり 6 のうち「オーナードローはやらない」は解かない。「Win32 標準」は、この spec で「WinUI3 の標準の `MenuFlyout`」に置き換わる（決まりの文の改めは要件の段で開発者に確かめる）。
- 失敗は黙らない（今の `menu_build_failed` ほかの記録の語は保つ）・メッセージボックスは使わない。
- UI スレッドを塞がない（結果は待つ形で受け、待つ間も主スレッドのメッセージループは回る）。
- 画面の操作と窓を出す確かめは排他テストの机を取って行う。

## 2026-12-09 棚卸54の起票の見積もり
- **触るファイル**: `crates/areka/src/menu/trigger.rs`（602）と兄弟のテスト（`trigger_*_tests.rs`）・`menu/win32.rs`（178）と `win32_tests.rs`（外すか残すか）・`menu/mod.rs`（444・`MenuDesk` の座標の写し）・`crates/areka-reactor/` のメニューの記述の型と `MenuFlyout` の組み立て（新しいファイル）・`crates/areka/src/bindings.rs`（`TrackPopupMenuEx` ほかを外すとき）。`plan.rs`・`*_frame.rs`・`captions.rs` は触らない見込み。
- **規模**: 10〜14 タスク。
- **先に要るもの**: `reactor-foundation`。
- **優先度の区分**: A（開発者の決め「暫定でGO」・メニュー関係は reactor で作り直す＝2026-10-31）。
- **要件定義のモデル**: Opus（基準＝境界とスレッドの約束は `reactor-foundation` が決め、この spec はその上に表示の関数を差し替えるだけ。差し替えの口〔`run_show` の引数〕は在る）。
- **議題**（先進坑の問い 1〜5 を引き継ぐ）:
  1. **操作**: 項目を押せるか。外を押す・Esc・別のアプリへ移るで閉じるか。`WS_EX_NOACTIVATE` の土台でキーボード（上下・Enter・Shift+F10）が効くか。効かないなら、前面を取る形でのやり取り（閉じた後に元の窓へ戻るか）。
  2. **見た目**: 実の画面で、暗い色・高 DPI・DPI の違う複数の画面・画面の端・タスクバーの上で正しく出るか。角と影と透過。
  3. **重なりの順**: 常に手前の窓・透過の窓（`WS_EX_LAYERED` でない WUC の窓）との上下。
  4. **入れ子と中身**: サブメニュー・チェック・アイコン・アクセスキー。今の `plan.rs` が使う物を自前の束縛で組めるか。
  5. **Win32 のメニューを逃げ道として残すか**: Windows App Runtime の無い機械（今の zip は同梱しない）で、右クリックメニューを Win32 のまま出すか、出さずに emo2 の台詞で伝えるか。残すなら `win32.rs` と `TrackPopupMenuEx` の束縛は消さない。
  6. （後のフライアウトの spec のために記録だけ）**ツールチップの種類**: `Flyout`・`ToolTip`・`Popup` のどれが向くか。フォーカスを取らず、マウスを乗せたまま出し入れできるか。語の矩形を避けて置けるか（`FlyoutShowOptions` の位置と除外の矩形）。カーソルの下に窓が来てマウスの出入りが乱れないか。待ちカーソルが一瞬出る上流の件（issue 5208）の度合い。答えは `shell-tooltip`・`balloon-link-hover` へ渡す。

## `reactor-foundation` の要件で決まったこと（申し送り）
- 土台は、部品を開けないときに「使えない」と理由（Windows App Runtime が無い・版が足りない／reactor のスレッドを起こせなかった／走っている途中で終わった）を結果で返し、記録を残すだけ。ゴーストの台詞でもメッセージボックスでも伝えない。**伝えるかどうかと伝え方は、この spec の議題 5 で決める**（Win32 のメニューのまま出すか・台詞で伝えるか・いつ言うか・誰が言うか）。
- 台詞で伝えると決めたときに要る事実: ベースウェアが今のゴーストに話させる汎用の口は、今は MCP の中にしか無い（`crates/areka/src/mcp/resolve.rs` の `ask_kanade`・`pub(crate)`）。kanade の側には、台本を新しいトークとして再生する道（`KanadeMsg::SstpSend`）と、任意の名前のイベントを送って返った台本を再生する道（`KanadeMsg::SstpNotify`）が在る。areka だけのイベントは 1 つも無い。`crates/areka-session/src/write_failure.rs`・`alert.rs` は台詞の道ではない（終了とタスクダイアログ）。
- reactor のスレッドは、土台が出す通知領域のアイコン 1 つで生きている（`windows-reactor` のアプリケーションは、開いた窓か通知領域のアイコンが無いと自分から終わる）。areka の起動のときに起き、メニューのたびに起こし直さない。
- areka の対応する OS は Windows 11 以降（`reactor-foundation` で上げる）。
- 土台がこの spec に渡す確かめは、項目 1 つのメニューの形を座標を指定して開いて閉じる所まで。操作（押す・Esc・外を押す・別のアプリへ移る）と絵は、この spec の議題 1・2 のまま。

## 2026-12-11 棚卸55の再測定（main cf24ffd7）
- **前提の変化**: `reactor-foundation` が着地した（PR#591）。`areka-reactor` には、項目だけのメニューを `MenuFlyout` で開いて選ばれた id を返す部品がもう在る（`crates/areka-reactor/src/reactor_thread/menu.rs` 367 行・公開の型は `api.rs` の `MenuDescription`〔項目は id と名だけ〕・`Foundation::open`／`close`／`pump`・結果は `Outcome` の `Selected`／`Dismissed`／`Failed`／`Unavailable`／`Stopped`）。areka の側で使うのは確かめの走り（`crates/areka/src/reactor/trial.rs`）だけで、右クリックメニューはまだ `menu/win32.rs` のまま（`trigger.rs` 602・`mod.rs` 444・`win32.rs` 178・`plan.rs` 140 は前と同じ行数）。
- **触るファイル**: `crates/areka-reactor/src/api.rs`（128・記述の語彙＝サブメニュー・区切り線・チェック・使えない印・アクセスキー）・`lib.rs`（再公開の行）・`reactor_thread/menu.rs`（367・組み立て）と `menu_tests.rs`・束縛の指示書 `crates/tool-bindings/src/areka-reactor.txt` と作り直す `crates/areka-reactor/src/bindings.rs`（生成物・サブメニュー・区切り線・チェックつきの項目の型）・`crates/areka/src/menu/trigger.rs` と兄弟のテスト・`menu/mod.rs`（座標の写し・変えなければ触らない）・`crates/areka/src/reactor/desk.rs`（119・取っ手を借りる口が要るとき）。`win32.rs` を外すと決めたときだけ `crates/areka/src/bindings.rs`（714）と `crates/tool-bindings/src/areka.txt` も。`Cargo.toml`・`Cargo.lock` は触らない（`windows-reactor` はもう依存に在る）。`main.rs`・`thread_roles.rs`・`reactor_thread/app.rs` は触らない見込み。
- **規模**: 10〜14 のまま（開く・閉じる・結果の受け渡しの部品が在るので下の方の見込み）。
- **先に要るもの**: 無し（`reactor-foundation` は着地済み＝先頭）。
- **ファイルの重なり**: `tasktray-icon`（`api.rs`・`lib.rs`・`menu/trigger.rs`・`menu/mod.rs`）・`reactor-settings-window`・`menu-thumbnail-preview`・`popup-menu-shell-look` と同じウェーブに置かない。今の版の `balloon-scroll-fade`・`panic-report-log-reentry`・`taskbar-button` とはソースの重なり無し。ただし議題 5 で `win32.rs` を外すと決め、`taskbar-button` が窓の束縛を areka の束縛（`crates/tool-bindings/src/areka.txt`・`crates/areka/src/bindings.rs`）に足すなら、その 2 つを分け合う＝そのときは外すのを `taskbar-button` の着地の後に回す。
- **優先度の区分**: A のまま。**要件定義のモデル**: Opus のまま（橋・スレッド・結果の受け渡しは土台が決めた。この spec は記述の語彙を足して `run_show` の差し替えの口に差すだけ）。
- **見つけた穴・古くなった記述**: ⑴ Current State の「土台の事実は `reactor-foundation` の brief」は今は `.kiro/specs/completed/reactor-foundation/`。⑵ 土台の部品は開く前の前面の窓を控えて閉じた後に比べている（`menu.rs` の `foreground`）＝議題 1（キーボードと前面）の確かめはここから始められる。⑶ 結果は刻みで汲む形（`Foundation::pump` → `PendingOutcome::take`・汲む系は `ReactorPumped`）＝表示中の印（`InFlightGuard`）は、汲む系の後で結果を読んで放す形になる。

## 申し送り（taskbar-button より・2026-12-11）

- **変わった事実**: `taskbar-button` で、タスクバーのボタンを持つ窓（型 `WS_POPUP|WS_SYSMENU`・拡張 `WS_EX_APPWINDOW`・0×0・題「areka」）が `crates/areka/src/taskbar_button.rs` に入った。この窓は閉鎖要求（`WM_CLOSE`）を受けると `areka_session::app_exit::on_taskbar_close` で、全部の席に別れの台詞を言わせてから終わる。
- **見直しが要る論点**: `/F` なしの `taskkill /PID <areka>` が areka に届かない（実機の確かめの不合格・`taskbar-button` の requirements の 3.5 と 5.1）。原因は reactor の土台の窓（1×1・最前面・ツールの窓）で、`crates/areka-reactor/src/reactor_thread/host.rs` の `host_window_proc` が `WM_CLOSE` を受けて捨てている。`taskkill` は 1 つのプロセスの最上位の窓の全部へ `WM_CLOSE` を送るが、土台の窓が捨てた後に areka の側の窓へは届いていない（タスクバー用の窓へ直に `WM_CLOSE` を送ると正しく終わる）。この spec のセッションから、土台の窓で受けた `WM_CLOSE` を reactor のスレッドの外の見えている窓へ送り直す形で直すと連絡があった。直し方は要件・設計で決める。
- **着地の後の確かめ**: `/F` なしの `taskkill /PID <areka の PID>` で、別れの台詞 → 終了コード 0 → 起動中の印が消える、まで行くこと（`completed/taskbar-button/tasks.md` の「実機の確かめの記録」の ⑷ と同じ見方）。
- **参照先**: `completed/taskbar-button/design.md` の閉じる道の節・`completed/taskbar-button/tasks.md` の「実機の確かめの記録」。
