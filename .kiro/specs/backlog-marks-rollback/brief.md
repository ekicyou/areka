# Brief: backlog-marks-rollback

> 依頼の正本: pasta の取り決め（取り決めの版 1）の依頼 03「目印とバックログ」（https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/03-mark-backlog.md ・食い違えば pasta のマニュアルの章「ベースウェアとの取り決め」`book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 3 の前半）。暫定設計は `doc/ideas/novel-redesign-2026-11-20/03-mark-backlog.md`（13 章の切り ㋑）。

## Problem

- **遊ぶ人**: バックログの行を選んで、その行へ戻って読み直し、選び直したい。
- **SHIORI の作者（pasta）**: 戻れる行に印を付け、選ばれたら自分のイベントで知りたい。戻れなくなった行（ロードで控えを捨てた時など）を、バックログから外したい。

## Current State

- 目印・巻き戻しの道は areka に無い。項目を貯める所は `backlog-canon-store` が作る。

## Desired Outcome

- 目印 `\![play,mark,イベント名,r0,r1,…]` を含む 1 本を再生すると、その 1 本が作る項目に目印が付く。
- 遊ぶ人が目印の付いた行を選ぶと、その行を含めて後ろの行を捨て、目印に書いたイベントを GET で送る（r0 から Reference0 へ。正典の `\![raise]` と同じ道で、許可したイベントの一覧に依らず、書かれた名前のまま）。目印の無い行を選んでも何もしない。
- 字の無い 1 本に付いた目印は、選べる行を持たない。Reference の値は英数字だけで、中身は SHIORI だけが読む。
- `\![play,clearlog]` でバックログの行を全部消す。`\![play,unmark]` で行を残したまま全部の目印を外す。
- 出し直しの印 `\![play,again]` を先頭に持つ 1 本は貯めない。
- ウィンドウモードを出る時（`\![play,stage,0]`）に、バックログの目印を全部外す。
- 並走の流れに書いた目印は読み捨てて記録する。

## Approach

暫定設計の ㋑ のとおり、`backlog-canon-store` の項目に目印を載せ、選ぶ口からイベントを送る腕を kanade に足す。目印を外す・空にするは台本の命令だけで行い、areka が中身を見て消すことはしない（「目印の在る行は必ず戻れる」は SHIORI が保つ）。

## Scope

- **In**: `play,mark` の読みと項目への付け方・選ぶ口と送るイベント（kanade の腕・出どころ）・`play,clearlog`・`play,unmark`・`play,again` の 1 本を貯めない・舞台を閉じる命令で目印を外す・受け口の表の行・決定論テスト。
- **Out**: 項目を貯めること（`backlog-canon-store`）・一覧の窓と選ぶ操作の見た目（`backlog-viewer`）・`\![raise]` の道そのもの（`sakura-raise-directive`）。

## Boundary Candidates

- 項目に付く目印（置き場の側）。
- 選ばれた時のイベント（kanade の側）。

## Out of Boundary

- 戻った後の 2 本の再生（出し直しは `talk-fast-forward` ほか、各担当が自分の分を行う）。
- セーブとロード（SHIORI の持ち物・areka に控えを作らない）。

## Upstream / Downstream

- **Upstream**: `backlog-canon-store`・`sakura-raise-directive`（任意の名前のイベントを送る道）・`shell-multi-compose`（舞台を閉じる命令）。
- **Downstream**: `backlog-viewer`（選ぶ操作の入口）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `talk-fast-forward`（`play,again` の 1 本の形）・`parallel-visual-script`（並走で読み捨てる物の表）。

## Constraints

- 区分 A（pasta の取り決めの依頼・開発者の承認）。`play` の命令なので、v0.3.0 より後。版はノベルゲーム基盤の段（v0.5.0・暫定）。
- 規模の見立て: M（8〜11 タスク。受け口の表の直しを持つなら ＋2〜3）。Opus。
- 既定の動作を変えない（目印を書かないゴーストでは何も変わらない）。失敗を黙って捨てない。メッセージボックスは出さない。
