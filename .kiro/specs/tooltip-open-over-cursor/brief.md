# Brief: tooltip-open-over-cursor

> 2027-01-01 起票。出どころは `balloon-link-hover` の完了時の棚卸。起票した理由は、直し方が複数あり、どれで直るかを実機で何度も測らないと確かめられないため。

## Problem

- **利用者**: カーソルの上側に出るツールチップが、一瞬だけ出て消え、約 0.6 秒後に出直すことがある。
- **ゴーストの作者**: カーソルを動かしていないのに、`OnMouseLeave`・`OnMouseLeaveAll` と `OnMouseEnterAll`・`OnMouseEnter` が届き、`OnMouseHover` も 2 度届く。

## Current State

実機の走り `gui_tooltip_hover_on_every_screen` で 1 度見た（2027-01-01・150% の副画面・背の高い文 `TipTall`）。記録は `opened=7`（正しくは 6）で `answer=not_met`。走りのテストは緑のままである。

| 時刻（秒） | 起きたこと |
|---|---|
| 21.436 | `OnMouseHover` を送る |
| 21.596 | カーソルは動いていないのに `OnMouseLeave`。ツールチップは `shown=false reason="ended_before_shown"` で終わる |
| 21.603 | 部品の「開いた」の知らせ。窓は `[-1296, 1343, -1170, 2496]` で、カーソルの点 `(-1281, 1442)` を覆う |
| 21.612 | `OnMouseEnterAll`。続けて `OnMouseEnter`・`OnMouseHover` |
| 22.184 | 出直した分の「開いた」の知らせ。窓は同じ場所で、今度は離れたと数えない |

- 出た後に測った窓は `[-1296, 214, -1170, 1367]` で、カーソルの上側に収まる。「開いた」の知らせの時点の窓は、落ち着く場所より下に在る。
- マウスを下の窓へ通す印は、「開いた」の知らせを受けてから付ける（`crates/areka-reactor/src/reactor_thread/tooltip.rs` の `on_opened` → `bring_to_front` → `let_mouse_through`）。

**推測（未確認）**: 窓が現れてから印が付くまでの間に、印の無い窓がカーソルの点を覆い、Windows がキャラクターの窓へ「離れた」を送る。同じ場所に出ても起きない回が在るので、間の長さしだいと見ている。

**測っていないこと**: 起きる割合、下側に出るとき、リンク（バルーンと箱）のツールチップでの再現。リンクも同じ部品を使うので、起こりうる。

## Desired Outcome

- カーソルを動かさない限り、ツールチップの出始めで「離れた」と数えず、1 度で出る。上側に出るときも、リンクのときも同じ。

## Approach（提案・未決）

1. **印を窓が見える前に付ける**: 窓が作られた時点か、見せる前の知らせで付ける。原因を断つ形だが、WinUI3 の窓に早く触れる口が在るかを調べる必要がある。
2. **初めから落ち着く場所に出す**: 下側に現れてから上へ動く理由を調べて無くす。上側に出るときだけに効く。
3. **「離れた」を読み捨てる**: カーソルの位置が変わらず、ツールチップの窓が覆っているときは数えない。入力の側に例外が増える。

推奨は 1。1 ができないと分かったら 2 を試す。

## Scope

- **In**: 原因の確かめ、直し、キャラクター・バルーン・箱の実機の確かめ、`gui_tooltip_hover_on_every_screen` で `not_met` を赤にするかの決め。
- **Out**: ツールチップの見た目、出す場所の決め方、消えるまでの時間。

## Boundary Candidates

- 部品が窓を出す順（`crates/areka-reactor/src/reactor_thread/tooltip.rs`）。
- 「離れた」の数え方（`crates/areka-input/src/char_watch/`・`link_hover.rs`。案 3 のときだけ）。

## Out of Boundary

- メニューと、ほかの WinUI3 の窓。

## Upstream / Downstream

- **Upstream**: 完了 `shell-tooltip`・`balloon-link-hover`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: 完了 `shell-tooltip` の、出ている間はマウスを下の窓へ通すという要件。
- **Adjacent**: `inputbox-user-input`・`balloon-communicatebox`（同じ `areka-reactor` を触る）。

## Constraints

- 実機の測りは排他テストの机を取る。1 回の走りで何度も出して割合を測れる形を先に作る。
- **優先度の区分**: B。**版**: 版に縛らない（windows-reactor の列）。**規模**: S。
