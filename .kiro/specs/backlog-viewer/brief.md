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
