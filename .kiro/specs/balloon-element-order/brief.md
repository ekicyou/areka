# Brief: balloon-element-order

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。**追跡 spec**＝`shell-balloon` が最初の版で縮めた重ね順を、element定義の並び順どおりに戻す。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- シェル内バルーンは `surface*`ブレスの element定義（`elementN,balloon,名前,X,Y`）で置くと決めた（`shell-balloon`）。element定義は並び順が重ね順（後ろほど手前）。ところが最初の版では「`balloon` の element定義は常に一番上に描く」に縮める。文字の層が画像の合成とは別の層で、常に一番上にあるため。
- このままだと、たとえば参考ゴーストのセキュリティボールが文字の手前を横切る、といった演出が書けない。書いた並び順と見た目が食い違う（最初の版は警告で知らせるだけ）。

## Current State

- 窓ごとの組み立て（`crates/areka-emo-present/src/mount.rs` の attach）は、窓の子として「文字の層の差し込み口（手前）」と「合成済みの面（奥）」の 2 つを持つ。面は emo-compose がアトラスから 1 枚に合成する（`areka-emo-compose`）。文字は emo-text が自分のスワップチェーンで描き、差し込み口に貼る。
- 当たり判定は合成の層とは別で、画家のアルゴリズム（後定義が手前）。

## Desired Outcome

- `balloon` の element定義を、他の element定義と同じく並び順どおりの重ね順で描く。最初の版の警告と縮めを外す。
- アニメーション（SERIKO の pattern）で上に重なる部品があっても、並び順の約束が保たれる。

## Approach（案・要件と設計で決める）

- 合成を「`balloon` の element定義の位置」で上下 2 枚（以上）に分け、その間に文字の層を挟む。あるいは文字を合成の中へ描き込む。性能（1 コマの予算・`recompose-budget` の先例）と、文字だけが変わるときに合成をやり直さないこと（今の利点）を天秤にかける。

## Scope

- **In**: 重ね順の挟み込み、最初の版の縮めと警告の撤去、SERIKO の重なりとの合わせ、性能の確かめ、決定論テスト。
- **Out**: `surface1000` などのサーフェスを element定義で置く機能（開発者の将来の希望・未起票）。本 spec の分け方はそれを妨げないこと。

## Boundary Candidates

- 合成の分割（emo-compose・emo-present）と、文字の層の差し込み位置。

## Out of Boundary

- シェル内バルーンの定義・行き先・切り替え（`shell-balloon`）。

## Upstream / Downstream

- **Upstream**: `shell-balloon`。
- **Downstream**: 将来の「サーフェスを element定義で置く」。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `present-write-coherence` の未達（性能）・`zorder-chain-residue`（窓どうしの重なり順＝別の話）。

## Constraints

- 文字だけが変わるコマで合成をやり直さないこと（今の性能を落とさない）。1 ファイル 1,000 行。決定論テスト網羅は必達。


---

## 2026-11-06 棚卸㉟で拾った申し送り（audit-emo-compose から）
- 完了した `audit-emo-compose` の tasks.md 3.6 が完了の棚卸へ渡した件: 箱の行どうしが同じ element 番号で（名前は違う）重なるときだけ、何も記録されない。`BoxIssue`（`crates/areka-emo-compose/src/boxes.rs` 96 行目付近）にこの場合の変種が無く、emo-present の `log_box_issue` も受け口を持たない。箱の element の並びを触るこの spec で、変種と記録の受け口を足すか決める。区分 B（潜在）・版に縛らない列のまま。

## 2026-12-07 棚卸51の再測定（main 92e740f6）

