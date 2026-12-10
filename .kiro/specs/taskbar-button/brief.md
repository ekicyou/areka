# Brief: taskbar-button

> 2026-12-10 `/kiro-discovery` で起票した。開発者の言葉: 「arekaはタスクバーにアイコンを出さないが、出すようにしてほしい。SSPと同じような感じだとよりうれしいが、とりあえずアイコンが出て、右クリックで終了出来ればよいと思う。ウィンドウを複数持つアプリだけど、アイコンとしては１つだけ出てほしい」「0.3.0に入れられる？」。案 1〜6 は開発者が「その案で書いて」と承認した。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

areka を動かしていても、タスクバーにボタンが出ない。利用者は、areka が動いているかどうかをタスクバーで確かめられない。キャラクターを見失ったときや、ほかの窓の下に隠れたときにも、タスクバーから触る手がかりが無い。終了の入口は、キャラクターの右クリックのメニューしか無い。

## Current State

- キャラクターとバルーンの窓は、すべて `WS_EX_TOOLWINDOW` で作っている（`areka-placement` の `spawn.rs` の窓の型＝`WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_ACCEPTFILES`）。だから、タスクバーにボタンが 1 つも出ない。
- キャラクターの窓に `WS_EX_APPWINDOW` や最小化のビットを足すと赤になる檻がある（`crates/areka-placement/src/spawn_zorder_pair_deferred_tests.rs`）。
- areka には、アプリ自身が持つ窓が無い。ゴーストを切り替えている間は、窓が 0 枚になる。
- アイコンの絵は `areka.exe` に埋めてある（✅ `areka-P0-app-icon`・`crates/areka/icon/icons.res`・番号の表は `crates/areka/icon/README.md`）。アプリ用の組と通知領域用の組の 2 つがある。
- メニューの「終了」と「すべて終了」は、`crates/areka/src/menu/mod.rs` の項目の供給関数と動作から、終了の指示の受け付けの判定へ渡る。窓を閉じるのは、終了の握手が終わったことを受けた側である。
- SSP の振る舞い（開発者が見せた画像と SSP のヘルプ「右クリックメニュー」）:
  - タスクバーにボタンが 1 つ出る。
  - 右クリックで出るのは OS のメニューである。上から順に、ジャンプリストの「タスク」（Explorer・Calendar）、アプリ名、「タスクバーにピン留めする」、「ウィンドウを閉じる」が並ぶ。
  - マウスを重ねると、縮小図の中にキャラクターが出る。縮小図の上の題名はゴースト名（例「えも2DEBUG」）。

## Desired Outcome

- areka が動いている間は、タスクバーにボタンがちょうど 1 つ出る。キャラクターやバルーンの窓が何枚あっても 1 つで、ゴーストを切り替えている間も消えない。
- ボタンの絵は、`areka.exe` に埋めたアプリ用のアイコンである。
- ボタンを右クリックすると OS のメニューが出る。その「ウィンドウを閉じる」で、areka が正規の終了の手順で閉じる。

## Approach

**タスクバー用の窓を、キャラクターの窓とは別に、areka 全体で 1 枚だけ持つ。**

- 窓は目に見えない。ツールウィンドウでなく、持ち主の無い窓にする。アイコンはアプリ用の組を番号で引く。題名は「areka」に固定する。
- キャラクターとバルーンの窓はツールウィンドウのまま触らない。今の檻（`spawn_zorder_pair_deferred_tests.rs`）もそのまま守られる。
- 「ウィンドウを閉じる」は、OS から `WM_SYSCOMMAND`（`SC_CLOSE`）→ `WM_CLOSE` の形で届く。これを、メニューの終了と同じ正規の終了の道へ渡す。閉じ方の小細工はしない。
- 後続の `taskbar-thumbnail` が、この窓に縮小図の絵（`DWMWA_HAS_ICONIC_BITMAP`・`WM_DWMSENDICONICTHUMBNAIL`）を渡せるようにしておく。窓をどのスレッドが持ち、どこで窓の知らせを受けるかを決めるときは、この後続が絵を渡せる形を選ぶ。この spec では絵を渡さない。

外した案:
- **メインキャラの窓をタスクバーに出す**: ゴーストを切り替えている間はボタンが消えたり出たりする。キャラクターの窓に `WS_EX_APPWINDOW` を足すと、今の檻にも反する。
- **通知領域のアイコン（`tasktray-icon`）で済ませる**: 開発者の頼みはタスクバーのボタンである。`tasktray-icon` は windows-reactor 待ちの別の spec のまま置く。

## Scope

- **In**:
  - タスクバー用の窓 1 枚。起動したら作り、終了の最後に壊す。
  - アプリ用のアイコン（大小）を窓に付ける。
  - 右クリックの OS のメニューの「ウィンドウを閉じる」→ 正規の終了。
  - 見えない窓がボタンの左クリックで前に出ても、画面とキャラクターの重なりを乱さないこと。
  - 窓が 1 枚だけであることと、閉じる知らせが終了の道へ渡ることを、決定論のテストで確かめる。
- **Out**:
  - マウスを重ねたときのキャラクターの縮小図と、題名をゴースト名にすること（→ `taskbar-thumbnail`）。
  - ジャンプリストの「タスク」。
  - ボタンの左クリックでキャラクターを前に出す動き。
  - 通知領域のアイコン（→ `tasktray-icon`）。

