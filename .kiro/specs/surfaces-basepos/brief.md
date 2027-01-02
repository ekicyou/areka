# Brief: surfaces-basepos

> **種別**: 追跡 spec（正典先送りの 4 点セット＝完全語彙＋縮退シーム＋追跡 spec＋roadmap 明記）。②parsers（surfaces 転記層）＋⓪ghost（move 解決）帰属の小型ユニット。
> **源**: `areka-P0-sakura-dialogue-tags` 要件ディスカッション議題4（2026-07-18 A-1 決裁・R5.2 が正本）。
> **着手ゲート**: M1 外。`point.basepos` を宣言する実シェル／fixture の適合が必要になった時（M2 シェル互換拡充）に解禁。

> **📌 2026-08-13 追記(63)（`areka-P0-scope-chain-gap` からの申し送り・前提の更新）**: **`\![move]` の座標算出式が変わった。** 本 brief が差し替え対象とする `BaseposResolver` 型シームは**無傷**（宣言 basepos の実導出は従来どおり trait の別実装を差すだけで済む）が、式と署名が変わっているため着手時に再突合すること。
> - **変更点**: `resolve_move_target_position`（`crates/areka/src/emo2_boot/move_cue.rs`）が `k: ScaleRatio` 引数を取り、**台本由来の `dx`／`dy` を `placement::scale_signed` で k 倍**するようになった。`apply_move_directive` も同じく `k` を取る。k の真実源は表示層の `applied_ratio`（実際に絵へ掛かった k）。
> - **是正後の式**: `x' = base_pos.x + basepos(base窓).x + k·dx − basepos(対象窓).x`（Y も同型）。fixture 検算は `x' = pos0.x + w0/2 + k·(−353) − w1/2`。k=1 なら従来式と一致する。
> - **`AxisSpec::Px` の契約が是正された**: doc は「物理 px」と書いていたが実際には台本の作者基準値が素通しで入っていた。**「作者基準 px・k 倍は解決側の責務」**へ改めた（転記層 `parse_move_directive` はスケールしない＝parser は転記層の正典を維持）。
> - **理由（実測）**: 拡大率 200% で emo2 の二体が **365px 重なる**欠陥。過剰分 353px はスケールし損ねた `dx` そのものだった。是正後は 12px（＝100% の 6px のちょうど 2 倍）。
> - **⚠️ 互換上の裁定が未確定**: 参照実装 SSP は `\![move]` オフセットを**無スケール**で適用する（`.kiro/specs/completed/areka-P0-scope-chain-gap/ssp-oracle-notes.md` の SSP 自己不整合 #2）。ゆえに本是正は**意図的な SSP 非互換**である。同種の値 `windowposition.x/y` が実測で `wp.x × k` と確定していること（`placement/windowposition.rs` の SSP 実測表）との内部整合を優先した判断だが、**互換対応表（COMPAT §8）への記録が要る**。scg 側で記録するが、本 spec が `\![move]` 意味論を扱う際は**この裁定を前提として引き継ぐこと**（旧挙動へ戻す設計をしないこと）。

## Problem

`\![move]` の基準位置語彙 `base` は正典で「**base は surfaces.txt 内の point.basepos 指定に従う**」（一次 SSP HTML `list_sakura_script.html` `\![move]` 項）。しかし宣言 `point.basepos.x/y` の実導出（surfaces.txt からの転記→move 解決での宣言値優先）は areka に存在しない（`grep basepos` → 全 codebase 0 件・emo2 fixture の surfaces.txt を含む）。

M1（sakura-dialogue-tags）は**正典既定のみを実導出**する: `point.basepos.x` 既定＝サーフェス幅÷2／`point.basepos.y` 既定＝下端（`ukadoc:descript_shell_surfaces:point.basepos.x/y`）。emo2 は `point.basepos` を宣言しないため**正典既定がそのまま適用される正規経路**であり、fixture は canon 通りに動く（Y=fix ゆえ実効は basepos.x のみ）。宣言形の実導出だけが先送りされる。

## Current State

