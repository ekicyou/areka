# Brief: text-reveal-dance

> 2026-10-01 `/kiro-discovery` で起票（開発者指示「より夢のある仕様では、ニンテンドーのゲームみたいに、文字が踊りながら表示されるエフェクトも欲しいけど、これは Option の夢 spec として別に切ってください」）。roadmap「文字の現れ方」節。**夢・任意**＝着手の順に縛られない。**正典に無い areka 独自の演出**。本文の file:line は起票時（main `9cf09f5d`）の実測＝着手時に引き直すこと。

## Problem

- **ゴーストの作者**: 字が現れる瞬間に動きをつけた、遊び心のある見せ方（任天堂のゲームの台詞のような）ができない。

## Current State

- 1 字ずつの表示は字ごとの「現れる時刻」を持つ（`crates/areka-emo-text/src/state.rs` の `visible`）。描画は字が増えたときだけ描き足し、一度描いた字は描き直さない（文字の層は自前のスワップチェーン）。**字の位置・回転・大きさを時間で変えて描く口は無い**。
- 透明度を時間で変える仕組みは `text-reveal-fade` が作る。

## Desired Outcome（2026-10-01 開発者確定）

- **字が現れるときにだけ動き、決まった動きを終えたら定位置で止まる**。例:
  - **跳ねる**: ポーンと跳ねて定位置に戻る。
  - **揺れる**: 現れるときに小さく揺れて落ち着く。
- **ずっと動き続ける演出は作らない**（開発者裁定）。負荷が大きく、ずっと動いていたら目に毒。動きの長さは有限で、終わった字は今までどおり描いたまま（描き直さない）。
- 有効にする書き方は `text-reveal-fade` と同じ枠（バルーンのキー `text_reveal` の値の種類として足す・台本 `\![text,reveal,…]`）。フェードと組み合わせられるか（跳ねながら薄く現れる）は要件で決める。
- クリックで進めた時と `\_q` の中では動かさず、即座に定位置へ出す（`text-reveal-fade` と同じ規則）。

## Approach

- 動きは「現れる時刻からの経過」だけで決まる純関数（位置のずれ・回転・大きさの組）にする。台詞の時計の上で決定論的。
- 描画は「動いている途中の字だけを、その字の箱より広い範囲（動きの振れ幅を含む）で毎コマ描き直す」。動き終えた字は焼き付けたまま。隣の字に重なる動きをどう描き直すか（重なりの範囲の計算）が設計の山。
- 動きの曲線（跳ね・減衰する揺れ）は少数の決め打ちから始める。作者が曲線を自由に書ける仕組みは要るようになってから。

## Scope

- **In**: 跳ねる・揺れるの 2 種、`text_reveal` の値の追加、動いている字の描き直し、進める働き・`\_q` との合わせ、縦書きと横書き、1 コマの予算の確かめ、決定論テスト。
- **Out**: ずっと動き続ける演出（波打つ・震え続けるなど）・強調語だけを動かす範囲指定（要るなら別に検討）・作者が動きの曲線を書く仕組み。

## Boundary Candidates

- 動きの決まり（純粋層）と、描き直しの範囲（振れ幅を含む）と、描画の変換。

## Out of Boundary

- フェードそのもの（`text-reveal-fade`）。

## Upstream / Downstream

- **Upstream**: `text-reveal-fade`（現れ方の枠＝キー・台本・進める働きとの合わせ・描き直しの口を先に作る）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `text-reveal-fade`・`balloon-scroll-fade`・`text-ruby`（ルビの付いた字の動き）。

## Constraints

- 既定で今の出力と同じ。動きは有限で、終わった字は描き直さない（常時の負荷を増やさない）。1 ファイル 1,000 行。決定論テスト網羅は必達。


---

## 2026-10-02 棚卸⑳の再測定（main `03e8d7d6`・α 完成宣言の後）

- 夢・任意のまま（`text-reveal-fade` の後・開発者が望んだときだけ）。


---

## 2026-10-04 棚卸㉑の再測定（main `634032f6`・C2 の着地の後）

- 規模: M（8〜11 タスク）。切らない。夢・任意のまま。
- 前提の状態: `text-reveal-fade`（現れ方の枠＝キー・台本・描き直しの口）が未着手＝未。
- 崩れた前提／古くなった位置:
  - brief の「文字の層は自前のスワップチェーン」は、描き直しの判断の持ち主としては不正確（`text-reveal-fade` の棚卸⑳と同じ）。描き直す範囲は `viewbox_diff.rs`（`derive_dirty_with_overhangs`・はみ出しの帯の計算）、描画は `viewbox_draw_render.rs`（`expand_overhang_for_band` もここ）、1 コマの流れは `actor_present.rs`。動きの振れ幅を含む描き直しは、既存の「はみ出しの帯」（`LineOverhang`・`DIRTY_GUARD_IMG_PX`＝`viewbox.rs`）の考え方に乗せられる見込み。
  - シェル内バルーンの箱にも同じ道で効く。箱は字の矩形でポインタを受ける（`actor_present.rs` の `glyph_cells`）ので、動いている途中の字の当たりは定位置の矩形のままでよいか（`text-reveal-fade` と同じ論点）。
- 触るファイル（並走の照合用）:
  - `crates/areka-emo-text/src/{state.rs, viewbox.rs, viewbox_diff.rs, viewbox_draw_render.rs, actor_present.rs}`＋`text-reveal-fade` が作る透明度・現れ方の新しいファイル
  - `crates/areka-parsers/src/balloon/{model.rs, parse.rs}`（`text_reveal` の値の追加）
- 議題（答えで作業が変わるものだけ）: なし（フェードとの組み合わせの可否は要件で決める＝brief のまま）。
- 見つけた穴: なし。


