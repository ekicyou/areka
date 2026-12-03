# Brief: backlog-canon-store

> 依頼の正本: pasta の取り決め（取り決めの版 1）の依頼 03「目印とバックログ」（https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/03-mark-backlog.md ・食い違えば pasta のマニュアルの章「ベースウェアとの取り決め」`book/src/reference/baseware-contract.md` が正）。暫定設計は `doc/ideas/novel-redesign-2026-11-20/03-mark-backlog.md`（13 章の切り ㋐）。

## Problem

- **遊ぶ人**: ゴーストが話した字を、後から読み返したい。正典のバックログ（`\![open,backlogviewer]` で開く一覧）は、areka ではまだ何も貯まらない。
- **ゴーストの作者（pasta ほか）**: 貯めたくない区間（正典の `\__v[disable]`）を書けるのに、areka では効かない。バックログの目印と巻き戻し（`backlog-marks-rollback`）は、貯める所が無いと作れない。

## Current State

- バックログの置き場・項目・行の模型は areka に無い。`\__v` は網羅台帳で持ち主が無い。
- 主の流れで再生した 1 本の字を貯める道（受け口）も無い。

## Desired Outcome

- どの SHIORI のゴーストでも、さくらスクリプトを主の流れで再生すれば、バックログに項目が貯まる（ベースウェアの機能・pasta に依らない）。
- 主の流れの 1 本が 1 項目になる。項目の中は改行で何行にもなってよい。選択肢の在る 1 本は、出した字（選択肢の表示の文を含む）で 1 項目とし、選んだ答えを別の項目にしない。
- 字の無い 1 本は項目を作らない。並走の流れは何も貯めない。
- 正典の `\__v[disable]` の区間は貯めない。
- 項目の上限と寿命、項目を読む口（一覧の窓 `backlog-viewer` と、目印の `backlog-marks-rollback` が使う）を持つ。

## Approach

暫定設計の ㋐ のとおり、主の流れの受け口として、項目と行を置き場へ足す。読む口は、後の 2 本が同じ形で使えるように 1 つにする。正典の範囲だけで閉じ、`play` の命令を 1 つも含まない。

## Scope

- **In**: `\__v` の読む段と運び・バックログの置き場と模型（項目・行・顔）・主の流れの受け口・貯めない区間・選択肢の 1 本の項目・字の無い 1 本・上限と寿命・読む口・受け口の表の行・網羅台帳の行・決定論テスト。
- **Out**: 目印・巻き戻し・`play,clearlog`／`play,unmark`・出し直しの 1 本を貯めない（`backlog-marks-rollback`）。一覧の窓と選ぶ操作（`backlog-viewer`）。

## Boundary Candidates

- 置き場と模型（UI スレッドと台本のスレッドから読む）。
- 主の流れの受け口（項目を足す所）。

## Out of Boundary

- 項目を選んだ時の動き（目印・巻き戻し）。一覧の見た目。
- 声の聞き直し（依頼に無い）。

## Upstream / Downstream

- **Upstream**: 再生の流れ（主の流れと並走の流れの区別は `parallel-visual-script`。並走が無い間は、全部が主の流れ）。
- **Downstream**: `backlog-marks-rollback`・`backlog-viewer`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `parallel-visual-script`（並走は貯めない）・`talk-fast-forward`（1 本の形）・`consumer_ledger.rs`（受け口の表）。

## Constraints

- 区分 C（ukadoc の拾い残し）。正典のタグだけで、`play` の命令を含まないので、「`play` は v0.3.0 より後」の対象外。版はノベルゲーム基盤の段（v0.5.0・暫定）。置く波は棚卸で決める。
- 規模の見立て: S〜M（6〜8 タスク）。Opus。
- 意味は ukadoc から輸入する。ukadoc で読めない点（途中で置き換えられた 1 本の扱い・上限）は、議題にする前に SSP の MCP で測る。
- 既定の動作を変えない（一覧を開かないゴーストでは、見える違いが無い）。失敗を黙って捨てない。
