# Brief: reactor-popup-menu-followup

## Problem
右クリックメニューを WinUI3 の MenuFlyout で出すようにした（`reactor-popup-menu`）が、部品と reactor の今の扱いでは、Win32 のメニューにあった働きのうちいくつかが WinUI3 の道で出せていない。利用者から見ると、Alt を押してもアクセスキーの札が出ず、文字の押しで項目を選べない。開いている間にキャラクターの窓が手前へ上がり直すと、メニューがその下に隠れることがある。

## Current State
実機の答えは `.kiro/specs/completed/reactor-popup-menu/measurements.md`（着地前は `.kiro/specs/completed/reactor-popup-menu/measurements.md`）にある。

- **件 1 アクセスキー**: 項目名の `&` は表示せず、その文字を部品の `AccessKey` へ渡している。Alt を押しても札（KeyTip）は出ず、S でサブメニューは開かず、H で項目を選べない。試して効かなかった手当ては 3 つある。
  - 見出しに `IsAccessKeyScope` を付ける。
  - 開いている間だけ、土台の窓の拡張の旗（`WS_EX_NOACTIVATE`・`WS_EX_TRANSPARENT`）を外す。これを入れるとキーはメニューに届くようになったが、文字を押すと選ばずに閉じた。
  - XAML の島へ `SetFocus` する。
  
  どれも外して元に戻してある。見立て（確かめていない）は、ホストのメッセージの回し方に、キーを島へ先回しで渡す呼び出しが無いこと。Win32 へ逃げたときのメニューでは、アクセスキーは今までどおり効く。
- **件 2 開いた後の上げ直し**: 開いたとき、メニューの窓へ一度だけ最前面を言い直している（`SWP_NOMOVE`）。開いた後に areka がキャラクターの窓を最前面へ上げ直す（wintf `window_band.rs` の Raise／Enter）と、キャラクターがメニューの上にかぶさる。今の Win32 のメニュー（`#32768`）も同じ規則で動くという見立て（測っていない）。
- **件 3 後から開くサブメニュー**: 最前面の言い直しは、開いた時にある窓だけが対象。後から開くサブメニューの窓は言い直さない。
- **件 4 閉じる知らせの回し先**: reactor の土台の窓（1×1・最前面・ツールの窓）は、外からの `WM_CLOSE`（`/F` の無い `taskkill`・Restart Manager）を捨てずにアプリの窓へ回す（`crates/areka-reactor/src/reactor_thread/host.rs` の `forward_close`・`close_target`）。`close_target` は reactor のスレッドの外で見えている一番上の窓を取る。
  - そこがゴーストの窓でない窓（自分のスレッドで出す Windows App Runtime の案内の作業ダイアログ・wintf のツールチップなど）だと、`WM_CLOSE` はその窓へ届いてアプリは終わらない（`reactor_close_forwarded` の記録は残る）。
  - `taskbar-button` のタスクバー用の窓（`crates/areka/src/taskbar_button.rs`・`WS_POPUP|WS_SYSMENU`・拡張 `WS_EX_APPWINDOW`・0×0・持ち主なし）は `ShowWindow` で出すので見えている窓に数えられるが、最前面の帯に無いので、ふだんはキャラクターの窓（最前面）の方が上にあり、回し先はキャラクターの窓になる見立て（Z の順は測っていない）。キャラクターの窓の `WM_CLOSE` は `on_ghost_os_close` でその席だけを閉じる（`request_close`）。席が 1 つなら終わるが、席が 2 つ以上だと 1 つ閉じるだけで、タスクバー用の窓の `on_taskbar_close`（全部の席に別れを言わせて終わる・`request_close_all`・重なりは `close_all_duplicate` で捨てる）と働きが揃わない。
  - 論点（どれを取るかは設計で決める）: ⑴ メニューを開いたときに控える前面の窓（閉じた後に前面を戻す先・`menu.rs` の `foreground`）を回す先に優先する。⑵ 持ち主の無い `WS_EX_APPWINDOW` の窓（タスクバー用の窓）を回す先に優先する＝`taskkill` の働きが「全部の席に別れを言わせて終わる」に揃う。⑶ 作業ダイアログ（`#32770`）・ツールチップの窓の型を回す先から外す。⑵ は areka-reactor がアプリの窓の型を知る形になるので、窓の拡張の旗だけで選ぶか、回す先を areka の側から渡すかも決める。
  - 参照: `.kiro/specs/completed/reactor-popup-menu/design.md` の XamlHost の節（外からの閉じる知らせの回し・既知の限り）・同 `tasks.md` の Implementation Notes（着地前は `.kiro/specs/completed/reactor-popup-menu/` の下）・`completed/taskbar-button/design.md` の閉じる道の節。