- **前提の変化**: シェルの element の列（emo-compose の `plan.rs`）で前に居た `draw-methods-canon`・`extent-element-offset`・`animated-image-import`・`element-clipping-option`・`draw-methods-blend` は全部着地した＝この列の先頭。働きの上で待つものも無い（`shell-balloon` は着地済み）。`idle-memory-growth` が wintf の `tree_iter.rs`・`hit_test/mod.rs` に手を入れたが、兄弟の重なり順の逆（描画＝`visual_sync.rs` の `visual_hierarchy_sync_system` は先頭の子が最前面／当たり判定＝`tree_iter.rs` の `DepthFirstReversePostOrder` は最後の子が最前面）は今もそのまま。挿す位置 `box_child_index`（`crates/areka-emo-text/src/actor_box.rs` 510 行）・挿す口 `attach_window_child`（`surface_window_child.rs` 134 行）・警告の出どころ `place`（`crates/areka-emo-compose/src/boxes.rs` 266 行）・最後に表示した 1 枚 `last_shown`（`crates/areka-emo-present/src/presenter/snapshot.rs` 119 行）も在る。
- **触るファイル**: `crates/areka-emo-present/src/{mount.rs 321, presenter.rs 221, cache.rs 209, presenter/snapshot.rs 171}`／`crates/areka-emo-compose/src/{plan.rs 883, boxes.rs 464}`／`crates/areka-emo-text/src/{actor_box.rs 537, surface_window_child.rs 193}`／分ける案なら `crates/areka/src/mcp/dump_surface.rs`（490）／裁定しだいで `crates/wintf/src/ecs/common/tree_iter.rs`（302）・`ecs/layout/hit_test/mod.rs`（579）・`ecs/graphics/systems/visual_sync.rs`（427）のどれか／兄弟のテストと検体（`crates/areka-emo-text/tests/fixtures/shell-balloon/surfaces.txt` の並びを変えた版）。`plan.rs` は 883 行＝足す分は兄弟の新しいファイルへ。
- **規模**: 11〜15 タスク（10〜14 に、棚卸㉟の申し送りの `BoxIssue` の変種と記録の受け口の 1）。切らない。
- **先に要るもの**: 働きの上では無し。同じウェーブに置けない相手: `actor_box.rs` を触る `balloon-font-file`・`text-typesetting`・`text-ruby`・`shell-balloon-scale-setting`・`shell-companion-balloon` ほか／`plan.rs` を触る `seriko-interval-combinations`。性能の物差しの `present-emit-tail-latency`（`presenter/` を分け合う）の後が望ましい。ぶら下がるもの: 0 本（`surfaces-basepos` は据え置き・「サーフェスを element定義で置く」は未起票）。
- **優先度の区分**: A（シェル内バルーンは開発者の依頼 10-01・その追跡）。棚卸㉟の申し送りに潜在のバグ（B）が 1 件。
- **要件定義のモデル**: Fable（骨格を決める分かれ目に先例が無い＝合成を分けて文字の層を挟むか文字を合成へ描き込むか・wintf の兄弟の重なり順を描画と当たり判定のどちらへ揃えるか）。
- **見つけた穴・古くなった記述**: Current State の「窓の子は差し込み口（手前）と合成済みの面（奥）の 2 つ」は古い（窓の `Children` は `[差し込み口, 箱…, 合成済みの面]`・箱は element番号の大きい順）。「最初の版の縮め」の実体は 2 か所＝描画は常に画像より手前・警告は `boxes.rs` の `place`。分ける案では「箱より手前の画像」の上のクリックが奥へ当たる逆が初めて表に出る＝重なり順の裁定はこの spec の要件。動く絵は合成の回数を約 13 倍にする＝分ける案は性能の確かめが重い。議題は 2 つ（分けるか描き込むか〔分けるなら `dump_surface` の重ね直しも範囲〕・兄弟の重なり順をどちらへ揃えるか）。
- **v0.2.0 の間の割り込み**: 不可（裁定しだいで移行の一覧に在る wintf の `visual_sync.rs`・`hit_test/mod.rs` を触る。合成を分ければ emo-present の GPU の面の側〔`display.rs`・`offscreen.rs` など移行の一覧に在る〕へ、描き込む案なら D2D の新しい呼び出しへ及ぶ見込み。性能の確かめに静かな机の測りが要る）。