## Boundary Candidates

- タスクバー用の窓の持ち主（作る・壊す・窓の知らせを受ける）。
- 閉じる知らせから終了の受け付けへの結線（今のメニューの終了の道を使う側）。

## Out of Boundary

- 終了の握手そのもの（今のものを使う）。
- キャラクターとバルーンの窓の型（ツールウィンドウのまま）。
- メニューの中身と描き方（`crates/areka/src/menu/`・windows-reactor の列）。

## Upstream / Downstream

- **Upstream**: ✅ `areka-P0-app-icon`（exe に埋めたアイコン）。今の終了の受け付けと握手。
- **Downstream**: `taskbar-thumbnail`（この窓に縮小図の絵とゴースト名の題名を渡す）。

## Existing Spec Touchpoints

- **Extends**: なし（新しい境界）。
- **Adjacent**: `tasktray-icon`（通知領域・windows-reactor 待ち）。どちらも「ゴーストの切替で消えないアプリの持ち物」を作る。先に着地した方の持ち物を、後の方が使えるかを設計の段で確かめる。`tasktray-minimize`（アイコン化）。

## Constraints

- 版は **v0.3.0**。`Cargo.toml`・`Cargo.lock` は触らない（新しい依存は要らない・v0.2.0 のタグまで `Cargo.lock` の席は塞がっている）。
- `main.rs` の上限は 1,000 行。窓は新しいファイルに置き、`main.rs` には呼び出しだけを足す。`main.rs` を触る spec とは直列にする。
- 確かめることが 2 つある。設計の段で実機で確かめる。
  1. Windows 11 の「ウィンドウを閉じる」が、見えない窓に届くか。`WS_SYSMENU` などの窓の型が要るか。
  2. 見えない窓がボタンの左クリックで前に出ても、キャラクターの前後の並びを乱さないか。
- 「終了」と「すべて終了」のどちらの道に渡すかを、要件の段で決める。アプリ全体で 1 つのボタンなので、推すのは「すべて終了」の道である（ゴースト 1 体なら「終了」と同じ）。
- 規模の見立ては S〜M（6〜12 タスク）。

## 2026-12-11 棚卸55の再測定（main cf24ffd7）

- 前提の変化: `reactor-foundation` が着地した。`crates/areka/src/main.rs`（700 行）に土台を起こす `reactor::install` と、後始末で止める `ReactorDesk::stop` が入った。通知領域のアイコンは `areka-reactor` の reactor のスレッドがもう出している（`reactor_thread/notify_icon.rs`・持ち主の窓は `WS_EX_TOOLWINDOW` でタスクバーに出ない）。`areka-reactor` は描くことだけの持ち物なので、タスクバー用の窓はそこへ載せず本体の UI スレッドに置く形のまま。新しいスレッドは作らない＝`thread_roles.rs` は触らない。
- 窓の作り方の前例: wintf の窓は `ex_style` を選べ、OS の閉鎖要求（`WM_CLOSE`＝`taskkill`〔`/F` なし〕も）を `OnCloseRequest` で受ける（受け手は `crates/areka-session/src/app_exit.rs`）。この前例で作れれば本体の束縛を足さずに済む。窓のアイコン（大小）を付ける口が wintf に無ければ、wintf か本体の束縛（`crates/tool-bindings/src/areka.txt` と作り直す `crates/areka/src/bindings.rs`）に足す。
- 触るファイル: 本体の新しいファイル（窓と試験の兄弟）・`main.rs`（作る呼び出しと後始末で壊す呼び出し）・`crates/areka-session/src/app_exit.rs`（閉鎖要求を「すべて終了」の道へ渡すとき）。「すべて終了」は `areka_session::seat_closing::request_close_all(world, seat, scope)` で席が要る＝ゴーストを切り替えている間（席が 0）に閉じたときの扱いで `seat_closing.rs` を触りうる。`crates/areka/src/menu/` は触らない。`Cargo.toml`・`Cargo.lock` は触らない。
- 規模: 6〜12 タスク（変わらない）。分割の案: なし。畳む候補: なし。
- 先に要るもの: 無し。重なり: v0.3.0 の `balloon-scroll-fade`・`panic-report-log-reentry` とは 0。`tasktray-icon` と `main.rs` を分け合う（同じウェーブに置かない）。`reactor-popup-menu` とは、本体の束縛に足す形になったときだけ `crates/areka/src/bindings.rs`・`areka.txt` を分け合う。`taskbar-thumbnail` はこの spec の後。
- 優先度の区分: A（開発者「タスクバーにアイコンを出さないが、出すようにしてほしい」「0.3.0に入れられる？」）。
- 要件定義のモデル: Opus（窓 1 枚と今の終了の道への結線・前例のある窓の作り方と閉鎖要求の受け口に乗る）。
- 見つけた穴: `taskkill`（`/F` なし）の `WM_CLOSE` は今もキャラクターの窓ごとに `app_exit.rs` の `on_ghost_os_close`（そのゴーストの終了）へ渡る。タスクバー用の窓が増えると、同じ `taskkill` で「ゴーストの終了」と「すべて終了」が重なる。重なりの扱い（`request_close_all` の `refusal_all` と `close_all_duplicate`）で足りるかを設計の段で確かめる。
