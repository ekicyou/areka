# Brief: window-snap-other-windows

> 出どころ: 2026-12-12 棚卸56で `window-snap`（2026-10-15 開発者が起票を頼んだ・v0.4.0・区分 A）から切り出した。正典のお座り（`\![set,alignmenttodesktop,osuwari,…]`）の全部で 30〜38 タスクになり、上限の 30 を超えるため。`window-snap` が「画面の矩形に座る」まで、この spec が「ほかのアプリの窓に座る」を持つ。

## Problem

- マスコットを、ほかのアプリの窓の縁に腰かけさせる・ぶら下げる・窓の陰から覗かせることができない。例: 台本に `\![set,alignmenttodesktop,osuwari,--target=active,--target-origin=center.top,--side=bottom]` と書いても、前面のメモ帳の上端には座らず、ワークエリアの下端に居るだけになる（`window-snap` の着地の後の姿）。
- 使う人は「デスクトップに住んでいる」感じを、ゴーストの作者は SSP と同じ台本がそのまま動くことを期待する。

## Current State（main `8db2be08`・2026-12-12 に読んだだけ）

- `osuwari` を扱うコードは無い。`window-snap` が、オプションの読み・位置の計算・画面の矩形（`--area=`・`--side=`）に座る道・ドラッグの比率・descript の値を先に作る。
- ほかのアプリの窓を見張るコード（前面の窓の替わり・移動・大きさ・最小化・破棄を受ける口）は wintf に無い。
- 重なりの順は `crates/wintf/src/ecs/window/` の `zorder_chain*` が持つ。頭の説明に「繰り返し見て直すことをしない」と書いてある。
- `surfaces.txt` の `point.osuwaripos.x`／`.y` は読んでいない（読み手は `crates/areka-parsers/src/shell/{decode,model}.rs`）。

## 正典（ukadoc・2026-12-12 に MCP で引き直した・SSP 2.9.33／2.9.34）

- **相手の選び方** `--target=`: `active`（既定）は前面の窓。前面が座れない窓なら直前に座れた窓に座り続け、まだ無ければ相手なし。`@文字列` は題名に含む窓のうち座れるもので、手前にあるもの。`#数値` は窓の番号。`fix` は常に相手なし（`window-snap` の持ち分）。
- **座れない窓**: 最小化・非表示・別の仮想デスクトップ・所有された窓（ダイアログなど）。`active` のときは自分の窓と、デスクトップ・タスクの切り替え・スタートなどシェルの窓も除く。`@`・`#` で名指した窓はこの除外を受けない。
- **矩形**: 見た目の枠で測る（Windows 10 以降の見えない枠を含まない）。基準の画面は相手の窓が居るモニタ。
- **見切れ**: 座ると全モニタを囲む矩形（`--margin=` で広げる）からはみ出すなら、基準の矩形に替えて 1 回だけ求め直す。`--noclip`・`fix`・相手なしでは調べない。
- **追う間隔** `--interval=`: 既定 100 ミリ秒・10 未満は 10。何も変わっていなければ求め直さない。
- **前後** `--zorder=`: `front`（既定）は相手より下に居るときだけ相手の直上へ移す。`back` は相手のすぐ奥を保ち、間に窓が入ったら次の位置確認で戻す。相手が最前面の窓のときと「常に手前に表示」のゴーストの扱いも決まっている。
- **サーフェスのお座り位置** `point.osuwaripos.x`／`.y`: 既定の `--origin=osuwari` が使う点。書いていなければ `point.basepos.x`／`.y` と同じ。サーフェスの拡大縮小に合わせて変わる。

## Desired Outcome

- 正典の記述例（前面の窓の上端に腰かける・右上に座る・奥から覗く・足元を乗せて立つ）が、書いてあるとおりに動く。座れないときは `window-snap` の道（基準の矩形）に落ちる。
- 相手の窓が動く・大きさが変わる・閉じる・最小化する・前面の窓が替わると、正典の間隔の内に付いて行くか落ちる。
- 座っていないゴーストには見張りの負荷を 1 つも足さない。

## Approach（推す形・要件の段で覆してよい）

