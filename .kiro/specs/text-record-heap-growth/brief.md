# Brief: text-record-heap-growth

> 起票: 2026-12-25 `emo-text-color-glyph-reuse` の完了時の棚卸で `/kiro-discovery`。区分 B・版に縛らない（メモリリークの調べ）。

## Problem
バルーンの字を描くたびに、224 バイトの小さな確保が少しずつ残る。約 3 回のトークに 1 個（1 トークあたり約 0.33 個・約 75 バイト）で、areka は何日も動かし続けるので積もる。量は小さく、急がない。

## Current State
- `emo-text-color-glyph-reuse` の後の、経路つきのヒープの記録（2026-12-25・release・`U8`・12 回のトーク）で 4 個残った。3・4・5・8 回目のトークに 1 個ずつで、4 個とも同じ経路（行の記録 `sync_lines` の閉包 → d2d1 → msvcrt）。
- この記録の間、行の絵・フェードの絵・字の絵は 1 枚も新しく作られていない。絵の使い回しでは、この増えは減らない。
- 前の記録（`heap-base`）にも同じ経路が在る。
- 同じ記録に、最後のトークで残った 224 バイトが 1 個、別の経路（DWrite）に在る。同じ道の 29 個のうち 28 個は解放されたので、まだ使っている途中の塊と見ている（推定）。
- 分かっていないこと: D2D の中で何に使われる塊か。どの描きの命令で増えるか。上限まで伸びて使い回される控えか、解放の仕組みの無い増えか。

## Desired Outcome
- この 224 バイトが、上限の在る控えか、解放されずに増え続ける塊かが分かる。
- 増え続ける塊で、areka の側の使い方（命令の列・装置の文脈・描く道具の持ち方）が元なら、直して増えを止める。
- D2D の側なら、最小の再現と、areka でできる手当ての可否を記録して終える。

## Approach
**提案（未決・要件の討議で決める）**: 小さい再現から始める。

1. 行の記録と同じ描きを窓なしで何千回もくり返すプログラムを作り、10 分くらいで増えの傾きを見る。
2. 命令の種類（字の並び・下線・色つきの字・切り抜き）を 1 つずつ外して、増える命令を絞る。
3. 上限で止まるなら、控えと判断して記録で終える。止まらなければ、直してから経路つきの記録で 1 回確かめる。

採らなかった案:
- **`emo-text-color-glyph-reuse` で直す**: 元が D2D の中のどれかを分けていない。確かめに実機の記録を何度も重ねる。

## Scope
- **In**: 行の記録の下で残る 224 バイトの切り分けと、areka の側で止められるときの直し。
- **Out**: 色つきの字形の絵の使い回し（完了 `emo-text-color-glyph-reuse`）・WinUI3 の窓の開閉ごとの増え（`reactor-window-reopen-growth`）・見た目の変更。

## Boundary Candidates
- 再現のプログラムと数え方
- 行の記録（`areka-emo-text` の `viewbox_draw*.rs`）と、wintf の命令の列の口

## Out of Boundary
- トークのほかの確保の削減。

## Upstream / Downstream
- **Upstream**: 完了 `emo-text-color-glyph-reuse`。
- **Downstream**: なし。

## Existing Spec Touchpoints
- **Adjacent**: `areka-emo-text` の `viewbox_draw*.rs` を触る spec（`text-typesetting`・`choice-marker-styling`・`balloon-markers` など）。直しが要ると分かったときだけ重なる。

## Constraints
- メモリの調べなので、原則として `/release` の直前のウェーブに 1 本だけ置く。着手の席は次の棚卸で決める。
- 上限まで伸びて使い回される控えは、リークとして扱わない。
- 経路つきの記録には、ヒープの記録の仲介役（予定のタスク `areka-heap-trace`）が要る。2026-12-25 の時点で入れてある。
- 画素を変えない。

## 根拠
- `.kiro/specs/completed/emo-text-color-glyph-reuse/research.md` 20 章（経路・数・採り方・測っていないもの）。

## 起票の見積もり
4〜8 タスク（S）。控えか D2D の側と分かれば、切り分けの記録で終わる。

- 優先度の区分: B。要件定義のモデル: Opus。クラウドは不可（実機でメモリを測る）。
