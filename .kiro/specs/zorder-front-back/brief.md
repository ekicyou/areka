# Brief: zorder-front-back

> **源**: `zorder-property` の要件ディスカッション（2026-12-23）の議題 1・8。開発者が「別の spec に分ける」を承認した。
> **台帳への登記**: まだ無い。次の棚卸で `roadmap.md` に載せる。

## Problem

SSP 2.9.35 で、重なり順の指定に `front`・`back` の書き方が増えた。キャラクターが多いゴーストで、全員を並べずに「\0 だけ最前面」と書ける。areka はこの書き方をタグ・descript・プロパティのどれでも受けず、指定の全体を断る。

もう 1 つ欠けがある。正典は、descript の `seriko.zorder` がシェルに無ければゴーストの descript.txt の値を使うと定める。areka はシェルの値だけを読むので、ゴーストの側にだけ書いた指定は効かない。

## 正典（ukadoc・2026-12-23 に MCP で確認）

- `\![set,zorder,…]`（id `ukadoc:list/sakura-script/surface/bang-set-zorder-ID-ID`）
  - `front,1,0,back,3,2` は、手前から \1・\0・（それ以外）・\3・\2 の順になる。それ以外は、スコープ ID が小さいものほど手前。
  - 何回かに分けて実行すると、それぞれの末尾へ追加される。指定済みのスコープ ID を指定し直すと、その位置へ移る。前と後ろの両方には入らず、後の指定になる。
  - ほかの書き方とは併用できない。後から実行した書き方に切り替わり、前の指定は捨てられる。
  - バルーンは「スコープIDだけを並べる記法と同じく、いちばん手前のキャラクターより手前に並ぶ」。
- descript の `seriko.zorder`（id `ukadoc:descript/shell/descript-txt/seriko.zorder`）: `back,0,front,2,1` のように 1 行に続けて書ける。シェルに無ければゴーストの値を使う。
- `currentghost.seriko.zorder`（id `ukadoc:list/propertysystem/property-system/currentghost.seriko.zorder`）: `front,0,1;back,3` のように返る。片方だけならその分だけが返る。1 要素でもよい。ほかの書き方と混ぜると後に書いた方になる。

## Current State（`23fc674` のコードを読んだだけで、動かしていない）

- 語の読み: `crates/areka-placement/src/zorder_group_ledger.rs` の `parse_zorder_tokens` が、`front`・`back` を読めない語として断る。
- 台帳: 同じファイルの `ZOrderGroupLedger` は「組を足す・スコープの重なりは断る」だけを持つ。追加・移動・切り替えの決まりは無い。
- 並べ方: `crates/areka-placement/src/zorder_chain_compose.rs` の `compose_chain` は、指定の無いスコープを必ず最後に置く。
- ゴーストの descript: `crates/areka-placement/src/config.rs` の `build_placement_config` がシェルの値だけを読み、同じファイルのテストがそれを固定している。

詳しい調べは `.kiro/specs/zorder-property/research.md` の 7 節に在る。

## Desired Outcome

- タグ・descript・プロパティのどれでも、`front`・`back` を正典のとおりに書ける。プロパティは同じ書式で返す。
- シェルに `seriko.zorder` が無いゴーストで、ゴースト側の値が効く。

## Scope

- **In**: `front`・`back` の読み、設定の持ち方（追加・移動・切り替え）、並べ方、プロパティの読み書きの分岐、ゴーストの descript.txt の `seriko.zorder`、互換の記録と調査台帳。
- **Out**: 窓を並べて保つ wintf の仕組み、今の 2 つの書き方の決まり。

## 要件で決めること

1. バルーンの並び方。正典は「全部のバルーンが、どのキャラクターよりも手前」と読める。areka の数字の書き方は `b1,s1,b0,s0` のようにスコープごとに並べるので、この読み方なら今の並べ方も SSP と違う。SSP の実際の動きを先に確かめる。
2. descript の `front`・`back` に、タグの `front`・`back` を足したときの結果と、`\![reset,zorder]`・シェルの切り替えでの戻り方。
3. ゴーストの descript を読むと、既存のゴーストの並びが変わることがある。変えてよいか。

## Upstream / Downstream

- **Upstream**: `zorder-property`（書かれた形を台帳に覚える変更と、プロパティの読み書きを先に入れる）。
- **Downstream**: 無し。

## 規模の見立て

M。最も大きいのは台帳の新しい状態である。