- emo2 `shell/master/surfaces.txt` は `point.basepos` を宣言しない（2026-07-17 実測）。
- `completed/areka-P0-sakura-dialogue-tags` R5.2 が既定 basepos 算出＋**差し替え可能な型シーム**を要件化・着地済み（2026-07-18）: `BaseposResolver` trait（`fn basepos(&self, window_size: SizeI) -> PointPx`）＋既定実装 `CanonDefaultBasepos`（x=幅÷2・y=下端）＝`crates/areka/src/emo2_boot/move_cue.rs`。座標算出は `resolve_move_target_position`（同ファイル）が `BaseposResolver` を注入で受け取る形＝本 spec（宣言 `point.basepos` の実導出）はこの trait の別実装を差し替えるだけで済む型シームが確保済み。
- 裸 `base`（ドット無し形・正典形式は `X基準.Y基準`）は `base.base` と等価に解する areka 裁量を対応表へ記録済み（同 R5.2）。

## Desired Outcome

surfaces.txt の `point.basepos.x/y` 宣言が parse で転記され、move 解決が**宣言値を正典既定に優先**して用いる。宣言ありシェルで `\![move,...,base,base]` が宣言基準点どおりに動く（決定論檻＋宣言ありシェルでの実機確認）。

## Approach

1. ②parsers（surfaces 転記層）へ `point.basepos.x/y` の転記を追加（転記層の規律＝解釈せず記述保持・[[areka-parser-transcribes-tree-downstream]]）。
2. ⓪ghost の move 解決型シーム（M1 予約済み）へ宣言値を差す（宣言なし＝既定 fallback 維持）。
3. 檻: 宣言あり／なし両経路の決定論 unit＋宣言ありシェルの実機サインオフ。

## Scope

- **In**: `point.basepos.x/y` の parse 転記／move 解決の宣言値優先＋既定 fallback／決定論檻。
- **Out**: basepos を消費する他機能（バルーン初期配置等）／SERIKO 側の basepos 消費／`\![move]` の他の意味論（dialogue-tags で確定済み）。

## Upstream / Downstream

- **Upstream**: `completed/areka-P0-sakura-dialogue-tags`（既定 basepos＋型シームの正本・R5.2）／completed shell-parse 系（surfaces 転記層）。
- **Downstream**: emo2 以外の実シェル適合（`emo2-conformance-e2e` の後継たる実ゴースト互換検証）。

## Constraints

- 正典は ukadoc（emo2 は最小適合 fixture）。転記層は解釈しない。決定論檻必達。
- 宣言なしシェルの挙動（既定経路）は本 spec で**一切変えない**（非退行）。

---

> **📌 2026-09-02 棚卸⑫**——アンカー **ドリフト 0**（`move_cue.rs:338 BaseposResolver`／`:347 CanonDefaultBasepos`／`:392-398` に `k: ScaleRatio` 第 5 引数・parsers `basepos` 0 件・emo2 `surfaces.txt` 未宣言・COMPAT §8 :146）。追記(63) の再突合は済み（式・署名とも記載どおり・`\![move]` k 倍は意図的 SSP 非互換の裁定で不変）。前提「`point.basepos` を宣言する実シェルの適合」は未充足＝M2 ゲート据え置き。規模 S・wintf 直近コミットと非交差。


---

## 2026-10-02 棚卸⑳の再測定（main `03e8d7d6`・α 完成宣言の後）

- 優先度 低・据え置き（basepos を宣言するシェルが要るまで始めない）。
- **brief の誤り**: 「trait の実装を差し替えるだけ」は成り立たない。`fn basepos(&self, window_size)` は面の番号を受け取らないが、宣言された basepos は面ごとの値である＝trait の形を変える必要があり、値は作者の画素なので拡大率を掛ける。
- シェルのパーサ（`areka-parsers/src/shell/{model,decode}.rs`）を `shell-balloon`・`surface-element-nesting`・`animated-image-playback` と共有＝それらの後。


## 2026-10-04 棚卸㉑の再測定（main `634032f6`・C2 の着地の後）

- 規模: S（5〜8 タスク）。据え置きのまま（basepos を宣言するシェルが要るまで始めない）。
- 前提の状態: 着手の条件（`point.basepos` を宣言する実シェルの適合が要ること）は未。シェルの element の列では `surface-element-nesting`・`animated-image-playback`・`balloon-element-order` の後。
- 崩れた前提／古くなった位置:
  - `crates/areka/src/emo2_boot/move_cue.rs` の `BaseposResolver`（`fn basepos(&self, window_size: SizeI)`）・`CanonDefaultBasepos`・`resolve_move_target_position` は棚卸⑳のまま。`basepos` を読む所は parsers・compose に 0 件。棚卸⑳の訂正（trait は面の番号を受け取らないので形を変える・値は作者の画素なので拡大率を掛ける）も有効。
  - `shell-balloon` が「`surface*`ブレスの中の行を、画像の読み手とは別の 2 つ目の転記で拾う」前例（`crates/areka-parsers/src/shell/boxes.rs` の `parse_boxes` → `crates/areka-emo-compose/src/boxes.rs` の `fold_boxes`）を作った。`point.basepos.x/y` も同じ形で拾えば `Shell`・`Surface` の型（構造体リテラルで 30 を超えるファイル）に触らずに済む。逆に `decode.rs` の読み手に欄を足すと、その波及を本 spec が負う。
