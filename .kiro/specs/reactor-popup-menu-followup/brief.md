# Brief: reactor-popup-menu-followup

## Problem
右クリックメニューを WinUI3 の MenuFlyout で出すようにした（`reactor-popup-menu`）が、部品と reactor の今の扱いでは、Win32 のメニューにあった働きのうちいくつかが WinUI3 の道で出せていない。利用者から見ると、Alt を押してもアクセスキーの札が出ず、文字の押しで項目を選べない。開いている間にキャラクターの窓が手前へ上がり直すと、メニューがその下に隠れることがある。

## Current State
実機の答えは `.kiro/specs/completed/reactor-popup-menu/measurements.md` にある。

- **件 1 アクセスキー**: 項目名の `&` は表示せず、その文字を部品の `AccessKey` へ渡している。Alt を押しても札（KeyTip）は出ず、S でサブメニューは開かず、H で項目を選べない。試して効かなかった手当ては 3 つある。
  - 見出しに `IsAccessKeyScope` を付ける。
  - 開いている間だけ、土台の窓の拡張の旗（`WS_EX_NOACTIVATE`・`WS_EX_TRANSPARENT`）を外す。これを入れるとキーはメニューに届くようになったが、文字を押すと選ばずに閉じた。
  - XAML の島へ `SetFocus` する。
  
  どれも外して元に戻してある。見立て（確かめていない）は、ホストのメッセージの回し方に、キーを島へ先回しで渡す呼び出しが無いこと。Win32 へ逃げたときのメニューでは、アクセスキーは今までどおり効く。
- **件 2 開いた後の上げ直し**: 開いたとき、メニューの窓へ一度だけ最前面を言い直している（`SWP_NOMOVE`）。開いた後に areka がキャラクターの窓を最前面へ上げ直す（wintf `window_band.rs` の Raise／Enter）と、キャラクターがメニューの上にかぶさる。今の Win32 のメニュー（`#32768`）も同じ規則で動くという見立て（測っていない）。
- **件 3 後から開くサブメニュー**: 最前面の言い直しは、開いた時にある窓だけが対象。後から開くサブメニューの窓は言い直さない。
- **件 4 閉じる知らせの回し先**: 2026-12-12 棚卸56で `tasktray-icon` の件 1 へ移した（番号は欠番のまま）。
- **件 5 前面に来ない窓のクリックで閉じない**: 申し送り（`user-manual-book` より・2026-12-24）。下の「申し送り」の節に書く。

### 申し送り（`user-manual-book` より）

- **起きたこと**: マニュアルの絵を撮る走行（1 回）で、キャラクターの右クリックでメニューを出し、その外を左クリックしても、5 秒の間に `reactor_part_closed` の記録が出なかった。クリックした先は、撮影の台本が敷いた白い窓で、クリックしても前面に来ない作り（`WS_EX_NOACTIVATE`）。areka はその後ふつうに終わった。
- **分けていないこと**: areka（WinUI3 のメニュー）の側の不具合か、クリックした窓の作りのせいか。ふつうの窓やデスクトップのクリックで閉じるかは、この走行では見ていない。
- **見直しが要る論点**: 件 1〜3 と違い、上流の版を待つ件とは限らない。まずふつうの窓・デスクトップ・前面に来ない窓の 3 つをクリックして比べる（実機の走り 1 回）。ふつうの窓でも閉じないなら利用者に見える不具合なので、版上げを待たずに取る。
- **参照先**: `.kiro/specs/completed/user-manual-book/tasks.md` の Implementation Notes の 2.3。

## Desired Outcome
windows-reactor（Windows App SDK と WinUI3）の版を上げるたびに、件 1〜3 を測り直す。部品と reactor の新しい版の扱いでできるようになったものから、WinUI3 の道へ足していく。足すたびに `measurements.md` の該当の点を「満たした」に更新する。

## Approach
- 部品の扱いは、reactor でその版にできる範囲でよい。reactor へ特別な手当て（窓の旗の切り替えや、キーの自前の真似）を足してまでは追わない。
- reactor の版を上げる spec または `/update` のたびに、この brief の件を見直す。上流の資料（Windows App SDK のリリースノート、島のキーの扱い）で、できるようになったものを確かめてから手を入れる。
- 測り方は `reactor-popup-menu` の確かめの筋書き `probe:x,y` と、実機の走り（`crates/areka/tests/reactor_real_run/probe.rs` の P4・P8、`reactor_menu_real_run.rs`）をそのまま使う。

## Scope
- **In**:
  - 件 1 アクセスキー（札・文字の押しで選ぶ・見出しで子を開く）
  - 件 2 開いた後の上げ直しでメニューが隠れること
  - 件 3 後から開くサブメニューの最前面
  - 版を上げたときの測り直しと、`measurements.md` の更新
- **Out**:
  - Win32 のメニュー（逃げ道）の働き。今のままで足りている。
  - オーナードローと着せ替えのメニュー（生きている決まり 6・`popup-menu-shell-look`）。
  - アクセスキーを自前で真似すること。要件で「自前で真似しない」と決めている。

## Boundary Candidates
- `crates/areka-reactor/src/reactor_thread/menu.rs`（開く・閉じる・最前面の言い直し）と、reactor の回し方（`reactor_thread`）
- wintf の `window_band.rs`（件 2 で、メニューが開いている間の上げ直しをどう扱うか）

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
- 件 2 で wintf の上げ直しを控える形にするなら、入力の門（`areka_runtime::hold::is_held()`）を見る案が近い。今の版では入れないと決めている。

## 2026-12-12 棚卸56の再測定（main 8db2be08）

- 前提の変化: 起票の後の初めての測り直し。上流の `reactor-popup-menu` は着地した。件 4（閉じる知らせの回し先）は `tasktray-icon` の件 1 へ移した＝この spec に今すぐ始められる件は無い。
- 先に要るもの: `windows-reactor`／Windows App SDK の版上げ（今の版は `=0.101.0`・要るランタイムは 2.6.4.0 のまま変わっていない）。版を上げたときに件 1〜3 を測り直して取る（依存を変える席を使う）。
- 触るファイル: 件 1・3＝`crates/areka-reactor/src/reactor_thread/menu.rs`（507）。件 2＝wintf の `window_band.rs`。
- 規模: 版しだいで 4〜8 タスク。分割の案: なし。
- 同じウェーブに置かない相手: `tasktray-icon`・`reactor-settings-window`（`areka-reactor` を分け合う）。
- 優先度の区分: C（上流の版を待つ持ち越し）。要件定義のモデル: Opus。

## 申し送り（`shell-tooltip` より・2026-12-29・着地）

- 件 2 に使える口ができた。wintf の `BandCeiling`（`crates/wintf/src/ecs/window/window_band.rs`）に、出ている窓を答える関数を入れておくと、キャラクターとバルーンを手前へ上げるときに、その窓のすぐ下へ入れる。今はツールチップの窓だけを答える（`crates/areka/src/reactor/tooltip.rs`）。
- 論点: メニューの窓も答えさせるか。答えられる窓は 1 つなので、サブメニューが開いている間は、どの段の窓を答えるかを決める。
- `reactor_part_opened`・`reactor_part_closed` の記録は、メニューとツールチップの両方が出す。メニューだけを数えるときは `[menu::on_opened]`・`[menu::finish]` で見分ける。
- 出どころ: `completed/shell-tooltip/design.md` の「BandCeiling」。
