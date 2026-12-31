# Brief: backlog-viewer

> 依頼の正本: pasta の取り決め（取り決めの版 1）の依頼 03「目印とバックログ」（https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/03-mark-backlog.md ・食い違えば pasta のマニュアルの章「ベースウェアとの取り決め」`book/src/reference/baseware-contract.md` が正）。暫定設計は `doc/ideas/novel-redesign-2026-11-20/03-mark-backlog.md`（13 章の切り ㋒）。

## Problem

- **遊ぶ人**: 貯まったバックログを一覧で読み、目印の付いた行を選んで戻りたい。正典の `\![open,backlogviewer]` は、areka ではまだ何も開かない。

## Current State

- `\![open,backlogviewer]` は網羅台帳で `absent`・持ち主なし。項目を貯める所は `backlog-canon-store`、目印の行を選んだ時の動きは `backlog-marks-rollback` が作る。
- 一覧のような画面は、windows-reactor（WinUI3）の上で、ほかの画面とそろえて作る決まり。

## Desired Outcome

- 正典の `\![open,backlogviewer]` で一覧の窓が開き、項目を新しい順か古い順に読める（並びと顔のサムネイルは正典と SSP の振る舞いに合わせる）。
- 遊ぶ人が行を選ぶ操作で、`backlog-marks-rollback` の選ぶ口を呼ぶ（目印の無い行は何もしない）。
- ウィンドウモード（舞台）が開いている間も、一覧の窓から行を選べる。

## Approach

windows-reactor の上で一覧の窓を作り、`backlog-canon-store` の読む口から項目を読む。選ぶ操作は `backlog-marks-rollback` の口へ渡すだけにする。

## Scope

- **In**: `\![open,backlogviewer]` の受け口・一覧の窓・項目の並びと顔のサムネイル（`icon.rect`・枠の色など正典の範囲）・選ぶ操作・舞台の上での出し方・決定論テスト。
- **Out**: 項目を貯めること（`backlog-canon-store`）・目印と選んだ時のイベント（`backlog-marks-rollback`）・声の聞き直し。

## Boundary Candidates

- 一覧の窓（reactor）。
- 選ぶ操作から選ぶ口への渡し。

## Out of Boundary

- バックログの中身の決まり（貯める・貯めない・目印）。

## Upstream / Downstream

- **Upstream**: windows-reactor・`backlog-canon-store`・`backlog-marks-rollback`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: windows-reactor 待ちの画面の spec（設定画面・メニューほか）・`shell-multi-compose`（舞台の窓）。

## Constraints

- 区分 C（ukadoc の拾い残し）。windows-reactor を待つ。版はノベルゲーム基盤の段（v0.5.0・暫定）。置く波は棚卸で決める。
- 規模の見立て: M（6〜10 タスク・reactor の形しだい）。Opus。
- メッセージボックスは使わない。SSP の一覧の振る舞い（並び・顔・上限）は、議題にする前に SSP の MCP で測る。

## 2026-12-08 申し送り: pasta の用語の読み替え

この brief は、ノベルの働きを pasta の用語表（pasta の `.kiro/steering/novel-terms.md`）の言葉で書く。日付の付いた設計メモ（`doc/ideas/` の下）と `.kiro/steering/roadmap-history.md` は古い言葉のままなので、次の読み替えで読む。

- 早送り → **進める**（読み手が押して、今の 1 本の先へ進めること。`\![play,fastforward]` は「進める命令」。areka がバルーンのクリックで先へ進めるのも同じ働き。キーを押している間の送りは「キーを押している間だけ速く進める働き」と書く）
- 高速再生 → **既読スキップ**（`\![play,fastmode,1]`・`0` は「既読スキップモードの入切」。「スキップ」は単独で使わず、必ず「既読」を付ける）
- 並走・待たない印 → **パラレル**（パラレルの流れ・パラレルの区間。綴り `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` は変わらない。spec のセッションを同時に走らせる意味の「並走」は別の語で、そのまま使う）
- オートの時間 → **クリック待ち時間**（「オート」は単独の名前にせず、クリック待ちモードの値〈オート・クリック〉としてだけ使う）
- セーブ・ロード → **保存・読込**（DLL や辞書を読むことは「読み込み」と書いて分ける）
- 物語（演じている中身） → **演劇**（`type,play` の入れ物の「劇」とは別）
- 名前の種類は 3 つ: モード（「〜モード」で値を渡し、続く）・命令（その場で 1 回）・ト書き（その 1 本に効く）。要件ではこの区別で名付ける。
- pasta の取り決めの章（`book/src/reference/baseware-contract.md`）の見出しが 2 つ変わる: 「続き・早送り・高速再生」→「続き・進める・既読スキップ」、「並走」→「パラレル」。見出しへ飛ぶリンクを足すときは新しいアンカー（`#続き進める既読スキップ`・`#パラレル`）を使う。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- 寸法は自分で決めず、`reactor-compact-settings` が `areka-reactor` に作る共通の寸法の表・行の部品・密度の辞書を使う。
- 一覧は 1 画面に多くの項目が見えることを優先する。項目の間・顔のサムネイルの周り・一覧の外側の余白を詰める。台詞の文章そのものの行の間は詰めない。
- 押せる所の高さは 24（拡大率 100% の画素）を下回らない。Windows の「テキストのサイズ」を大きくしても、文字が切れない。
- **先に要るもの**に `reactor-compact-settings` を足す。

