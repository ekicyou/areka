# Brief: text-reveal-fade

> 2026-10-01 `/kiro-discovery` で起票（開発者指示「文字のタイプライター表現において、フェードインしながら文字を表示するモードが欲しい。よくノベルゲームで見ますよね」）。roadmap「文字の現れ方」節。**正典に無い areka 独自の演出**。普通のバルーンにもシェル内バルーンにも効く。本文の file:line は起票時（main `9cf09f5d`）の実測＝着手時に引き直すこと。

## Problem

- **ゴーストの作者**: 1 字ずつの表示で字がいきなり現れる表現しか選べない。ノベルゲームで定番の「字がふわっと現れる」見せ方ができない。

## Current State

- 1 字ずつの表示は、台詞の時計に対して字ごとの「現れる時刻」を持ち、その時刻を過ぎた字を見せるだけ（`crates/areka-emo-text/src/state.rs` の `visible`＝現れる時刻の列への `partition_point`）。単位は書記素クラスタ（`balloon-color-emoji` 完了）。
- 描画は字が増えたときだけ描き足す作りで、一度描いた字は描き直さない（文字の層は自前のスワップチェーン・`surface.rs`）。**薄れている途中の字を毎コマ描き直す口が無い**。
- 透明度を時間で変える仕組みは無い。`balloon-scroll-fade`（起票済み・押し出される行が薄れて消える）が同じ仕組みを要る。

## Desired Outcome（2026-10-01 開発者確定）

- **字が、現れる時刻から決めた長さをかけて透明から不透明へ変わる**モード。既定は無効（今と同じ＝いきなり現れる）。
- **有効にする書き方は 2 つ**:
  - バルーンのキーで既定を決める（`balloon.*`ブレスにも書ける）。例 `text_reveal,fade 150ms`。
  - 台本で切り替える。例 `\![text,reveal,fade,150]`。効くのは台詞の終わりまで（正典の `\![set,balloonwait]` と同じ持続）。`\![text,…]` は areka の文字組みの指示の入り口（ルビ・縦中横と同じ枠）。
- **既定のフェードの長さは 150ms**（`text_reveal,fade` とだけ書いたとき）。1 字の表示の間隔（今は 50ms）より長く、2〜3 字が重なって薄れていく見え方にする。
- **クリックで進めた時（`talk-fast-forward`）は、フェード中の字もまだの字も即座に不透明にする**。`\_q`（瞬間表示の区間）の中もフェードせず即座に見せる。
- 選択肢・ルビ・縦中横・絵文字も同じ規則で現れる（ルビは親文字と同時）。

## Approach

- 透明度は「今の時刻 − その字の現れる時刻」と長さから決まる純関数にする（台詞の時計の上で決定論的・模擬時刻で確かめられる）。
- 描画は「フェード中の字の範囲だけを毎コマ描き直す」。フェードが終わった字は今までどおり描いたまま。同時にフェード中の字は数文字なので重さはわずかと見込むが、1 コマの予算を確かめる（`recompose-budget` の先例）。
- 字の透明度を時間で変える仕組みは `balloon-scroll-fade` と共用する。先に着地した方が作り、後の方が使う。

## Scope

- **In**: キー `text_reveal` と台本 `\![text,reveal,…]`、透明度の純関数、フェード中の字の描き直し、進める働き・`\_q` との合わせ、縦書きと横書き、普通のバルーンとシェル内バルーン、1 コマの予算の確かめ、決定論テスト、`doc/COMPAT_ARCHITECTURE.md` §8 への areka 独自の語の登記。
- **Out**: 字が動く演出（`text-reveal-dance`＝夢）・押し出される行のフェード（`balloon-scroll-fade`）・`\c` で消えるときのフェード。

## Boundary Candidates

- 透明度の決まり（純粋層・`state.rs` の周り）と、描き直しの範囲の判断（ダーティ）と、描画（`draw.rs`／`surface.rs`）。

## Out of Boundary

- 1 字ずつの表示の時刻の決め方（`\w`・`balloonwait`・`\_q`）は変えない。