- 触るファイル（並走の照合用）:
  - `crates/areka-parsers/src/shell/` の新規の転記（`parse_boxes` と同じ型）か `decode.rs`・`model.rs`
  - `crates/areka-emo-present/src/shell_target.rs`（面ごとの basepos の表を運ぶなら）
  - `crates/areka/src/emo2_boot/move_cue.rs`（trait の形）と `move_cue_tests.rs`
  - `doc/compat-architecture.md` §8・`doc/ukadoc-coverage/ledger/assets.toml`
- 議題（答えで作業が変わるものだけ）: 着手のときに、転記を `parse_boxes` と同じ 2 つ目の転記にするか、画像の読み手（`decode.rs`）へ足すか（推し: 前者）。
- 見つけた穴: 無し。


## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: S（5〜8 タスク）。切らない。段は据え置きのまま。
- 前提の状態: 着手の条件（`point.basepos` を宣言する実シェルの適合が要ること）は未。同梱の検体でシェルを持つ 4 本（`vendors/sample_ghost/` の emo2・claudia・konnoyayame・R_POST_and_KOMAINU）の `surfaces.txt` に `basepos` は 0 件。
- 崩れた前提／古くなった位置:
  - `crates/areka/src/emo2_boot/move_cue.rs` の `BaseposResolver`（`fn basepos(&self, window_size: SizeI)`）・`CanonDefaultBasepos`・`resolve_move_target_position`・`apply_move_directive` は棚卸㉑のまま（同ファイルの最後の変更は C3 より前）。`basepos` を読む所は parsers・emo-compose・emo-present に 0 件。棚卸⑳の訂正（trait の形を変える・値に拡大率を掛ける）も有効。
  - `surfaces.txt` の行を画像の読み手とは別に拾う前例が 2 つになった（`shell/boxes.rs` の `parse_boxes` に加え、`mcp-expression-table` の `shell/surfacetable.rs`。どちらも `shell/mod.rs` に 1 行足しただけ）。2 つ目の転記にすれば、`shell/{model,decode}.rs` を分け合う `element-base-method`・`collisionex-regions`・`seriko-trigger-intervals`・`element-clipping-option` の並びを待たずに済む。
- 触るファイル（並走の照合用）:
  - `crates/areka-parsers/src/shell/` の新しい転記のファイルと `shell/mod.rs` の 1 行（前者を採れば）
  - `crates/areka-emo-present/src/shell_target.rs`（面ごとの basepos の表を運ぶなら＝`self-alpha-declaration`・`placement-measure-bake-once` の案 B と同じファイル）
  - `crates/areka/src/emo2_boot/move_cue.rs` と `move_cue_tests.rs`
  - `doc/compat-architecture.md` §8・`doc/ukadoc-coverage/ledger/assets.toml` の `point.basepos.x`・`.y` の 2 行
- 議題（答えで作業が変わるものだけ）: 棚卸㉑のまま（2 つ目の転記にするか・推しは前者）。
- 見つけた穴: 無し。


## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- 前提の変化: 無し。据え置きのまま（`point.basepos` を宣言するシェルが要るまで始めない）。`basepos` を読む所は今も `crates/areka/src/emo2_boot/move_cue.rs` とそのテストだけで、parsers・emo-compose・emo-present に 0 件。`BaseposResolver` の形（面の番号を受け取らない）も棚卸㉒のまま。
- 触るファイル: 棚卸㉒のまま（parsers の新しい転記のファイルと `shell/mod.rs` の 1 行・`move_cue.rs`・面ごとの表を運ぶなら emo-present の `shell_target.rs`・台帳 `assets.toml` の 2 行・`doc/compat-architecture.md` §8）。
- 規模: 5〜8 タスク。切らない。
- 先に要るもの: 着手の条件（宣言する実シェルの適合が要ること）は未。
- 優先度の区分: D（据え置き）。
- 要件定義のモデル: Opus。
- 分割の案: 無し。
- 見つけた穴・古くなった記述: 無し。