---

## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: M（8〜11 タスク）のまま。切らない。夢・任意（据え置き）のまま。
- 前提の状態: `text-reveal-fade`（現れ方の枠・描き直しの口）は今も未着手＝未。
- 崩れた前提／古くなった位置:
  - C3 で `state.rs`・`viewbox_diff.rs`（`derive_dirty_with_overhangs`・`LineOverhang`）・`viewbox_draw_render.rs`（`expand_overhang_for_band`）・`actor_present.rs`（`glyph_cells`）は無変更。`viewbox.rs` は注記の言い換え（「M2」→「α 後」）だけで、`DIRTY_GUARD_IMG_PX` の考え方はそのまま＝棚卸㉑の見立てが当たる。
  - 箱の写し（`actor_box.rs` の `refresh_shown_boxes`）が「見えている字の数」で箱を数えるのは `text-reveal-fade` と同じ論点。動いている途中の字の当たりは `text-reveal-fade` の答えに揃える。
- 触るファイル（並走の照合用）:
  - `crates/areka-emo-text/src/{state.rs, viewbox.rs, viewbox_diff.rs, viewbox_draw_render.rs, actor_present.rs}`＋`text-reveal-fade` が作る新しいファイル
  - `crates/areka-parsers/src/balloon/{model.rs, parse.rs}`
- 議題: なし。
- 見つけた穴: なし。


---

## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- 前提の変化: 据え置き（夢・任意）のまま。前提の `text-reveal-fade` は今も未着手。C4 で触るファイルのうち動いたのは `state.rs`（先読みの「空回し」の印）と `actor_present.rs`（「区切り → 配置」の `arrange_lines` への切り出し）だけで、棚卸㉒の見立ては変わらない。
- 触るファイル: 棚卸㉒のまま。検査の兄弟のファイルを足す見込み＝emo-text にファイルを足す（`lib.rs` の席を使う）。`\![text,reveal,…]` の値を足しても、`\!` の受け取り手の表は `text-reveal-fade` が作る行に乗る（行は増えない）。
- 規模: 8〜11 タスクのまま。
- 分割の案: 切らない。
- 先に要るもの: `text-reveal-fade`。
- 優先度の区分: D（開発者が「Option の夢 spec として別に」と指定）。
- 要件定義のモデル: Fable（台帳のまま・動きの式と描き直す範囲を時間で決める）。
- 見つけた穴・古くなった記述: なし。

## 版

- v0.4.0・区分 A。v0.3.0 の `text-reveal-fade` と、v0.4.0 の `element-animation-easing` の使い手。

## 申し送り（balloon-text-visual-tree より）

- 文字の区画・印・箱の文字は wintf の描画の木で描く。区画は送りの節 1 つの下に行ごとの節（行の節）を持ち、行の中身が変わった行だけを記録し直して、送りは wintf の写しで済ませる（`crates/areka-emo-text/src/viewbox_draw_nodes.rs`・`viewbox_draw_record.rs`）。
- 行の節の中身は「行の絵」: 行の中身（ホバーの帯・字・下線・印）を、拡大率 k と行の原点の物理 px の端数のまま行の範囲の寸の絵に D2D で焼き、命令の列の中で変換を恒等に戻して整数の物理 px の矩形へ `NEAREST_NEIGHBOR` で 1:1 に置く。D2D の字は同じ命令の列を整数だけずらして描いても画素がずれるだけにならないので、写しと全部描いた答えをバイトで一致させるためにこの形にした。行の絵は記録のたびに 1 枚作り、使い回していない。
- 測った手間（debug・実 GPU）: 1 行の記録は直に命令の列へ記録する形より +120〜260 µs、タイプライターの 1 フレームは +100〜220 µs（フレームは 1〜2 ms のまま）。数は `.kiro/specs/completed/balloon-text-visual-tree/research.md` の「行の絵の手間の測り」。
- 行の鍵（`LineKey`）は行の中身ごと持つので、字の見た目が変わるとその行は記録し直し＝行の絵を焼き直す。
- この spec への意味: 字が回る・跳ねる間は、その字を行の絵から自分の節へ分け出し、節に字の中心を軸にした行列の変換（`element-animation-easing` の要素ごとの変換）を時刻で掛ける。変換の掛かった節は「描く範囲に依らない」宣言の条件（1:1）から外れ、wintf の決まりどおり丸ごと描き直す側に回る（描き直すのは動いている数字だけ）。回転した字は D2D で直に描くほうが、行の絵を回すより字の形が崩れない。
- 落ち着いた字を行の絵へ戻す瞬間に画素が跳ねないこと（戻った後の行の絵が、同じ状態を全部描いた答えとバイトで一致すること）を要件に置く。行の絵を使い回すか・字の節の分け方は `text-reveal-fade` の決めに合わせる。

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

## 申し送り（text-reveal-fade より）

- 字の透明度の決まり（`RevealSchedule::fading`・`opacity_of`）・字の絵（見分けの筆で行を残りの絵と字の絵に焼き分ける）・フレームを起こし続ける口（`gate_time`・`wants_next_frame`）は text-reveal-fade で着地済み。字の絵に置き方の変換を足すか、行の字の受け手で字ごとの変換を掛けるかはこの spec が決める（字ごとに違う動きにするなら、組の分け方を動きの値にも広げる）。
- 効果の境で DirectWrite がカーニングを切ることは `MarkShift` で戻している。動きのために効果を足すなら同じ戻しを通す。
- 台本の指示 `\![text,reveal,…]` に語を足すときは、COMPAT §8 の登記と受け取り手の表の見本も直す。
- 根拠は `.kiro/specs/completed/text-reveal-fade/design.md` の Revalidation Triggers。