## Upstream / Downstream

- **Upstream**: α の完成宣言。進める働きとの合わせは `talk-fast-forward` が先に着地していればそちらの口を使い、後なら向こうが本 spec の口を使う（機能の前提ではない）。
- **Downstream**: `text-reveal-dance`（同じ「現れる時刻からの経過」で動きを決める）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `balloon-scroll-fade`（透明度の仕組みを共用・同じ描画の部分を触る＝直列）・`talk-fast-forward`・`sakura-time-directives`（`\_q`・`balloonwait`）・`text-ruby`。

## Constraints

- 既定で今の出力と同じ（既存テストが無改変で緑）。1 フレーム遅らせる解は取らない。1 ファイル 1,000 行（`areka-emo-text` の大きいファイルは新しいファイルで足す）。決定論テスト網羅は必達。

## 申し送り（balloon-text-visual-tree より）

- 文字の区画・印・箱の文字は wintf の描画の木で描く。区画は送りの節 1 つの下に行ごとの節（行の節）を持ち、行の中身が変わった行だけを記録し直して、送りは wintf の写しで済ませる（`crates/areka-emo-text/src/viewbox_draw_nodes.rs`・`viewbox_draw_record.rs`）。
- 行の節の中身は「行の絵」: 行の中身（ホバーの帯・字・下線・印）を、拡大率 k と行の原点の物理 px の端数のまま行の範囲の寸の絵に D2D で焼き、命令の列の中で変換を恒等に戻して整数の物理 px の矩形へ `NEAREST_NEIGHBOR` で 1:1 に置く。D2D の字は同じ命令の列を整数だけずらして描いても画素がずれるだけにならないので、写しと全部描いた答えをバイトで一致させるためにこの形にした。行の絵は記録のたびに 1 枚作り、使い回していない。
- 測った手間（debug・実 GPU）: 1 行の記録は直に命令の列へ記録する形より +120〜260 µs、タイプライターの 1 フレームは +100〜220 µs（フレームは 1〜2 ms のまま）。数は `.kiro/specs/completed/balloon-text-visual-tree/research.md` の「行の絵の手間の測り」。
- 行の鍵（`LineKey`）は行の中身ごと持つので、字の見た目が変わるとその行は記録し直し＝行の絵を焼き直す。
- この spec への意味: 現れている途中の字の透明度をフレームごとに変えると、そのままではその行を毎フレーム焼き直し、上の手間が毎フレーム掛かる。設計で次のどちらか（または両方）を決める。
  - 同じ寸の行の絵を作り直さずに使い回す。
  - 動いている途中の字だけを行の絵から自分の節へ分け出し、節の不透明度で薄れさせる（落ち着いた字は行の絵へ戻す）。区画や行の節の不透明度だけで済むフェード（行ごと・区画ごと）は焼き直しが要らない。
- 動いている字の節は「描く範囲に依らない」宣言（`DrawRangeIndependent`）の条件（1:1・`SOURCE_OVER`）から外れれば、wintf の決まりどおり丸ごと描き直す側に回る。字が行の絵へ戻る瞬間に画素が跳ねないこと（戻った後の行の絵が、同じ状態を全部描いた答えとバイトで一致すること）を要件に置く。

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

## 2026-12-09 棚卸54の再測定（main 57d06c26）