## 申し送り（2026-10-17・`areka-P0-move-canon` の要件ディスカッションから）

- `\![move]` の座標の式がもう一度変わる。`move-canon` は参照点（`base-offset`／`move-offset` の 9 点と `base`）を読むようになり、`BaseposResolver`（既定の basepos）を使うのは参照点 `base` の解決だけになる。上の追記(63)の式は「`base.base` で合わせたとき」の特例になる。宣言された basepos へ差し替えるときに変わるのは、参照点 `base` の解決だけ。

## 申し送り（window-snap より）

- `BaseposResolver` と `CanonDefaultBasepos` の置き場所が `areka_placement::basepos` に移った。`areka-runtime` の `move_cue_geometry.rs` は再輸出だけをしていて、`\![move]` の呼び手は変わっていない。宣言された `point.basepos` を差す resolver は、この 1 か所に足す。
- お座りの合わせる点は、`osuwari_geometry` の入力 `SeatInput.points`（`WindowPoints { base, osuwari }`）で渡す。作るのは `follow/osuwari_seat.rs` の `window_points` で、`base` は `CanonDefaultBasepos`（足元の中央）、`osuwari` は表示している面の `point.osuwaripos` を今の大きさへ写した点（裏返しも反映）。書かれていない軸は `base` と同じ値になる。本 spec に残るのは `point.basepos` を読んで `base` に差すことだけで、`point.osuwaripos` の読みは変えなくてよい。

## 前提（window-snap-other-windows の実装から）

- `point.osuwaripos` は `areka-parsers` の `shell/osuwari_point.rs` が読み、`shell/decode.rs` が `DefRef::OsuwariPoint` として登場順の列へ積む。`areka-emo-compose` の `fold.rs` が面の番号ごとの表に配り、`areka-emo-present` の `shown_osuwari_point` が表示中の面の点を返す。`point.basepos` を同じ道で運ぶときの前例になる。
- お座りの型は次の形（欄の名前）。`SeatInput`＝`frames`・`monitor`・`target`・`size`・`points`・`spec`・`offset_px`・`ratio`・`last_placed`・`clip`・`window_dpi`。`SeatOutcome`＝`position`・`monitor`・`pick`・`target`・`ratio`・`seated`・`clip`。`OsuwariSeat`＝`spec`・`monitor`・`ratio`・`last_placed`・`target`・`last_sat`・`clip`・`seated`・`child_noted`。

## window-timed-directives からの申し送り（2026-12-20）

- タグの倍率（`\![set,scaling]`）は、シェル原点（`point.basepos`）を画面の同じ点に留めて窓の大きさを変える。呼ぶ所は `crates/areka-placement/src/follow/window_move.rs` の `resize_window_by` で、`top_left_keeping_origin(&CanonDefaultBasepos, …)` を使う。宣言の `point.basepos` を読むようになったら、ここも `\![move]` と一緒に替える。
- `BaseposResolver` と `CanonDefaultBasepos` は今は `crates/areka-placement/src/basepos.rs` にある（上の各節の `move_cue.rs` は古い場所）。

## 申し送り（`config-parse-diagnostics` より・2026-12-24）

- `config-parse-diagnostics` が先に着地すると、`point.basepos.*` は「未対応のキー」として記録される。読むようにしたら、この spec が `SurfaceKey` に登録する。
- 出どころ: `config-parse-diagnostics/design.md`「ほかの spec との順」。

## 申し送り（`currentghost-property-others` より・2026-12-24）

- `currentghost-property-others` は、窓の矩形と基準点のプロパティを、今の下端中央の決まりで答える。基準点が変わるこの spec が、`RectPart::BaseX`・`BaseY` と `project_resize` の付け替えを直す。面ごとの基準点は `SurfaceFact` に足せる。
- 出どころ: `currentghost-property-others/design.md`「並行する spec との調整」。

## 申し送り（`element-keyframe-motion` より・2027-01-02）

- サーフェス全体の動きの変形の中心は、今は幅の真ん中と下端だけを使う。宣言された点を読むようにしたら、`areka-emo-compose/src/motion/place.rs` の `center_of` を直す。
- 「areka は `point.basepos` をまだ読まない」という文を、`doc/keyframe-grammar.md` の変形の中心の節と、`doc/compat-architecture.md` §8 の「キーフレームの動き」から消す。