## 申し送り: 窓の並べ方と寸法

- 開発者が承認したレイアウトがある。正本は `.kiro/specs/completed/reactor-compact-settings/layout.md`、見本の絵は同じフォルダの `layout-mock.html`。
- この spec の窓の形は同文書の 8 節、寸法は 3 節の表に従う。足りない寸法は、表に名前を足す。

## 申し送り（reactor-compact-settings より）

`reactor-compact-settings` は着地した。使える共通の部品（どれも `crates/areka-reactor/src/reactor_thread/`）:

- `metrics.rs`: 寸法の表。小さい部品の寸法（`COMPACT_SIZES`）はアプリ全体に効くので、窓ごとに当て直さない。足りない寸法はここへ足す。
- `window/rows.rs`: 「題名が左、部品が右」の行・見出し・注。
- `metrics.rs` の `fit_to_work_area`・`minimum_size`: 開いた窓を作業域に収める計算と、最小の大きさ。
- 大きさは「テキストのサイズ」の倍率を掛けて決める（`text_width_scale`）。

参照先: `.kiro/specs/completed/reactor-compact-settings/design.md`・`layout.md`・`tasks.md` の Implementation Notes（選択欄の癖と実機の確かめ方）。

## 申し送り（reactor-window-reopen-growth より）

- **WinUI のタイトルバーを付けた窓は、開いて閉じるたびに約 0.75 MB（ハンドル約 34 個）増える**。上流（WinUI）の問題と確かめ、areka の側では手当てしないと決まっている。この spec の窓で同じ増えを見つけても、起票し直さない。
- **この spec で考えること**: 窓の開け閉めの頻度。1 日に何十回も開け閉めする使い方になるなら、タイトルバーを付けない窓か、閉じずに隠して使い回す形も比べる。
- **閉じた窓の中身**: 文章の窓は、閉じた知らせを受けて `reactor_thread/app.rs` の記述を手放す（`window/held.rs`）。新しい窓が大きな中身を持つなら、同じように手放すかを設計で決める。
- **測り方**: `crates/areka/tests/window_reopen_real_run.rs`（使い方は `doc/testing.md`）。
- 参照先: `.kiro/specs/completed/reactor-window-reopen-growth/research.md` の 24・28 節と、`design.md` の「Revalidation Triggers」。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 先に要る 2 本の設計が `main` に在る。読む口は `SeatedSession::backlog`（`backlog-canon-store`）、選ぶ口は `areka-session` の `select_backlog_item(world, seat, item)`、目印の有無は `BacklogItem::is_marked`、描き直す時機は `BacklogRevision` の変化（`backlog-marks-rollback`）である。選ぶ口は結果を返さない。
- この spec が決めること: 行のサーフェスは台本に書かれた綴りのままで届く。別名を番号へ直すことと、今のシェルで描けない指定のときの顔の出し方。
- 触るファイル: `areka-reactor` の `api.rs`（543 行）と `reactor_thread/window/`、`crates/areka/src/` の新しいフォルダ、`areka-runtime` の `consumer_ledger.rs`・`impact_table.rs` とテスト、網羅台帳の行。受け口は `ScriptCueSinks` に登録する（手本は `crates/areka/src/window_open_cue.rs`）。
- 規模: 8〜12 タスク。先に要るもの: `backlog-canon-store` と `backlog-marks-rollback` の着地（実装の前）。舞台の上での出し方だけは `shell-multi-compose` を待つので、ふつうの窓として開く所までを先に作る。優先度の区分: C。要件定義のモデル: Opus。
- SSP の一覧の並び・顔・上限を、要件の前に SSP で測る。