- 前提の変化: 文字の層が wintf の描画の木へ移った（`balloon-text-visual-tree`・行ごとの節と行の絵・送りは写し）。描き直す範囲の計画の `viewbox_draw_plan.rs` は消え、`viewbox_diff.rs` は行の鍵（`LineKey`）と行の集まりを出す所になった。wintf の `Visual` は節ごとの不透明度（`set_opacity`）を持つ＝申し送りの「途中の字を自分の節へ分け、節の不透明度で薄れさせる」案の口は在る。
- 前提の変化（続き）: 待機の門が入った（`idle-cpu-load`）。文字の層は前と同じフレームを描かず（`actor_frame_whole.rs` の `unchanged`）、次のフレームは次に現れる字の時刻にだけ起こす（`crates/areka-runtime/src/frame/scale_text.rs` の `next_reveal`）。薄れている途中は、最後の字の現れる時刻＋長さまで毎フレーム起こし、門を閉じない形が要る。
- 移った場所: `\!` の受け取り手の表は `crates/areka-runtime/src/consumer_ledger.rs`（`CANONICAL_ROWS`）へ、見本は `consumer_ledger_test_support.rs`、配って確かめる檻は `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`。`\![text,…]` の行はまだ無い＝本 spec が最初の行を足す。トークの終わりの時刻の数えは `crates/areka-runtime/src/talk_lifecycle.rs`・`balloon_visibility_wait.rs` へ移った。
- 変わらないもの: 現れる時刻の列（`state.rs` の `visible`＝`partition_point`）・箱の当たり（`actor_present.rs` の `glyph_cells` → `set_hit_cells`）・見えている字の数の 2 か所（`actor_box.rs` の `refresh_shown_boxes`・`balloon_shown_glyphs`＝呼び手は `crates/areka-runtime/src/balloon_visibility_phase.rs`）。`\_q` は今も字句の名前だけで働きが無く、進める働き（`talk-fast-forward`）も未着手＝口だけ用意する形のまま。
- 触るファイル: `crates/areka-emo-text/src/{state.rs, actor.rs, actor_box.rs（数え方を替えるときだけ）, actor_present.rs, actor_frame_whole.rs, viewbox_diff.rs, viewbox_draw.rs, viewbox_draw_nodes.rs, viewbox_draw_record.rs, lib.rs}`＋透明度の仕組みの新しいファイル（**emo-text にファイルを足す**）・`crates/areka-runtime/src/frame/scale_text.rs`・`crates/areka-runtime/src/{consumer_ledger.rs, consumer_ledger_test_support.rs}`・`crates/areka-parsers/src/balloon/{model.rs, parse.rs}`・`doc/COMPAT_ARCHITECTURE.md` §8。依存のクレートは足さない。`actor_present.rs`（915 行）・`actor.rs`（883 行）は上限に近い＝足す分は新しいファイルへ。
- 規模: 12〜15 タスク（棚卸㉓は 10〜13・門と起こしの分を足した）。分割の案: 切らない。
- 先に要るもの: 働きの前提は無い。`balloon-scroll-fade` と触るファイルが重なり、どちらも emo-text にファイルを足す＝同じウェーブに並べず本 spec が先。`idle-talk-growth` の直しの候補（`viewbox_draw.rs`・`viewbox_draw_record.rs`・`actor_box.rs`）とも重なりうる。
- 優先度の区分: A（開発者指示「フェードインしながら文字を表示するモードが欲しい」）。
- 要件定義のモデル: Fable（描画の木の上で時間で変わる字の透明度をどう持つか＝行の絵を焼き直すか、途中の字を節に分けて節の不透明度で薄れさせるか、の骨組みの分かれ目を先例が決めていない。`balloon-scroll-fade`・`text-reveal-dance` がこの形に乗る）。
- 議題: 箱の当たりの矩形と「見えている字の数」（2 か所）に、薄れている途中の字を入れるか。
- 決めの持ち越し: キー `text_reveal` はバルーン定義ごとの値（`actor.rs` の `ResolvedBalloonText` の側）に載せる＝箱の定義（`balloon.名前`ブレス）にも書ける。バルーンの時間切れはトークの終わりの時刻から数え、最後の字が薄れ切るのはその最大 150ms 後＝数え始めはずらさない、で足りる見込み（要件で一言決める）。
- 見つけた穴・古くなった記述: Current State と Boundary Candidates の「`surface.rs`／`draw.rs` で描く」は古い（描画の木の行の節）。設計メモ `doc/ideas/novel-redesign-2026-11-20/07-timed-values.md` の 9 章の表は、本 spec が dola の `apply_easing`（今は `pub(super)`）を公開すると見込む＝緩急を使うなら `crates/dola/src/runtime/interpolator/mod.rs` に触れ、v0.4.0 の `element-animation-easing` と重なる。線形の薄れなら触らない。