- 窓の見張りは OS の知らせ（`SetWinEventHook` のプロセスの外で受ける形）を wintf で受け、UI スレッドの部品の値として出す。座っているゴーストが 1 体も居ない間は登録しない。
- 見た目の枠は DWM（`DWMWA_EXTENDED_FRAME_BOUNDS`）、仮想デスクトップの隠れは `DWMWA_CLOAKED` で取る。
- 相手の矩形と「座れるか」を、`window-snap` が作る純粋な位置の計算へ入力として渡す。見切れの求め直しも同じ純粋な計算の中に置く。

## 議題（要件の段で決める）

1. **知らせと間隔**: 正典の `--interval=` は「位置を調べる間隔」。OS の知らせで受けてすぐ付いて行く形（間隔は上限の意味になる）か、間隔ごとに調べる形か。推す形は知らせ（採らない方向「見張りのためのポーリング」に合う）。
2. **`--zorder=back` の戻し**: 「間に窓が入ったら戻す」と、今の重なりの順の「繰り返し見て直さない」をどう合わせるか。
3. **管理者で動くアプリの窓**: 知らせが届くか・座れるかを実機で確かめ、届かないときの扱いを決める。
4. **`point.basepos` の読み**: `surfaces-basepos`（いつか）が持つ。着地までは既定の足元の中央を使ってよいか。

## Scope

- **In**: `--target=active`・`@文字列`・`#数値`・座れない窓の見分け・見た目の枠・見切れ（`--margin=`・`--noclip`）・`--interval=`・`--zorder=`・`point.osuwaripos.x`／`.y`・対応表（`doc/COMPAT_ARCHITECTURE.md` §8）。
- **Out**: 画面の矩形に座る道・オプションの読み・ドラッグの比率・descript の値（`window-snap`）／内蔵 SAORI の `osuwari`（互換モジュール）／吸着の状態をシェルへ渡すこと・落下・積み重なり（覚え書き・区分 D）／ほかのアプリの窓を動かす・閉じる・中身を読むこと。

## Boundary Candidates

- wintf のほかの窓の見張り（登録・解除・絞り込み）と、見た目の枠・隠れの読み。
- 座れる窓の見分け（純粋な判定・窓の事実を入力に取る）。
- 見切れの求め直し（`window-snap` の位置の計算の上に足す）。
- 相手との前後の順（wintf の `zorder_chain*` の隣）。
- `surfaces.txt` の `point.osuwaripos` の読み。

## Out of Boundary

- 待機中の負荷を増やす作り（座っていない間の見張り）。
- SSP の動きの実測を写すこと（意味は ukadoc から取る）。

## Upstream / Downstream

- **Upstream**: `window-snap`（オプションの読み・位置の計算・画面の矩形に座る道）。
- **Downstream**: 覚え書きに残した「吸着の状態をシェルへ渡す・落下・積み重なり」。

## Existing Spec Touchpoints

- **Extends**: `window-snap`。
- **Adjacent**: `window-timed-directives`（`crates/areka-runtime/src/frame.rs`）・`taskbar-thumbnail`（wintf の `window/mod.rs` と束縛）・`seriko-animation-options`・`shell-hover-animation`（`shell/{decode,model}.rs`）・`surfaces-basepos`（`point.basepos` の読み）・`zorder-property`・`zorder-chain-residue`。
- 網羅台帳に `osuwari` と `point.osuwaripos` の行は無い（正典の写しが 8 月 24 日のまま）＝行を足すのは `ukadoc-catalog-refresh` の後。実装は待たない。

## Constraints

- 1 フレーム遅らせて付いて行く作りは採らない。見張りの知らせが届いたフレームで位置を決める。
- 決定論のテスト: ほかの窓の一覧・矩形・前面・時刻を注入して検査できる形。常時のテストは本物のほかの窓に頼らない。
- `EVENT_OBJECT_LOCATIONCHANGE` は文字のカーソルやポインタでも大量に届く＝窓そのもの（`OBJID_WINDOW`）と、相手の窓だけに絞る。
- 外部クレートはそのまま使う。新しい束縛は `crates/tool-bindings/src/wintf.txt` に足して作り直す。1 ファイル 1,000 行以下。

## 申し送り（window-snap より）

- 吸着の向きの振り分けは `place_anchored`（`PlaceCause` は `Resit`・`Drag`・`Script`・`Pattern`）の 1 か所にまとまった。相手の窓の矩形を渡す口は、ここと `osuwari_geometry` の入力 `SeatInput`（`frames`・`points`）になる。
- 今は `--target=` が `fix` 以外でも相手を探さず、`osuwari_no_target_search` を記録して作業領域に座る。`--interval=` は読むだけで使わない。
- 組の子への連れ動き・控えのモニタ・台本の書き込みが断られたときの扱いは、`completed/window-snap/design.md` の Decisions 5・10〜13 で決めた。