## Desired Outcome
windows-reactor（Windows App SDK と WinUI3）の版を上げるたびに、件 1〜3 を測り直す。件 4 は版に縛られないので、回し先の選び方を設計で決めて足す。部品と reactor の新しい版の扱いでできるようになったものから、WinUI3 の道へ足していく。足すたびに `measurements.md` の該当の点を「満たした」に更新する。

## Approach
- 部品の扱いは、reactor でその版にできる範囲でよい。reactor へ特別な手当て（窓の旗の切り替えや、キーの自前の真似）を足してまでは追わない。
- reactor の版を上げる spec または `/update` のたびに、この brief の件を見直す。上流の資料（Windows App SDK のリリースノート、島のキーの扱い）で、できるようになったものを確かめてから手を入れる。
- 測り方は `reactor-popup-menu` の確かめの筋書き `probe:x,y` と、実機の走り（`crates/areka/tests/reactor_real_run/probe.rs` の P4・P8、`reactor_menu_real_run.rs`）をそのまま使う。

## Scope
- **In**:
  - 件 1 アクセスキー（札・文字の押しで選ぶ・見出しで子を開く）
  - 件 2 開いた後の上げ直しでメニューが隠れること
  - 件 3 後から開くサブメニューの最前面
  - 件 4 土台の窓が受けた閉じる知らせの回し先
  - 版を上げたときの測り直しと、`measurements.md` の更新
- **Out**:
  - Win32 のメニュー（逃げ道）の働き。今のままで足りている。
  - オーナードローと着せ替えのメニュー（生きている決まり 6・`popup-menu-shell-look`）。
  - アクセスキーを自前で真似すること。要件で「自前で真似しない」と決めている。

## Boundary Candidates
- `crates/areka-reactor/src/reactor_thread/menu.rs`（開く・閉じる・最前面の言い直し）と、reactor の回し方（`reactor_thread`）
- wintf の `window_band.rs`（件 2 で、メニューが開いている間の上げ直しをどう扱うか）
- `crates/areka-reactor/src/reactor_thread/host.rs` の `close_target` と `host_tests.rs`（件 4）

## Out of Boundary
- メニューに何を並べるか（`menu/plan.rs`）と、押した後の動き（`*_frame.rs`）
- タスクトレイのメニュー（`tasktray-icon`）。ただし同じ部品を使うので、件 1 の答えは共有する。

## Upstream / Downstream
- **Upstream**: `reactor-popup-menu`、windows-reactor（Windows App SDK）の版
- **Downstream**: `tasktray-icon` のメニュー、`popup-menu-shell-look`

## Existing Spec Touchpoints
- **Extends**: `reactor-popup-menu`（WinUI3 の道に足す）
- **Adjacent**: `popup-menu-shell-look`（同じ `menu/` を触るので、同じウェーブに置かない）、`tasktray-icon`

## Constraints
- 版に縛らない windows-reactor の列。reactor の版を上げたときにだけ取る、待ちの spec。
- 実機の走りは排他テストの机で短く取る（1 回 10 分の内）。根と一時フォルダはワークツリーの `target\` の下だけ。
- 件 2 で wintf の上げ直しを控える形にするなら、入力の門（`areka_input::hold::is_held()`）を見る案が近い。今の版では入れないと決めている。