## 2026-12-19 棚卸58の再測定（main f4274d0dd）

- 前提の変化: `window-snap`（PR#652）が着地した（上の申し送り）。オプションの読みは `crates/areka-placement/src/osuwari_args.rs` が `--target=` の 4 つの形（`Active`・`Fix`・`Title`・`Handle`）・`--interval=`・`--noclip`・`--margin=`・`--zorder=` まで済ませた＝この spec は読みを足さない。相手を探さない記録は `follow/osuwari_seat.rs` の 232 行目、お座りの点は同じファイルの 631 行目で基準位置をそのまま使う（`shell/{decode,model}.rs` は `point.osuwaripos` も `point.basepos` もまだ読まない）。作業領域が変わった時の座り直しは `crates/areka-runtime/src/frame/work_area_sync.rs` → `resit_osuwari` の道＝相手の窓の変化も同じ形でつなげられる。
- 前の測りから引き継ぐ前提: `--zorder=back` の戻しは、頼まれた時だけ測って直す `ReassertZOrder`（`crates/wintf/src/ecs/window/zorder_pair.rs`・950 行＝足す分は新しいファイルへ）が先例。`point.osuwaripos` は「表示倍率 × DPI」の描く倍率に合わせる（`osuwari_seat.rs` が `--x`・`--y` に掛けている倍率と同じ）。
- 触るファイル（見込み）: wintf の `ecs/window/mod.rs`(44)＋見張りの新しいファイル・`crates/tool-bindings/src/wintf.txt`(609)・`crates/wintf/src/bindings.rs`（生成物）・placement の `follow/{osuwari_seat.rs(739), osuwari_geometry.rs(317)}`・`basepos.rs`(34)＋相手を選ぶ純粋な判定の新しいファイル・areka-runtime の `frame/work_area_sync.rs`(284) か `frame.rs`(575)＋新しいファイル・`crates/areka-parsers/src/shell/{decode.rs(828), model.rs(781)}`・`doc/COMPAT_ARCHITECTURE.md` §8。依存のクレートは増えない（束縛は作り直すだけ）。emo-text に触らない。
- 規模: 16〜20 タスク（変わらず）。分割の案: なし。まとめ: なし。
- 先に要るもの: 働きの上では無し（`window-snap` は着地済み）。v0.4.0 で同じウェーブに置かない相手は 2 本: `seriko-animation-options`（`shell/decode.rs`・`model.rs`＝`point.osuwaripos` の読み）と `window-timed-directives`（`frame.rs`）。`frame.rs` は、見張りを `frame/work_area_sync.rs` の側から呼べば避けられる（あちらは `work_area_sync.rs` を触らない）。`parsers` の重なりは、`point.osuwaripos` の読みを同じ読み方の `surfaces-basepos` へ渡さない限り残る＝C44 に `seriko-animation-options` が居る間は前へ出せない。`mouse-hover-event`・`end-task-helper-tree`・`parallel-visual-script`・`emo-text-color-glyph-reuse` とは 0。版の外: `surfaces-basepos`（`decode.rs`・`model.rs`・`basepos.rs`）・`zorder-property`・`zorder-chain-residue`。
- 優先度の区分: A（切り出し元の `window-snap` の開発者の依頼を引き継ぐ）。版: v0.4.0。
- 要件定義のモデル: Opus（動きの決まりは正典が細かく書いている。OS の知らせは UI スレッドで受けるので新しい並行の約束を作らない。作業領域の見張り〈`MonitorSnapshot`〉と座り直しの道が先例）。
- 見つけた穴・古くなった記述: ⑴ 交代モードで隠れたゴーストが座っている間も見張りを続けるか（配置は隠れている間も書く決まり・Desired Outcome の「座っていないゴーストには負荷を足さない」と並べて）を要件で決める。⑵ Current State の「`osuwari` を扱うコードは無い」は古い（上の申し送りと前提の変化で読む）。同じ節の「重なりの順は `zorder_chain*` が持つ」に、頼まれたときに直す `zorder_pair*` が抜けている。⑶ `osuwari_seat.rs` は 739 行＝相手を探す道は新しいファイルへ。
