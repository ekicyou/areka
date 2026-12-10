# Design Document: text-reveal-fade

## Overview

**Purpose**: 1 字ずつの表示で、字が現れる時刻から決めた長さをかけて透明から不透明へ変わる現れ方（フェード）を、ゴーストとバルーンの作者に届ける。既定は今と同じ「いきなり」で、バルーンのキー `text_reveal` か台本の `\![text,reveal,…]` を書いたときだけ効く。

**Users**: バルーンの作者はバルーンの `descript.txt`（または `surfaces.txt` の `balloon.*`ブレス）に 1 行書いて既定を決める。ゴーストの作者は台本の途中で切り替える。読み手は何もしない。

**Impact**: 文字の層（`areka-emo-text`）に「字ごとの現れ方」と「今のフレームでの不透明度」を足す。薄れている途中の字のある行だけ、行の字の受け手（`IDWriteTextRenderer`）で「薄れている途中の字を除いた行の絵」と「薄れている途中の字の絵」に焼き分け、毎フレームは字の絵を不透明度つきで置くだけにする。薄れている途中の字の無い行は今の道のままである。薄れている途中のあいだだけ文字の層のフレームを毎フレーム起こし、終われば待機の門を今と同じく閉じる。

この文書で使う語（`requirements.md` の語に足す分）:

- **今の道**: 行の絵を今のコード（`record_line_with`・`bake_tile`）で 1 枚に焼いて置く道。`U8` は `DrawTextLayout`、`F16` は行の字の受け手で字を描く。
- **行の字の受け手**: `viewbox_draw_glyphs.rs` の自前の `IDWriteTextRenderer`。今は `F16` の行の字を描いている。
- **残りの絵**: 薄れている途中の字のある行の、薄れている途中の字だけを除いた行の絵（ホバーの帯・落ち着いた字・その下線と打ち消し線・その印）。
- **字の絵**: 薄れている途中の字を焼いた絵（その字の字形・その字の下線と打ち消し線・印の字ならその印）。不透明度が同じ（ビットが同じ）字は 1 枚にまとめる（組）。現れる時刻が違う字は別の組になるので、普通は 1 字 1 枚で、同じ時刻にまとめて現れた字（長さ 0 の塊）は 1 行 1 枚になる。寸と位置は残りの絵と同じ。
- **見分けの筆**: 薄れている途中の字の UTF-16 の区間に効果（`SetDrawingEffect`）として差す、その字の色の筆の写し。行の字の受け手と下線を集める受け手は、効果の同一性でその字の組を見分ける。
- **絵の覚え**: 薄れている途中の字のある行について、焼いた残りの絵と字の絵を、行の中身か薄れている途中の字の組が変わるまで持つ入れ物。焼いた絵は書き換えない。
- **起こしの口**: 「時間で変わる見た目が今あるか」を文字の層が 1 か所で答える関数。真のあいだ、文字の相が次の画面の更新を予約する。

### Goals

- 字の不透明度を「今のフレームの時刻・現れる時刻・フェードの長さ」だけの純関数で決め、見える字の数と同じフレームの時刻で使う（1 フレーム遅らせない）。
- 既定（指定なし）の画素・起こす時刻・行の記録の回数を今と 1 つも変えない。
- 色つきの字（絵文字）・選択肢・印・下線を、同じ規則で薄れさせる。
- 薄れている途中の字のインクだけが薄れ、周りの字の画素は 1 つも変わらない。薄れ切った行は今の道の行の絵に戻り、フェードなしで描いた同じ行とバイトで一致する。
- 毎フレームの仕事を「置くだけ」にし、焼くのは行の中身か薄れている途中の字の組が変わったときだけにする（1 フレームの手間が行の中身に依らない）。
- `balloon-scroll-fade`・`text-reveal-dance`・`talk-fast-forward`・`sakura-time-directives`・`text-ruby` が使う形（起こしの口・即座に不透明にする口・フェードさせない口・序数ごとの不透明度の読み口・字の絵）を置く。

### Non-Goals

- 現れる時刻の決め方の変更、字が動く演出、押し出される行のフェード、`\c` やバルーンを閉じるときのフェード。
- 進める働き・`\_q` の区間の働きそのもの、ルビ・縦中横そのもの。
- 緩急の付いた薄れ方（dola の `apply_easing` は公開しない。線形だけ）。
- 行を毎フレーム焼き直す形、行の絵を字の箱で切り分ける形、字ごとの節と節の不透明度（下の「描き方の決め」で採らなかった形）。
- 既定の `U8` の行を行の字の受け手へ移すこと（薄れている途中の字の無い行は今の道のまま）。

## Boundary Commitments

### This Spec Owns

- 現れ方の語彙（`fade`・`fade,ミリ秒`・`none`）の読み取りと検査（バルーンのキー `text_reveal` と台本の `\![text,reveal,…]` で同じ関数）。
- 字ごとの現れ方（台本の指示が足された時点の値）と、台詞ごとの台本の指示、`\_q` 用の「フェードさせない」入切、進める働き用の「不透明の境目」の持ち方。
- 不透明度の純関数と、場所ごとの「薄れている途中の字」の列。
- 行の鍵（`LineKey`）の薄れている途中の字の欄、見分けの筆の差し外し、絵の覚え、残りの絵と字の絵を置く行の記録。
- 行の字の受け手の 2 つの足し: 色つきの字形を的へ直に描く描き方（`U8` 用）と、見分けの筆の走りを別の絵へ振り分ける働き。
- フレームの全体の門の鍵の「薄れている途中の時刻」の欄と、起こしの口（`TextLayerRuntime::wants_next_frame`）。
- `\!` の受け取り手の表の行 `("text", Some("reveal"), TextLayer)` と見本、`doc/COMPAT_ARCHITECTURE.md` §8 の登記。
- `BalloonModel` の生文字列の欄 `text_reveal`（転記だけ）。

### Out of Boundary

- `RevealSchedule` の現れる時刻の式（`chunk_reveal_offsets`・`shift_after`）と `visible` の数え方。読むだけで変えない。
- 箱の当たり・見えている箱の一覧・バルーンを出す判断（`actor_box.rs`・`balloon_visibility_phase.rs`）。コードを変えず、変わらないことをテストで固定する。
- トークの終わりの時刻と時間切れ（`talk_lifecycle.rs`・`balloon_visibility_wait.rs`）。同上。
- 今の道の行の記録（`record_line_with`・`bake_tile` の本体）と、`F16` の行の字の受け手の今の画素。変えない。
- wintf（`crates/wintf`）。節の不透明度・昇格の規則・描く範囲に依らない宣言の判定は今のまま使い、ソースを変えない。束縛（`bindings.rs`）も足さない。
- dola（`apply_easing` を含む）。
- `\_q`・進める働き・`\C` の働き。口だけ置く。
- 行の配置（`layout*.rs`・`canvas.rs`）。`PositionedGlyph` に序数の欄を足さない。

### Allowed Dependencies

- 依存の向き（強制）: `areka-parsers` → `areka-emo-text` → `areka-runtime` → `areka`。逆向きの import は足さない。
- `areka-emo-text` の中: 純粋層（`reveal_fade.rs`・`state_reveal_fade.rs`・`viewbox_fade.rs`）は windows 系のクレートと COM に触れない。COM 層（`viewbox_draw_fade.rs`・`viewbox_draw_glyphs.rs`）は純粋層の型を読む。結線層（`actor_fade.rs`）は純粋層と COM 層の口を呼ぶ。COM 層と純粋層から結線層を import しない。
- wintf は公開の型だけ（`VisualDrawContent`・`DrawRangeIndependent`・`D2D1DeviceContext::draw_bitmap` の不透明度の引数・`TickWaker`）。
- `Cargo.toml`・`Cargo.lock` は変えない。依存のクレートは足さない。

### Revalidation Triggers

- `RevealMode` の語彙や既定の長さ（150ms）を変えるとき: §8 の登記・受け取り手の表の見本・`text-reveal-dance`（同じ `\![text,reveal,…]` に語を足す）。
- 今の道の行の記録（`bake_tile`・行の絵を 1:1 に置く形）や、行の字の受け手（`viewbox_draw_glyphs.rs`）の描き方を変える spec: 残りの絵と字の絵を重ねた画素が今の道と一致する前提と、実 GPU の画素の檻（`tests/reveal_fade_pixels_test.rs`）を確かめ直す。同じウェーブの `idle-talk-growth` が `viewbox_draw.rs`・`viewbox_draw_record.rs` を直すときはここに当たる。
- 今の道の色つきの字形の描き方が変わるとき（OS の更新で `DrawTextLayout` の選ぶ形式が変わる・`D2D1_DRAW_TEXT_OPTIONS` を変える）: 行の字の受け手が同じ形式で描く前提を確かめ直す（画素の檻が赤になる）。
- 行の TextLayout に効果（`SetDrawingEffect`）を差す spec（色・ホバーのほかに足すとき）: 見分けの筆は色とホバーの効果の後に差し、焼いた後に外す順を守る。効果の境で DirectWrite がカーニングを切ることは `MarkShift` で戻している＝足した効果も字の位置を動かすなら、その spec が同じ戻しを通す（`text-reveal-dance`・`text-ruby` はこの約束に乗る）。
- `\C` を働かせて台本の先頭の `ClearAll` を出さなくする spec: 台本ごとに台本の指示を既定へ戻す約束（要件 3.4）を、その spec が `ClearAll` に代わる戻しで守る。
- `talk-fast-forward`: 進めた合図を配り終えた後、文字の相より前に `TextLayerRuntime::finish_fades` を呼ぶ。効くのは呼んだ時点までに届いた字で、その後に置き直しで時刻が動いても不透明度は下がらない。呼んだ後に届いた字は普通にフェードする。
- `sakura-time-directives`: `\_q` の区間の入りと出で `TextLayerState::set_instant_section` を立てて下ろす。区間の外の長さ 0 の塊（瞬間に出る字）は、フェードの対象のまま（まとめて同時に薄れて現れる）。
- `text-ruby`: ルビの字は親文字の序数の不透明度（`RevealSchedule::opacity_of`）を読み、親文字と同じ字の絵に描かれる（ルビの区間に親文字と同じ見分けの筆を差す）。
- `text-reveal-dance`: 字の絵に置き方の変換を足すか、行の字の受け手で字ごとの変換を掛けて描くかは、その spec が決める。この spec の字の絵・見分けの筆・起こしの口はどちらにも使える（字ごとに違う動きにするなら、組の分け方を動きの値にも広げる）。
- wintf の昇格の規則・節の更新の数え方を変える spec: フェードのあいだ行の節が毎フレーム更新される前提を確かめ直す。

## Architecture

### Existing Architecture Analysis

- 字が届くと `TextLayerState::apply_cue` が項目を足し、`RevealSchedule` が字ごとの現れる時刻を積む。字を足す所は `Text`・`Choice`・印の 3 か所で、どれも `extend_chunk` を通る。台本の先頭には必ず `ClearAll` が来て、台詞ごとの状態をそこで戻せる（`\C` は今は字句の名前だけで、どの台本にも `ClearAll` が前置される）。
- 1 フレームは、フレームの全体の門（`actor_frame_whole.rs`）→ 場所ごとの提示（`actor_present.rs`・配置の覚え `FrameMemo`）→ 行の集まりと鍵（`viewbox_diff.rs`）→ 鍵の変わった行だけ記録（`viewbox_draw_record.rs`）→ 行の節の同期（`viewbox_draw_nodes.rs`）と進む。行の節の中身は行の絵（`bake_tile` で焼いた絵を命令の列の中で整数の物理ピクセルへ `NEAREST_NEIGHBOR` で 1:1 に置く）。
- 行の絵の字は、`U8`（既定）では `DrawTextLayout`（`ENABLE_COLOR_FONT`）、`F16` では行の字の受け手（`draw_layout`）が描く。受け手は走りごとに描き、色つきの字形の続きは別の絵へ的を替えて描いてから行の絵へ重ねる（1 回の描きの中で的を替える形が今もある）。
- 行の TextLayout は行ごとに覚えられ、色の効果（装飾の色・ホバーの文字の色）は記録のたびに `line_draw` が差し直す。下線は行に焼かず、効果を焼いた後の TextLayout から受け手で集めて矩形で塗る（区間の効果の筆が線の色になる）。
- 起こしは `areka-runtime` の `run_text_phase` が、提示の後に次に現れる字の時刻へ予約する（`next_reveal`）。
- 配置は項目の順に字を置き、行を閉じた順に出す。見えている字の先頭から数えた序数は、行の字を行の順に並べた列の位置に等しい。
- wintf の節は、中身か `Visual` が変わると持ち主の描画の木を組み直し、差の範囲だけ描き直す。1 秒に 8 回以上更新される節は自分の描画面へ自動で上がる（3 秒静かなら戻る）。タイプライターで字が足される行の節は今も 50ms ごとに更新されている。

### 描き方の決め

設計の段で実 GPU（Intel Arc Graphics）と WARP の読み戻しを 2 回撮った（数と測り方は `research.md` §8.2・§8.10）。骨組みを決めた事実は次のとおり。

1. **色つきの字は筆の α を受けない**。`U8` の `DrawTextLayout` で、効果の筆の α を 0.5 にしても 0 にしても、絵文字の画素の α は 255 のままだった（単色の字は 128 になる）。筆で薄れさせることも、筆を透明にして字を抜くこともできない。
2. **行の字の受け手は今の道と画素が同じ**。色つきの字形を的へ直に描く形の受け手は、`DrawTextLayout` と 19 の行 × 拡大率 2 つ（和文の単色〔埋め込みの絵の字形を含む〕・カーニングのある欧文・斜体・太字・効果の色・打ち消し線・絵文字・ZWJ の続き・下線・縦書き）で、違う画素が 0 だった。色つきの字形を今の道と同じ形式（この機械では塗りの木＝COLRv1）で描いたときに限る。
3. **受け手は字を 1 つだけ別に描ける**。字の区間に別の筆を効果として差すと、受け手の受け口はその境で分かれて届く（1 回の受け口＝1 つの字）。その字の走りだけを別の絵へ描くと、その字のインクの外は 1 画素も変わらない（斜体で隣の箱へ 9〜13 画素はみ出す字でも、隣の字の画素は変わらない）。
4. **焼いた絵を不透明度つきで重ねるのは画素どおり**。「字を除いた行の絵」に「その字だけの絵」を不透明度 1 で重ねると、今の道の行の絵とバイトで一致した（透明な的の上・下線や打ち消し線の途中でない字の見本での測り）。不透明度 α で重ねると、その字のインクは「元 × α」と 1 階調以内で、絵文字もまとめて薄れる。
5. **行の絵を字の箱で切ると、はみ出したインクが隣の字と一緒に薄れる**。1 画素は 1 つの切り分けにしか入らないので、落ち着いた字のインクが、次の字が現れた瞬間に下がる。
6. **色つきの字形は 1 つ焼くのに約 3 ms 掛かる**（今の道でも受け手でも同じ）。行を毎フレーム焼き直すと、絵文字 6 つの行で 1 フレーム約 19 ms になる。単色の 15 字の行は 1 ms 前後。
7. **wintf の毎フレームの仕事は、節を分けても変わらない**（コードの読み）。節の不透明度だけを変えても、節の中身を差し替えても、持ち主の描画の木の組み直し・差・範囲だけの描き直しが 1 回ずつ走る。150ms で消える字ごとの節は、昇格の規則（1 秒に 8 回の更新）と寿命が合わない。

| 形 | 5.1 色つきの字 | 6.4・9.2 周りの字 | 9.1・9.3 跳ね | 11.1 予算 | 採否 |
|---|---|---|---|---|---|
| A 毎フレーム焼き直し＋筆の α | **満たせない**（事実 1） | 満たす | 満たす | 中身に依る（事実 6） | 採らない |
| B 行の絵を使い回して焼き直す | **満たせない** | 満たす | 満たす | A と同じ | 採らない（前の命令の列が指す絵を書き換える危険もある） |
| C 字ごとの節＋節の不透明度 | 字の絵を受け手で焼けば満たす | 同左 | 同左 | 満たす | 採らない（事実 7。短命の節・節の足し消しのたびの全部の根の組み直し・行の節の並びの数え直しを足すが、毎フレームの仕事は減らない） |
| 行の絵の切り分け | 満たす | **満たせない**（事実 5） | 満たす | 満たす | 採らない |
| 受け手で字ごとの層を掛けて毎フレーム焼き直す | 満たす | 満たす | 満たす | **中身に依る**（事実 6） | 採らない |
| **採る形: 受け手で焼き分け、毎フレームは置くだけ** | **満たす**（事実 3・4） | **満たす**（事実 3） | **満たす**（事実 2・4） | **満たす**（毎フレーム焼かない） | 採る |

採る形:

- 薄れている途中の字のある行だけ、行の字の受け手で **残りの絵 1 枚** と **字の絵（不透明度の同じ字の組ごとに 1 枚）** に焼き分ける。焼くのは、行の中身か、その行の薄れている途中の字の組の分け方が変わったフレームだけ。
- 毎フレームは、行の節の命令の列を「残りの絵を不透明度 1 → 字の絵を組の先頭の字の順にそれぞれの不透明度」で置き直すだけ（`draw_bitmap`・1:1・整数の物理ピクセル・`NEAREST_NEIGHBOR`）。字形は描かない。
- 薄れている途中の字の無い行は、鍵の欄が `None` で、今の `record_line_with` をそのまま通る。既定の道と薄れ切った行は今の行の絵そのものである。

根拠（作業の量は根拠にしていない）:

- **不透明度は、字ごとに描き分けた絵に掛けるしかない**（事実 1・5）。要件 5.1 は色つきの字の縮退を許さず、要件 6.4・9.2 は落ち着いた字の画素が動かないことを求める。字ごとに描き分けられるのは受け手だけである（事実 3）。
- **薄れ切った行が今の行の絵に戻って跳ねない**のは、受け手の画素が今の道と同じ（事実 2）で、不透明度 1 の重ねが今の行の絵と同じ（事実 4）だからである。
- **1 フレームの手間を行の中身に依らせない**（要件 11.1）。色つきの字形の焼きは重い（事実 6）ので、焼きは行の中身が変わったときだけにし、時間で変わるのは置くときの不透明度だけにする。
- **時間で変わる見た目の単位は「話している行の節」**。wintf の昇格の規則が上げるのは頻繁に更新され続ける節で、今も字が足される行の節がその単位である（事実 7）。節の不透明度（`Visual::set_opacity`）は行の単位のフェードの口として残り、`balloon-scroll-fade` が行の節に使う。

焼く回数（今と比べて）:

| 出来事 | 今 | この設計 |
|---|---|---|
| 行に字が足された（行の中身が変わった） | 行の絵 1 枚 | 残りの絵 1 枚＋その行の薄れている途中の字の組の数だけ字の絵。1 回の受け手の描きで的を振り分けるので、どの字の字形も描くのは今と同じ 1 回 |
| 字が薄れ切った（中身は同じ・薄れている途中の字の組が減った） | — | 残りの絵 1 枚（残っている組の字の絵は使い回す）。その行に薄れている途中の字が無くなったら、今の道の行の絵 1 枚 |
| 不透明度だけが変わった | 記録しない | 焼かない。命令の列を 1 回記録し直す（置くだけ） |

- 字が足されるのと別の字が薄れ切るのが同じフレームなら、焼くのは 1 回である（間隔と長さが揃っていれば毎回重なる）。
- 字の絵の数は「その行の、薄れている途中の字の不透明度の種類の数」である。間隔 50ms・長さ 150ms なら 1〜3 枚、同じ時刻にまとめて現れた字（長さ 0 の塊）は 1 行 1 枚、長いフェード（長さ ÷ 間隔が大きい）ではその比まで増える。同時に薄れる字の数に上限は置かない（要件 2.8）。持つ量は Performance の節に書く。
- 違う時刻に現れた字の不透明度がたまたま同じビットになったフレームは、組の分け方が変わるので 1 回焼き直す。画素は変わらない。
- 1 フレームに焼く量の上限は今の「字が足されたフレーム」と同じ桁（行 1 つぶんの字形を 1 回）で、字の絵のぶんだけ絵を作る回数が増える。

残る点（受け入れた限界。(a)〜(d) は §8 の登記と画素の檻にも書く）:

- (a) **書記素をまたぐ合字**（`fi`・`ffi` など）は、合字全体が先頭の字の不透明度で現れる。受け口の境は DirectWrite のクラスタに寄り、クラスタは先頭の字の効果で 1 つの走りとして届くため。areka の字は書記素クラスタなので、結合文字と ZWJ の続きは 1 字として正しく薄れる。
- (b) **インクどうしが画素で重なる所**（字間を大きく詰めたとき）は、薄れ切る瞬間に重なった数画素が変わりうる。効果の境で字形の走りが切れるためで、色やホバーの効果が今の道でも同じ切れ目を作っている。重ねの順（字の絵はいつも残りの絵の上）が台本の順と違いうるのも、その画素だけである。測りでは、ふつうの和文・斜体・カーニングのある欧文・絵文字で 0 画素だった。
- (c) **SVG・絵の形の色つきの字形と、塗りの木（COLRv1）の口の無い Windows は測っていない**。受け手は色つきの字形を今の道と同じ形式で描く決まりで、画素の檻は、覆っている書体がその機械に在って画素が違えば赤になる（黙って通さない）。
- (d) **ホバーの帯の上の薄れている字**は、透明へ焼いた字の絵を帯（残りの絵）の上へ重ねる。今の道は帯へ直に字を描くので、丸めが 1 回違う。薄れ切って今の道へ戻る瞬間に、帯の上の字の縁の画素が最大 1 階調変わりうる。ポインターが薄れている途中の選択肢に乗っている間だけ起きる（実 GPU の実測で最大 U8 0.487・F16 0.619 階調。試験 20 が固定する）。
- (e) **色つきの字形を行の字の受け手で描くと、今の道より重い**。受け手は色つきの字形の走りを `TranslateColorGlyphRun` で分け、塗りの木の形なら `DrawPaintGlyphRun` で描く。今の道（`DrawTextLayout` が自分で色つきの字形を描く）に比べて、字形を描く呼び出しが 5〜17% 重い（debug・実 GPU・合成の色空間 `U8` の実測で、温まった色つきの字形を含む行の焼き 1 回につき +60〜150 µs、その字形を初めて描くフレームで +220〜500 µs。拡大率が大きいほど増える。`research.md` §9.2）。重さは DirectWrite と Direct2D の呼び出しの中に在り、受け手の自分の仕事ではない。`DrawGlyphRun` は色つきの字形を描かず、`DrawTextLayout` は走りごとに的を選べないので、薄れている途中の字を分けて焼くかぎり受け手を通すほかなく、この spec の中では除けない。`F16` は今の道も同じ受け手で描くので差は出ない見込み（測っていない）。色つきの字形の絵を使い回す形（1 回描いた字形を絵として置く）は、この重さも今の色つきの字形の重さも減らすが、別の spec の仕事とする。画素は変わらない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Parsers[areka-parsers]
        Model[BalloonModel text_reveal raw]
    end
    subgraph EmoTextPure[areka-emo-text pure layer]
        Mode[reveal_fade RevealMode and opacity]
        Sched[state_reveal_fade GlyphFades]
        Key[viewbox_fade LineKey fade field]
    end
    subgraph EmoTextWiring[areka-emo-text wiring layer]
        Resolve[ResolvedBalloonText reveal]
        ActorFade[actor_fade line fades gate wake]
        Gate[actor_frame_whole PlaceFrame fade]
        Present[actor_present]
    end
    subgraph EmoTextCom[areka-emo-text COM layer]
        Pictures[viewbox_draw_fade FadePictures]
        Renderer[viewbox_draw_glyphs line text renderer]
        Render[viewbox_draw_render line_draw]
        Record[viewbox_draw_record sync_lines]
        Nodes[viewbox_draw_nodes LineNodes]
    end
    subgraph Runtime[areka-runtime]
        Phase[scale_text run_text_phase]
        Ledger[consumer_ledger rows]
    end
    Wintf[wintf draw tree]

    Model --> Resolve
    Mode --> Resolve
    Mode --> Sched
    Sched --> ActorFade
    Resolve --> ActorFade
    ActorFade --> Gate
    ActorFade --> Present
    Present --> Pictures
    Key --> Pictures
    Render --> Pictures
    Pictures --> Renderer
    Pictures --> Record
    Record --> Nodes
    Nodes --> Wintf
    ActorFade --> Phase
    Mode --> Ledger
```

**Architecture Integration**:

- Selected pattern: 今の「純粋な状態 → 鍵 → 鍵の変わった行だけ記録」の流れに、鍵の欄を 1 つずつ足す（門の鍵・行の鍵）。焼き分けは、今 `F16` で使っている行の字の受け手に描き先の振り分けを足して行う。新しい流れは作らない。
- Domain/feature boundaries: 「どの字がどの不透明度か」は純粋層、「行のどの字が薄れている途中か（鍵）」は純粋層（`viewbox_fade.rs`）、「焼き分けて覚え、置く」は COM 層（`viewbox_draw_fade.rs`）、「走りを描き先へ振り分けて描く」は行の字の受け手（`viewbox_draw_glyphs.rs`）、「いつ起こすか」は結線層の 1 関数と `run_text_phase` の 1 分岐。
- Existing patterns preserved: parser は転記だけ・解釈は文字の層（`writing_mode`・`budoux_newline` の先例）／`\!` は汎用のキャリアを名前で選ぶ（`\f` の先例）／配置の覚えの鍵に時間で変わる値を入れない／提示が読む値は門の鍵に足す／区間の見た目は `SetDrawingEffect` で受け手へ渡す（色・ホバーの先例）／焼いた絵は書き換えない。
- New components rationale: 上限に近いファイル（`actor_present.rs` 925 行・`actor.rs` 883 行）に本体を置けないため、層ごとに 1 ファイルずつ足す（5 ファイル）。行の字の受け手は新しいファイルに写さず今のファイル（598 行）に足す（下の「行の字の受け手」）。
- Steering compliance: GPU（D2D）で描く・時刻は丸めない・失敗は `error!`＋`Err`・ログ無しの失敗経路を作らない・外のクレートはそのまま使う。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 字の描き | DirectWrite の `IDWriteTextLayout::Draw`＋自前の受け手（今ある `viewbox_draw_glyphs.rs`） | 薄れている途中の字のある行を残りの絵と字の絵に焼き分ける | 新しい束縛は要らない（受け手が今使っている口だけ） |
| 置き | Direct2D（wintf の `D2D1DeviceContext::draw_bitmap` の不透明度の引数） | 残りの絵と字の絵を 1:1 に置く | 層（`PushLayer`）は使わない |
| 描画の木 | wintf（今の版・ソースは変えない） | 行の節の中身の差し替えと範囲だけの描き直し | `Visual::set_opacity` はこの spec では使わない |
| 時刻 | dola の `TimePoint`・`TimeSpan`・`TimeDelta` | 不透明度の計算 | `apply_easing` は使わない |
| 起こし | wintf の `TickWaker` | 薄れている途中の次の画面の更新の予約 | 今の `next_reveal` の予約と並ぶ |

## File Structure Plan

### Directory Structure

```
crates/areka-emo-text/src/
├── reveal_fade.rs                       # 新: 現れ方の語彙（RevealMode）・引数の読み取り・バルーンのキーの解釈・不透明度の純関数
├── reveal_fade_tests.rs                 # 新: 上のテスト
├── state_reveal_fade.rs                 # 新: 字ごとの現れ方の列（GlyphFades）・台本の指示の腕・フェードさせない入切・不透明の境目・薄れている字の列
├── state_reveal_fade_tests.rs           # 新: 上のテスト（模擬時刻）
├── actor_fade.rs                        # 新: 行ごとの字と不透明度の組・門の鍵の時刻・起こしの口・finish_fades の受け口
├── actor_fade_tests.rs                  # 新: 上のテスト（門・起こし・見えている字の数が変わらないこと）
├── viewbox_fade.rs                      # 新: 行の鍵の薄れている途中の字の欄（不透明度ごとの組）の型と操作・行の中の字の番号から UTF-16 の区間（純粋）
├── viewbox_fade_tests.rs                # 新: 上のテスト
├── viewbox_draw_fade.rs                 # 新: 見分けの筆の差し外し・絵の覚え（FadePictures）・焼き分け・残りの絵と字の絵を置く行の記録。800 行を超えるなら焼き分け（線の継ぎ目を含む）を子のファイル viewbox_draw_fade_bake.rs へ出す
├── viewbox_draw_fade_tests.rs           # 新: 上のテスト（焼く回数・覚えの寿命・見分けの筆の後始末）
└── viewbox_draw_glyphs_split_tests.rs   # 新: 行の字の受け手の足し（的へ直に描く色つきの字形・描き先の振り分け）のテスト
crates/areka-emo-text/tests/
└── reveal_fade_pixels_test.rs           # 新: 実 GPU の画素の檻（要件 5・6.4・9）。1,000 行に近づく前に見本の組ごとの兄弟のファイルへ分ける
crates/areka-parsers/src/balloon/
└── text_reveal_tests.rs                 # 新: キーの転記のテスト
crates/areka-runtime/src/
└── frame_text_fade_wake_tests.rs        # 新: 文字の相の起こしのテスト
```

### Modified Files

- `crates/areka-parsers/src/balloon/model.rs` — 欄 `text_reveal_raw: Option<String>`・`with_text_reveal_raw`・読み口 `text_reveal_raw()`（`vertical_raw` と同じ形。`BalloonModel::new` の引数は変えない）。
- `crates/areka-parsers/src/balloon/parse.rs` — `get_raw(merged, "text_reveal")` を `with_text_reveal_raw` で重ねる 2 行。`mod.rs` にテストの宣言。
- `crates/areka-emo-text/src/lib.rs` — `pub mod reveal_fade;` の宣言。層の検査の 2 つの一覧（`PURE_SOURCES`・`SOURCES_OUTSIDE_THE_PURE_SCAN`）へ新しいソースとテストのファイルを全部載せ（windows 系のクレートと `wintf::com` に触れないファイルは `PURE_SOURCES`、COM 層の `viewbox_draw_fade.rs` とそのテスト・`viewbox_draw_glyphs_split_tests.rs` は `SOURCES_OUTSIDE_THE_PURE_SCAN`）、`PURE_SOURCES` の母数の数（今 94）を載せた数だけ増やす。この一覧と数の行は、ソースファイルを足す spec が必ず直す台帳で（ウェーブ C39 でこの席を持つのはこの spec だけ）、要件 1.4 の「書き換えない」の外に置く。
- `crates/areka-emo-text/src/state.rs` — `RevealSchedule` に欄 `fades`、`extend_chunk` に現れ方の引数、`TextLayerState` に台本の指示と入切の 2 欄、`apply_cue` の `Custom` の腕に `\![text,reveal,…]` の 1 腕、`ClearAll` の腕で 2 欄を戻す、子の宣言（合わせて 20 行ほど）。
- `crates/areka-emo-text/src/actor.rs` — `ResolvedBalloonText` に欄 `reveal: RevealMode`（2 行）。
- `crates/areka-emo-text/src/actor_decoration.rs` — `resolve_with_background` で `RevealMode::resolve(model)` を入れる 1 行。
- `crates/areka-emo-text/src/actor_present.rs` — 子の宣言と、描き手を回す直前の `set_line_fades` の呼び出し（合わせて 5 行以内）。
- `crates/areka-emo-text/src/actor_frame_whole.rs` — `PlaceFrame` に欄 `fade: Option<TimePoint>` と、その 1 行の組み立て・`into_owned` の 1 行。
- `crates/areka-emo-text/src/viewbox.rs` — 子の宣言と再公開。
- `crates/areka-emo-text/src/viewbox_diff.rs` — `LineKey` に欄 `fade: Option<LineFade>`（`LineKey::new` は `None`）。操作は `viewbox_fade.rs` に置く。
- `crates/areka-emo-text/src/viewbox_draw.rs` — 子の宣言、`ViewboxExecutor` に欄 `fade_pictures`・`line_fades`、`request_clear`・`set_compose_mode` で覚えを空にする各 1 行。
- `crates/areka-emo-text/src/viewbox_draw_record.rs` — `sync_lines` に、鍵へ薄れている途中の字の欄を入れる 1 呼び出し・記録の閉包の分岐・同期の後の覚えの片付けの 1 呼び出し。`bake_tile` が中で使う部品（`target_props`・丸の絵の列）を兄弟のファイルから呼べる見え方にする。**`record_line_with` と `bake_tile` の本体は変えない**。
- `crates/areka-emo-text/src/viewbox_draw_render.rs` — `line_draw` で、色とホバーの効果を差した後・下線を集める前に、その行の薄れている途中の字へ見分けの筆を差す 1 呼び出し（本体は `viewbox_draw_fade.rs`。ホバーの文字の筆を渡す）。見分けの筆を差した後の失敗の道で、その行の TextLayout を覚えから捨てる。`LineDraw` に欄 `marks`（薄れている途中の字の無い行は空）。`line_draw` の引数は変えない。合わせて 10 行ほど。
- `crates/areka-emo-text/src/viewbox_draw_glyphs.rs` — 行の字の受け手に、色つきの字形の描き方（的へ直に／絵に取り込む／単色で描く）と、見分けの筆の走りの描き先の振り分け（打ち消し線は塗らずに集めて返す）を足す（今の `draw_layout` の引数と `F16` の画素は変えない）。598 行に 150 行ほど足す見込み。足して 900 行を超えるなら、振り分けを子のファイルへ出す（着地は字の位置の戻し `MarkShift` を足して 941 行。1,000 行の上限の内なので分けていない。次にこのファイルへ足す spec が子のファイルへ出す）。
- `crates/areka-runtime/src/frame/scale_text.rs` — `run_text_phase` に起こしの口を読む 3 行。
- `crates/areka-runtime/src/frame.rs` — `frame_text_fade_wake_tests.rs` の宣言（`frame_receiver_wake_tests.rs` の宣言の隣）。
- `crates/areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs` — 行と見本を 1 つずつ。
- `crates/areka/src/mcp/check_script_judge_tests.rs` — `\![text,reveal,…]` を「知らない命令」と答えないテストを 1 件足す（既存のテストは変えない）。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に 1 行。

`.kiro/steering/structure.md` の `areka-emo-text` の主要ファイルの節へ新しい 5 ファイルを足すのは、完了の段（`/kiro-complete` の文書の同期）で行う。

`actor_box.rs`・`layout*.rs`・`canvas.rs`・`viewbox_draw_nodes.rs`・wintf・dola・`Cargo.toml`・`Cargo.lock`・束縛（`bindings.rs`）は変えない。

`roadmap.md` のウェーブ C39 の一覧（この spec の触るファイル）に無く、この設計で触ることになったファイルは `crates/areka-emo-text/src/actor_decoration.rs`（1 行）・`crates/areka-emo-text/src/viewbox.rs`（子の宣言）・`crates/areka-emo-text/src/viewbox_draw_render.rs`（見分けの筆の 1 呼び出しと `LineDraw` の 1 欄）・`crates/areka-emo-text/src/viewbox_draw_glyphs.rs`（受け手の足し）・`crates/areka-parsers/src/balloon/mod.rs`（テストの宣言）・`crates/areka-runtime/src/frame.rs`（テストの宣言）・`crates/areka/src/mcp/check_script_judge_tests.rs`（テスト 1 件）である。同じウェーブのほかの spec の触るファイルとは重ならない。`idle-talk-growth` へは、emo-text の 4 つ（`actor_decoration.rs`・`viewbox.rs`・`viewbox_draw_render.rs`・`viewbox_draw_glyphs.rs`）も「この spec の着地の後に回す」ファイルに入ることを申し送る。一覧にあって触らないのは `actor_box.rs` と `viewbox_draw_nodes.rs` である。

## System Flows

### 1 フレーム（薄れている途中の字があるとき）

```mermaid
sequenceDiagram
    participant Phase as run_text_phase
    participant Gate as frame whole gate
    participant Present as present_actor
    participant Fade as actor_fade
    participant Exec as ViewboxExecutor
    participant Pics as FadePictures
    participant Rend as line text renderer
    participant Tree as wintf draw tree

    Phase->>Gate: present_frame at frame_now
    Gate->>Fade: gate_time per place
    Fade-->>Gate: Some frame_now while fading
    Gate->>Present: key differs so present
    Present->>Fade: line_fades from state and memo lines
    Fade-->>Present: per line glyph opacities
    Present->>Exec: set_line_fades then render
    Exec->>Exec: collect lines and set key fade
    Exec->>Pics: record fading line
    alt content or fading set changed
        Pics->>Exec: line_draw with marker brushes
        Pics->>Rend: draw once routing runs to pictures
        Rend-->>Pics: rest picture and glyph pictures
    end
    Pics-->>Exec: command list placing pictures with opacities
    Exec->>Tree: replace line node content
    Phase->>Fade: wants_next_frame
    Fade-->>Phase: true while fading
    Phase->>Phase: TickWaker wake
```

- 門の鍵の時刻・行の鍵の薄れている途中の字の欄・置くときの不透明度は、どれも同じ `frame_now` から同じ関数で決まる。見える字の数も同じ `frame_now` で決まるので、字が現れたフレームにその時刻の不透明度で描かれる（要件 4.5）。
- 絵の覚えに「行の中身と薄れている途中の字の組が同じ」行があれば、`line_draw` も受け手も呼ばずに置き直す。不透明度だけが変わるフレームはこの道だけを通る。
- 最後の字が薄れ切ったフレームでは、門の鍵の時刻が `None` に変わるので 1 回提示し、その行は今の道（行の絵 1 枚を全体に置く）で記録し直される。次のフレームから門が閉じ、起こしの口は偽を返す（要件 10.3）。

### 字の一生

```mermaid
stateDiagram-v2
    [*] --> Pending: 字が足される
    Pending --> Fading: 現れる時刻になる かつ 現れ方がフェード
    Pending --> Settled: 現れる時刻になる かつ 現れ方がいきなり
    Fading --> Settled: フェードの長さが経つ
    Fading --> Settled: finish_fades
    Pending --> Settled: finish_fades の後に現れる時刻になる
    Fading --> [*]: 消去
    Settled --> [*]: 消去
    Pending --> [*]: 消去
```

- `Settled` から `Fading` へ戻る矢印は無い。置き直しで現れる時刻が後ろへずれた字は、不透明の境目より前なら 1 のまま（要件 6.4）、境目より後ならずれた時刻から決まる（要件 8.4）。
- 「現れ方」は字が足された時点の台本の指示で決まり、指示が無い字は描く時点のその場所の既定（バルーンのキー）に従う。
- 絵の上では、`Fading` の字は自分の字の絵に、`Settled` の字は残りの絵（その行に `Fading` の字が無ければ今の道の行の絵）に入る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 指定なしは「いきなり」 | RevealMode・ResolvedBalloonText | `RevealMode::default`・`RevealMode::resolve` | — |
| 1.2 | 既定は今と同じ画素 | LineKey の欄・行の記録 | 欄が `None` なら今の `record_line_with` をそのまま通る | — |
| 1.3 | 既定は今と同じ起こし | 門の鍵・起こしの口 | `gate_time` が `None`・`wants_next_frame` が偽 | — |
| 1.4 | 既存のテストを書き換えない | 全部 | 既存の型は欄を足すだけ・既存の関数の引数を変えない | — |
| 2.1 | `text_reveal,fade` は 150ms | RevealMode | `parse_reveal`・`DEFAULT_FADE` | — |
| 2.2 | `text_reveal,fade,150` | RevealMode | `parse_reveal` | — |
| 2.3 | `text_reveal,none` | RevealMode | `parse_reveal` | — |
| 2.4 | `balloon.*`ブレスにも書ける | BalloonModel・ResolvedBalloonText | 箱も同じ `balloon::parse` と `resolve_with_background` を通る | — |
| 2.5 | 定義ごとの値 | ResolvedBalloonText | 欄 `reveal`（場所ごと・描く時点で引く） | — |
| 2.6 | 読めない値は警告して「いきなり」 | RevealMode | `RevealMode::resolve` の `warn!` | — |
| 2.7 | 長さ 0 は「いきなり」と同じ | RevealMode | `parse_reveal` が `Instant` に正規化 | — |
| 2.8 | 上限なし | RevealMode | 長さは `u32` のミリ秒をそのまま `TimeSpan` へ | — |
| 2.9 | 小文字の完全一致 | RevealMode | `parse_reveal` | — |
| 3.1 | `\![text,reveal,fade]` | GlyphFades | `apply_reveal_tag` | — |
| 3.2 | `\![text,reveal,fade,ミリ秒]` | GlyphFades | `apply_reveal_tag` | — |
| 3.3 | `\![text,reveal,none]` | GlyphFades | `apply_reveal_tag` | — |
| 3.4 | 台詞の終わりまで | TextLayerState | `ClearAll` の腕で台本の指示を戻す | — |
| 3.5 | 全スコープ・全場所に効く | TextLayerState | 台本の指示は場所でなく `TextLayerState` に 1 つ | — |
| 3.6 | 足された時点で固定 | GlyphFades | `extend_chunk` が字の列に現れ方を積む | — |
| 3.7 | 引数の誤りは無視して警告 | GlyphFades | `apply_reveal_tag`（空回しの写しでは黙る） | — |
| 3.8 | `check_script` が知らない命令と言わない | 受け取り手の表 | `CANONICAL_ROWS` の行 | — |
| 4.1 | 不透明度は時刻と長さだけから | RevealMode | `fade_opacity` | 字の一生 |
| 4.2 | 現れる時刻より前は描かない | RevealSchedule | `visible`（変えない） | — |
| 4.3 | 経過に比例（線形） | RevealMode | `fade_opacity` | — |
| 4.4 | 長さが経てば不透明 | RevealMode・LineKey | `fade_opacity` が 1・欄が `None` に戻る | 1 フレーム |
| 4.5 | 1 フレーム遅らせない | actor_fade | `line_fades` を `visible` と同じ `frame_now` で呼ぶ | 1 フレーム |
| 4.6 | 複数の字が違う不透明度で同時に | FadePictures | 不透明度ごとの字の絵を、それぞれの不透明度で置く | 1 フレーム |
| 4.7 | 下線・印は字と同じ・ホバーの帯は薄れない | FadePictures・行の字の受け手 | その字の下線・打ち消し線・印は字の絵へ、ホバーの帯は残りの絵へ描く。見分けの筆で割れた線の継ぎ目は画素の境へ丸める | — |
| 4.8 | 模擬時刻で同じ答え | 全部の純粋層 | 時刻は引数だけ | — |
| 5.1 | 普通の字・絵文字・選択肢・印 | GlyphFades・FadePictures | 同じ序数の列・字の絵に不透明度を掛ける（字の種類に依らない） | — |
| 5.2 | 縦書きと横書き | 行の字の受け手 | 受け手は縦書きの向きの変換を今と同じに掛ける | — |
| 5.3 | 普通のバルーンと箱 | ResolvedBalloonText・actor_fade | 場所ごとに同じ道 | — |
| 5.4 | 装飾付きの字 | FadePictures | 見分けの筆は `line_draw` がその字の区間に差したのと同じ色・書体の指定は TextLayout のまま | — |
| 5.5 | ルビは親文字に従える形 | GlyphFades | `RevealSchedule::opacity_of`（序数ごとの読み口） | — |
| 6.1 | 進めたら即座に不透明 | GlyphFades | `finish_fades` | 字の一生 |
| 6.2 | `\_q` の区間はフェードさせない | TextLayerState | `set_instant_section` | — |
| 6.3 | 2 つの形と決定論テスト | TextLayerState・TextLayerRuntime | `finish_fades`・`set_instant_section` | — |
| 6.4 | 不透明になった字を下げない | GlyphFades・FadePictures | 不透明の境目・落ち着いた字は残りの絵に入り、ほかの字の不透明度を受けない | 字の一生 |
| 7.1 | 見えている字に数える | （変えない） | `RevealSchedule::visible` を読む 3 か所はそのまま | — |
| 7.2 | 薄れている選択肢も押せる | （変えない） | 当たりの写しは配置の結果から | — |
| 7.3 | 時間切れの数え始めをずらさない | （変えない） | トークの終わりは台本の再生時間から | — |
| 7.4 | トークの終わりを変えない | （変えない） | `\![text,reveal,…]` は長さ 0 の汎用のキャリア | — |
| 8.1 | `\c` では薄れさせずに消す | FadePictures・GlyphFades | 消去で列と覚えを空にする | 字の一生 |
| 8.2 | 閉じた・隠れた後は起こさない | actor_fade | `gate_time`・`wants_next_frame` が見えない差し込み口を数えない | — |
| 8.3 | 送りの後も続く | FadePictures | 絵は送りを含まない行の範囲に置く（送りは送りの節が動かす） | — |
| 8.4 | 置き直しの後の時刻から | GlyphFades | 不透明度は毎回 `times` から求める | — |
| 8.5 | 前の台詞のために起こさない | GlyphFades | `ClearAll` で列が空 | — |
| 9.1 | 薄れ切った行は全部描いた答えと一致 | 行の記録 | 欄が `None` の行は今の道で記録し直す | 1 フレーム |
| 9.2 | 周りの落ち着いた字が揺れない | FadePictures・行の字の受け手 | 落ち着いた字は残りの絵に入り、字の絵はその字の走りだけを持つ | — |
| 9.3 | 境目で位置・形・色がずれない | 行の字の受け手・FadePictures | 受け手の画素は今の道と同じ・字の絵は同じ TextLayout の同じ位置の走り・線の継ぎ目は画素の境へ丸める（帯の上の字の縁は残る点 (d)） | — |
| 9.4 | 実 GPU の画素のテスト | reveal_fade_pixels_test | — | — |
| 10.1 | 薄れている途中は毎フレーム描く | 門の鍵・LineKey | `PlaceFrame.fade`・`LineKey.fade` の不透明度が毎フレーム変わる | 1 フレーム |
| 10.2 | 毎フレーム起こす | 起こしの口 | `wants_next_frame`→`TickWaker::wake` | 1 フレーム |
| 10.3 | 薄れ切ったら 1 回描いて門を閉じる | 門の鍵 | `PlaceFrame.fade` が `None` に戻る | 1 フレーム |
| 10.4 | 落ち着いた行は描き直さない | LineKey | 欄が `None` の行の鍵は変わらない | — |
| 10.5 | 後の spec が使える口 | 起こしの口 | `wants_next_frame` に条件を足す | — |
| 11.1 | 1 コマの予算 | FadePictures | 毎フレームは置くだけ・焼くのは中身か字の組が変わったときだけ | 1 フレーム |
| 11.2 | 測って `research.md` に残す | 測りのタスク | Performance の節 | — |
| 11.3 | 超えたら直す | 測りのタスク | Performance の節 | — |
| 12.1 | §8 の登記 | doc | `doc/COMPAT_ARCHITECTURE.md` | — |
| 12.2 | 受け取り手の表と見本 | 受け取り手の表 | `CANONICAL_ROWS`・`samples` | — |
| 12.3 | 決定論テスト | Testing Strategy | — | — |
| 12.4 | 較正 | Testing Strategy | — | — |
| 12.5 | 依存を足さない | File Structure Plan | — | — |
| 12.6 | 1,000 行 | File Structure Plan | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| RevealMode（`reveal_fade.rs`） | emo-text 純粋層 | 現れ方の語彙・読み取り・不透明度の関数 | 1.1, 2.1–2.3, 2.6–2.9, 4.1, 4.3, 4.4, 4.8 | dola の時刻 (P0)・BalloonModel (P0) | Service |
| GlyphFades（`state_reveal_fade.rs`） | emo-text 純粋層 | 字ごとの現れ方・台本の指示・口 2 つ・薄れている字の列 | 3.1–3.7, 4.2, 4.6, 5.1, 5.5, 6.1–6.4, 8.1, 8.4, 8.5 | RevealSchedule (P0)・RevealMode (P0) | Service, State |
| 行の鍵の欄（`viewbox_fade.rs`） | emo-text 純粋層 | 行のどの字がどの不透明度かを鍵に持つ・字の番号から UTF-16 の区間 | 4.4, 10.1, 10.4 | LineKey (P0)・PositionedGlyph (P0) | Service |
| actor_fade（`actor_fade.rs`） | emo-text 結線層 | 行ごとの字と不透明度の組・門の時刻・起こしの口 | 1.3, 4.5, 5.3, 6.3, 8.2, 10.1–10.3, 10.5 | GlyphFades (P0)・FrameMemo の行 (P0) | Service |
| FadePictures（`viewbox_draw_fade.rs`） | emo-text COM 層 | 見分けの筆・絵の覚え・焼き分け・置く記録 | 1.2, 4.6, 4.7, 5.1, 5.4, 6.4, 8.1, 8.3, 9.1–9.3, 11.1 | ViewboxExecutor (P0)・行の字の受け手 (P0)・wintf の `draw_bitmap` (P0) | Service, State |
| 行の字の受け手の足し（`viewbox_draw_glyphs.rs`） | emo-text COM 層 | 色つきの字形を的へ直に描く・走りを描き先へ振り分ける | 4.7, 5.1, 5.2, 9.2, 9.3 | DirectWrite・D2D（今ある束縛） (P0) | Service |
| BalloonModel の `text_reveal` | parsers | 生文字列の転記 | 2.1–2.4 | — | State |
| 文字の相の起こし（`scale_text.rs`） | runtime | 起こしの口を読んで次の画面の更新を予約 | 10.2, 10.3 | `wants_next_frame` (P0) | — |
| 受け取り手の表の行 | runtime | `\![text,reveal,…]` の担当を文字の層と登記 | 3.8, 12.2 | `reveal_fade::TEXT_COMMAND` (P1) | — |

### emo-text 純粋層

#### RevealMode（`reveal_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 現れ方の語彙と、バルーンのキー・台本の指示の共通の読み取り、不透明度の純関数 |
| Requirements | 1.1, 2.1, 2.2, 2.3, 2.6, 2.7, 2.8, 2.9, 4.1, 4.3, 4.4, 4.8 |

**Responsibilities & Constraints**

- 語彙は `fade`・`fade,ミリ秒`・`none` の 3 形。名前は小文字の完全一致。ミリ秒は ASCII の数字だけの並びで、`u32` に収まる値（符号・空白・単位・小数は読めない値）。余分な引数があれば読めない値。
- 長さ 0 は `Instant` に正規化する（`Fade` の長さは必ず 0 より大きい）。
- `RevealMode::resolve` は、キーが無ければ記録なしで `Instant`、読めなければ値を含む `warn!` を残して `Instant`（`WrapMode::resolve` と同じ姿勢。parser は転記だけで、読めない値の記録は文字の層が残す）。
- 不透明度は `(frame_now − reveal_at) ÷ length` を `f64` で割って `f32` に落とす。時刻は丸めない。

**Dependencies**

- Inbound: ResolvedBalloonText・GlyphFades・受け取り手の表 — 語彙と関数 (P0)
- Outbound: `areka_parsers::balloon::BalloonModel::text_reveal_raw` — 生文字列 (P0)
- External: dola の `TimePoint`・`TimeSpan` (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// `\![text,…]` の命令の名前と、現れ方の第 1 引数。
pub const TEXT_COMMAND: &str = "text";
pub const REVEAL_ARG: &str = "reveal";
/// 長さを書かない `fade` のフェードの長さ。
pub const DEFAULT_FADE: TimeSpan = TimeSpan::from_millis(150);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealMode {
    #[default]
    Instant,
    /// 長さは 0 より大きい。
    Fade(TimeSpan),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealParseError {
    Missing,
    UnknownName,
    BadLength,
    ExtraArgs,
}

/// 現れ方の名前から後ろの引数（`["fade", "150"]` など）を読む。
pub fn parse_reveal(args: &[&str]) -> Result<RevealMode, RevealParseError>;

impl RevealMode {
    /// バルーンのキー `text_reveal` の生文字列（`fade,150` など）を `,` で分けて読む。
    pub fn resolve(model: &BalloonModel) -> RevealMode;
}

/// `None` はまだ現れていない。`Some(1.0)` は落ち着いた字。`Some(0.0..1.0)` は薄れている途中。
pub fn fade_opacity(frame_now: TimePoint, reveal_at: TimePoint, mode: RevealMode) -> Option<f32>;
```

- Preconditions: なし（どの入力でも答えを返す）。
- Postconditions: `frame_now == reveal_at` かつ `Fade` なら `Some(0.0)`。経過が長さ以上なら `Some(1.0)`。`Instant` は現れる時刻以降いつも `Some(1.0)`。
- Invariants: 同じ入力から同じ `f32` のビット。`frame_now` について減らない。

#### GlyphFades（`state_reveal_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 字ごとの現れ方（台本の指示）と不透明の境目を現れる時刻の列の隣に持ち、薄れている途中の字の列を答える |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 4.2, 4.6, 5.1, 5.5, 6.1, 6.2, 6.3, 6.4, 8.1, 8.4, 8.5 |

**Responsibilities & Constraints**

- `RevealSchedule` の欄として、現れる時刻の列と同じ寿命で持つ（消去で一緒に空になる）。指示の無い台詞では列は空のまま（既定の状態と等しい）。
- 字を足す 3 か所（`Text`・`Choice`・印）は同じ `extend_chunk` を通るので、選択肢と印の字も同じ序数の列に乗る。
- 字に積む値は「台本の指示（あれば）」で、その時点で固定する。指示の無い字は、描く時点でその場所の既定（バルーンのキー）を引く。台詞の途中でバルーンが替わると、指示の無い薄れている途中の字は新しい既定に従う。
- フェードさせない入切が立っている間に足された字は `Instant` を積む。入切の外の長さ 0 の塊（同じ時刻に現れる字）は、ほかの字と同じくフェードする（同時に薄れて現れる）。
- 台本の指示と入切は `TextLayerState` に 1 つ（場所をまたぐ）。`ClearAll` の腕で両方を戻す。
- 不透明の境目は場所ごと。`finish_fades` が全部の場所で「今ある字の数」まで進める。境目より前の字は、現れる時刻を過ぎていればいつも 1。
- 引数の誤りは今の指示を保ち、`warn!`（命令の引数と理由）を残す。空回しの写し（`rehearsal`）では黙る。

**Dependencies**

- Inbound: `apply_cue`（state.rs）・actor_fade (P0)
- Outbound: RevealMode (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface

```rust
impl RevealSchedule {
    /// 薄れている途中の字（序数, 不透明度）を序数の昇順で返す。`default` はその場所の既定。
    pub fn fading(&self, frame_now: TimePoint, default: RevealMode)
        -> impl Iterator<Item = (usize, f32)> + '_;
    /// 薄れている途中の字が 1 つでもあるか。
    pub fn has_fading(&self, frame_now: TimePoint, default: RevealMode) -> bool;
    /// 字 `ordinal` の不透明度（まだ現れていなければ `None`）。ルビなど、親の字に従う描きが読む。
    pub fn opacity_of(&self, ordinal: usize, frame_now: TimePoint, default: RevealMode) -> Option<f32>;
}

impl TextLayerState {
    /// 今までに届いた全部の場所の字を、現れた時点で完全に不透明にする（進める働きの口）。
    pub fn finish_fades(&mut self);
    /// 立っている間に足す字をフェードさせない（`\_q` の区間の口）。`ClearAll` で下りる。
    pub fn set_instant_section(&mut self, on: bool);
}
```

- Preconditions: `fading` の `frame_now` は提示に使うフレームの時刻。
- Postconditions: `fading` が返す不透明度は 1 未満。返す字は `visible(frame_now)` より前の序数だけ。`finish_fades` の後、その時点までに届いた字は `fading` に現れない（その後に置き直しで時刻が動いても現れない）。
- Invariants: 既定が `Instant` で台本の指示が無い場所では、`has_fading` は時刻の列を読まずに偽を返す（要件 1.3 の手間）。

##### State Management

- State model: `GlyphFades { runs: Vec<(usize, Option<RevealMode>)>, opaque_until: usize }`（`runs` は現れ方が変わった序数と値の並び。`None` は場所の既定に従う）。`TextLayerState { reveal_override: Option<RevealMode>, instant_section: bool }`。
- Persistence & consistency: 台詞の中だけの状態。`clear_content` で `GlyphFades` を既定へ戻す。`ClearAll` で `reveal_override` と `instant_section` を戻す。
- Concurrency strategy: UI スレッドだけ（今の `TextLayerState` と同じ）。

**Implementation Notes**

- Integration: `apply_cue` の `Custom` の腕で、印・`\f` より前に名前 `text`・第 1 引数 `reveal` を選ぶ。合わない `\![text,…]` は今と同じく読み飛ばす（後の spec が腕を足せる）。
- Validation: 模擬時刻のテスト（Testing Strategy の 4〜6）。
- Risks: 薄れている字を探す範囲は「見えている字の末尾から、いちばん長いフェードの長さだけ前」まで。時刻の列が減らない並びであることに頼る（`shift_after` は順を保つ）。

#### 行の鍵の欄（`viewbox_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 行のどの字がどの不透明度で薄れているかを行の鍵に持ち、同じ絵を使えるかを答える |
| Requirements | 4.4, 10.1, 10.4 |

**Responsibilities & Constraints**

- 欄は「不透明度と、その不透明度の字の番号の組」の並び。不透明度のビットが同じ字を 1 つの組にし、組は先頭の字の番号の昇順、組の中は番号の昇順に並べる。薄れている途中の字が無い行は `None` で、鍵は今と同じ値になる。
- 毎フレーム変わるのは不透明度だけである。不透明度が変わると鍵が変わり、その行の節の命令の列が記録し直される（要件 10.1）。
- 「同じ絵を使えるか」は、欄の不透明度を除いた鍵（行の中身・装飾・原点・k・下線の寄せ・組の分け方＝どの字がどの組か）が同じか、で決める。
- 行の中の字の番号から行の文字列の UTF-16 の区間を出す（行の文字列は行の字を順につないだもの）。

**Dependencies**

- Inbound: FadePictures・`sync_lines` (P0)
- Outbound: `LineKey`・`PositionedGlyph` (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// 1 行の薄れている途中の字（行の番号と、行の中の字の番号・不透明度）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineGlyphFade {
    pub line: usize,
    pub glyphs: Vec<(usize, f32)>,
}

/// 行の鍵の欄（不透明度のビットと、その不透明度の字の番号の組。組は先頭の字の番号の昇順）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LineFade {
    groups: Vec<(u32, Vec<u32>)>,
}

impl LineKey {
    pub(crate) fn set_fade(&mut self, fade: Option<LineFade>);
    pub(crate) fn fade(&self) -> Option<&LineFade>;
    /// 不透明度を除いて同じ鍵か＝行の中身と組の分け方が同じか（同じ残りの絵と字の絵を使えるか）。
    pub(crate) fn same_pictures(&self, other: &LineKey) -> bool;
    /// 行の中身（薄れている途中の字の欄を除いた鍵）が同じか（字の絵を使い回せるか）。
    pub(crate) fn same_content(&self, other: &LineKey) -> bool;
}

/// 行の中の字 `glyph` の、行の文字列の中の UTF-16 の区間（始まり, 長さ）。
pub(crate) fn glyph_text_range(glyphs: &[PositionedGlyph], glyph: usize) -> (u32, u32);
```

- Postconditions: `LineFade` は空にならない（空なら欄は `None`）。どの字も 1 つの組にだけ入る。同じ不透明度の組は 2 つ無い。
- Invariants: 同じ入力から同じ値。

### emo-text 結線層

#### actor_fade（`actor_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 場所の状態と配置の結果から行ごとの字と不透明度の組を作り、門の鍵の時刻と起こしの口を答える |
| Requirements | 1.3, 4.5, 5.3, 6.3, 8.2, 10.1, 10.2, 10.3, 10.5 |

**Responsibilities & Constraints**

- `line_fades`: `RevealSchedule::fading` の序数を、配置の覚えの行（`FrameMemo` の `lines`）の字の数の累計で（行の番号, 行の中の番号）へ直す。配置は見えている字を項目の順に置き、行を閉じた順に出すので、序数は行の字を行の順に並べた位置に等しい。薄れている途中の字が無ければ確保せずに空を返す。
- `gate_time`: その場所が描き手（`surfaces`）を持ち、差し込み口が見えていて、薄れている途中の字があれば `Some(frame_now)`、それ以外は `None`。描き手を持たない場所（描画範囲の潰れた場所・描画面を作れなかった場所）は、差し込み口が見えていて字が薄れている途中でも提示されないので、数えない。配置の覚えの鍵（`FrameKey`）には入れない（配置を毎フレームやり直さない）。隠れている・閉じた差し込み口の場所は数えない（見えるようになったフレームは、門の鍵の差し込み口の見えの欄が変わるので提示される）。
- `wants_next_frame`: どれかの場所で `gate_time` が `Some` なら真。場所の集まりと判定は `gate_time` と同じ関数から導くので、門の鍵が開く場所と起こす場所が食い違わない。提示されない場所のために起こしが続かないのは、`gate_time` が描き手を持つ場所だけを数えるからである。**時間で変わる見た目を足す後の spec は、この関数に自分の条件を足す**（`run_text_phase` は変えない）。
- 場所の既定は `layout_input` の `ResolvedBalloonText::reveal` から引く。解けていない場所は薄れている字が無いものとして扱う（提示もされない）。

**Dependencies**

- Inbound: `present_actor`・`place_frame`・`run_text_phase` (P0)
- Outbound: GlyphFades・`ViewboxExecutor::set_line_fades`・wintf の `Visual`（差し込み口の見え） (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
pub(super) fn line_fades(
    state: &ActorTextState,
    default: RevealMode,
    frame_now: TimePoint,
    lines: &[PositionedLine],
) -> Vec<LineGlyphFade>;

pub(super) fn gate_time(
    runtime: &TextLayerRuntime,
    place: &PlaceKey,
    slot_visible: Option<bool>,
    frame_now: TimePoint,
) -> Option<TimePoint>;

impl TextLayerRuntime {
    /// 時間で変わる見た目が今あるか（真のあいだ、文字の相が次の画面の更新を予約する）。
    pub fn wants_next_frame(&self, world: &World, frame_now: TimePoint) -> bool;
    /// 今までに届いた字を即座に不透明にする（`TextLayerState::finish_fades` へ渡す）。
    pub fn finish_fades(&mut self);
}
```

- Postconditions: `gate_time` が `Some` を返したフレームの次に `None` を返すフレームでは、門の鍵が変わるので 1 回提示される。
- Invariants: 既定が `Instant` で台本の指示が無いとき、3 つの関数は確保も時刻の列の走査もしない。

**Implementation Notes**

- Integration: `present_actor` は配置の覚えを決めた直後、描き手を回す直前に `render.executor.set_line_fades(line_fades(…))` を呼ぶ（`set_compose_mode` を呼んでいる所の隣）。`place_frame` は `fade: gate_time(…)` を 1 欄足す。
- Validation: 序数と行の対応は、`\_l`・選択肢・印・文節の折り返しを含む台本で、行の字を順に並べた列が届いた字の見えている先頭に等しいことをテストで固定する。
- Risks: 配置が項目の順を変える spec が入ると対応が崩れる。上のテストが赤になる。

### emo-text COM 層

#### FadePictures（`viewbox_draw_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 薄れている途中の字のある行を残りの絵と字の絵に焼き分けて覚え、不透明度つきで置く命令の列を記録する |
| Requirements | 1.2, 4.6, 4.7, 5.1, 5.4, 6.4, 8.1, 8.3, 9.1, 9.2, 9.3, 11.1 |

**Responsibilities & Constraints**

- `apply_fades`: `sync_lines` が集めた行のうち、`set_line_fades` で渡された行の鍵に `LineFade` を入れる（下線の寄せを鍵に入れる今の所の隣）。
- `mark_fading`（`line_draw` から呼ばれる）: その行に薄れている途中の字があれば、色とホバーの効果を差した後・下線を集める前に、字の UTF-16 の区間（`glyph_text_range`）へ見分けの筆を差す。
  - 見分けの筆は「組」と「差す前の効果」の組み合わせごとに 1 本で、同じ組の、差す前の効果が同じ字の区間へ同じ 1 本を差す（組の字の色が全部同じなら組に 1 本）。違う組・違う差す前の効果には別の筆を使う。
  - 色は **`line_draw` がその字の区間に差したのと同じ値**（ホバー中の選択肢の字ならホバーの文字の色、装飾の色があればその色、どちらも無ければ既定の文字の色。合成の色空間への色の直しも同じ関数 `brush_color` を通す）。区間に今差さっている効果を読む口は束縛に無いので、`line_draw` と `apply_color_ranges` と同じ決め方（同じ装飾の表・同じホバーの塗り）から色を引く。食い違いは試験 14 の「見分けの筆の色」が固定する。
  - 差す前の効果（効果なし・ホバーの文字の筆・装飾の色の筆のどれか）を見分けごとに覚える（線の継ぎ目の決まりが使う）。
  - 筆の覚え（`solid_brushes`・`BrushCache`）は通さない（同じ色でも組ごとに別の同一性が要る）。薄れている途中の字の無い行では何もしない（今の `line_draw` と同じ効果の列になる）。
- `record_fade_line`: 鍵に欄のある行の記録。
  1. 絵の覚えに `same_pictures` の行があれば、焼かずに 3 へ（`line_draw` も呼ばない）。
  2. 無ければ `line_draw` で描きの部品を組み、焼き分ける。行の中身が同じ（`same_content`）で、要る組の字の絵が全部覚えに在る（組が減っただけ）なら、字の絵は使い回し、残りの絵だけを焼く。それ以外（行の中身が変わった・覚えに無い組ができた）は全部焼く。焼き終えたら、成否によらず見分けの筆を外す（その区間の効果を外す。色とホバーの効果は次の `line_draw` が今と同じく差し直す）。
  3. 命令の列の中で、今と同じく変換を恒等に戻し、残りの絵を今の行の絵と同じ呼び出し（不透明度 1）で置き、その上に字の絵を組の並びの順（先頭の字の番号の昇順）に、それぞれの不透明度で置く（`draw_bitmap`・行の範囲の整数の物理ピクセルの矩形・`NEAREST_NEIGHBOR`）。不透明度 0 の字の絵は置かない。
- 焼き分け（区切りごと）: 残りの絵と字の絵を、今の行の絵と同じ寸・同じ性質で作って透明に消す。残りの絵にホバーの帯を今と同じに塗る。行の字の受け手を 1 回だけ回し、見分けの筆の字形の走りはその組の字の絵へ、ほかの走りは残りの絵へ描かせる（使い回す字の絵の字の走りは描かせない）。受け手は打ち消し線をその場で塗らずに集めて返す。集めた打ち消し線と下線は、字形の走りの後に、区間の効果が見分けの筆ならその組の字の絵へ、そうでなければ残りの絵へ塗る。印は、その印の字が薄れている途中ならその組の字の絵へ、そうでなければ残りの絵へ今と同じに描く。変換（`scale(k)`＋区切りの左上の整数の平行移動）は `bake_tile` と同じで、描く順は「帯 → 字形 → 打ち消し線 → 下線 → 印」（今の道は打ち消し線を走りごとに字形の直後に塗る。順が変わるのは、別の走りの字形と線が重なる画素だけ＝残る点 (b) の範囲）。
- 線の継ぎ目: 見分けの筆は、下線と打ち消し線を効果の境で割る（線は効果の切れ目ごとに 1 本ずつ届き、端数の位置の矩形を縁を滑らかにして塗る）。割れた片は別々の絵に入るので、継ぎ目が装置の画素の途中にあると、重ねてもその画素が元の 1 本の線に届かない。そこで、**見分けの筆が無ければ 1 本だった所の継ぎ目**（隣り合う 2 片の太さとずれが同じで、見分けの筆を差す前の効果が同じ＝どちらも効果なしか、どちらもホバーの文字の筆か、どちらも同じ色の装飾の筆。色が同じでも、片方が効果なしで片方がホバーの文字の筆、のように差す前の効果が違う所は、今の道でも割れているので数えない）は、行の中の向きの装置の画素の境へ丸めてから塗る。線の外の端と、元から割れている継ぎ目（差す前の効果が違う所）は丸めない（今の道と同じ画素に保つ）。この決まりは、実装の最初の COM のタスクが試験 13 の線の見本を丸めなしで先に撮り、継ぎ目の画素の違いが出たときに入れる。出なければ、この決まりと打ち消し線を集める形は入れない（打ち消し線は今と同じく受け手がその場で塗る）。
- 色つきの字形を色で描くかは `bake_tile` と同じ条件（描画オプションに色つきの字のオプションが立っているか）に従う。立っていなければ、受け手は色つきの字形に分けず、全部を単色の走りとして描く（`Mono`）。
- 字の絵の寸は行の範囲と同じにする（字の箱では切らない）。字のインクが箱の外へ出ても（斜体・絵文字）落とさないためで、行の範囲は今も行のインクのはみ出しを測って決めている。
- 合成の色空間: `U8` は受け手に色つきの字形を的へ直に描かせる（今の `DrawTextLayout` と同じ画素）。`F16` は今の描き方（絵に取り込んでガンマを外す）のまま、描き先の振り分けだけを足す。どちらも同じ焼き分けを通る。
- 覚えの寿命: その行が薄れている途中の字を持つ間だけ。鍵の欄が `None` に戻ったフレーム（その行は今の `record_line_with` で記録し直される）・行が集まりから消えたフレーム・消去（`request_clear`）・合成の色空間の替わり・焼きや記録の失敗で捨てる。**焼いた絵は書き換えない**（前の命令の列が指していても画素は変わらない）。
- 描く範囲に依らない宣言（`DrawRangeIndependent`）は今と同じ判定（印の絵を描かず、絵の形の字形を持たない行）で付ける。命令の列は、焼いた絵を恒等の変換・整数の物理ピクセル・`NEAREST_NEIGHBOR`・`SOURCE_OVER` で 1:1 に置くだけで、不透明度つきの置きも画素ごとの演算なので、どの整数の矩形で切って再生しても同じ画素になる。wintf の判定（宣言・`SOURCE_OVER`・線形の部分が恒等・原点が整数）は節の置き方だけを見て、命令の列の中の不透明度を見ない。範囲だけの描き直しを挟んだ画素は檻（Testing Strategy の 19）で固定する。

**Dependencies**

- Inbound: `sync_lines`（viewbox_draw_record.rs）・`line_draw`（viewbox_draw_render.rs）・`present_actor`（`set_line_fades`） (P0)
- Outbound: `ViewboxExecutor::line_draw`・`row_tiles`・`target_props`・丸の印の絵 (P0)、行の字の受け手（`draw_layout_split`） (P0)、行の鍵の欄 (P0)
- External: wintf の `D2D1DeviceContext::draw_bitmap` (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface

```rust
/// 差す前にその区間に差さっていた効果の見分け（線の継ぎ目の決まりが比べる）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReplacedEffect {
    /// 効果なし（既定の文字の色）。
    None,
    /// ホバーの文字の筆。
    Hover,
    /// 装飾の色の筆（色の 4 成分のビット）。
    Decoration([u32; 4]),
}

/// 見分けの筆 1 本（組の番号・差した筆・差す前の効果）。
pub(super) struct FadeMark {
    /// `LineFade` の組の並びの中の番号。
    pub group: u32,
    pub brush: ID2D1SolidColorBrush,
    pub replaced: ReplacedEffect,
}

impl ViewboxExecutor {
    /// このフレームの行ごとの薄れている途中の字を渡す（空なら今と同じ道）。
    pub(crate) fn set_line_fades(&mut self, fades: Vec<LineGlyphFade>);
    /// 集めた行の鍵に薄れている途中の字の欄を入れる。
    pub(super) fn apply_fades(&mut self, specs: &mut [LineSpec]);
    /// 行 `index` の薄れている途中の字へ見分けの筆を差す（無ければ空を返し、何も差さない）。
    /// 差す前と差した後の字の位置の差（`MarkShift`）も返す。
    pub(super) fn mark_fading(
        &mut self,
        index: usize,
        layout: &IDWriteTextLayout,
        resident: &Resident,
        font: &ResolvedFont,
        styles: &StyleTable,
        mode: WritingMode,
    ) -> Result<(Vec<FadeMark>, MarkShift), TextLayerError>;
    /// 欄のある行を記録する（絵の覚えに当たれば焼かない）。
    pub(super) fn record_fade_line(
        &mut self,
        spec: &LineSpec,
        input: &LineInput,
        pull: Option<((f32, f32), f32)>,
    ) -> Result<RecordedLine, TextLayerError>;
    /// このフレームで欄を持たなかった行の覚えを捨てる。
    pub(super) fn retire_fade_pictures(&mut self, specs: &[LineSpec]);
}
```

- Preconditions: `set_line_fades` は `render_styled_in` の直前に毎フレーム呼ぶ（渡さなかったフレームは空として扱う）。
- Postconditions: 記録から戻ったとき、行の TextLayout に見分けの筆は残っていない。残りの絵に字の絵を全部不透明度 1 で重ねた画素は、インクどうしが画素で重なる所（残る点 (b)）とホバーの帯の上の字の縁（残る点 (d)・1 階調以内）を除いて、今の道の行の絵とバイトで同じ。
- 字の位置の戻し（`MarkShift`）: DirectWrite は効果の違う字の境でカーニングを切るので、見分けの筆を差した行では境より後ろの字が差す前と違う所に来る。`mark_fading` は差す前と差した後の文字の位置（`HitTestTextPosition`）を比べて `MarkShift` を作り、行の字の受け手（`draw_layout_split_at`）は字形の走りの原点と線の端をその差だけ差す前の位置へ戻して描く。どの字も動かなかった行は空で、何も戻さない。
- Invariants: 欄が `None` の行は、この部品の焼きと記録を 1 行も通らない（`mark_fading` は空を返すだけ）。

##### State Management

- State model: `FadePictures { rows: BTreeMap<usize, FadeRow> }`、`FadeRow { key: LineKey, rest: Vec<(PxRect, ID2D1Bitmap1)>, groups: Vec<(Vec<u32>, Vec<ID2D1Bitmap1>)>, range_independent: bool }`（`rest` は区切りごとの残りの絵、`groups` は組の字の番号の並びごとの、区切りと同じ並びの字の絵）。
- Persistence & consistency: `ViewboxExecutor` の欄。描き手（`ActorRender`）を捨てれば一緒に消える（拡大率・装置の替わり）。
- Concurrency strategy: UI スレッドだけ。

**Implementation Notes**

- Integration: `sync_lines` の記録の閉包で、鍵に欄があれば `record_fade_line`、無ければ今の道。同期の後に `retire_fade_pictures`。`DrawStats::line_records` は今と同じく命令の列の記録の回数を数える（薄れている間は毎フレーム増える）。残りの絵と字の絵を焼いた回数は、テストだけの数で観測する。
- Validation: Testing Strategy の 10・13・14・17〜22。線の継ぎ目の見本（試験 13）は、最初の COM のタスクが先に撮る。
- Risks: 同時に覚える絵は、区画と交わる行のうち薄れている途中の字のある行の、残りの絵 1 枚と組の数だけの字の絵（間隔 50ms・長さ 150ms なら 1〜2 行・字の絵 1〜3 枚）。長いフェードでは組の数が増える（持つ量の式と測りは Performance の節）。消去と行の落ち着きで必ず捨てるので、台詞をまたいで残らない（同じウェーブのメモリの調べの席に、台詞の途中の山として映りうるが、伸びは作らない）。

#### 行の字の受け手の足し（`viewbox_draw_glyphs.rs`）

| Field | Detail |
|-------|--------|
| Intent | 今ある行の字の受け手に、色つきの字形を的へ直に描く描き方と、見分けの筆の走りを別の絵へ振り分ける働きを足す |
| Requirements | 4.7, 5.1, 5.2, 9.2, 9.3 |

**Responsibilities & Constraints**

- 置き場は今のファイル（受け手は 1 つのまま）。`F16` の行は今もこの受け手で描いていて、フェードは `U8` でも `F16` でも同じ振り分けに乗る。色つきの字形を今の道と同じ形式で描く選び方（塗りの木の口が在れば塗りの木、無ければ層）も 1 か所に保つ。
- 色つきの字形の描き方を 3 つ持つ。`Art`（今の形）: 続きごとに 8 ビットの絵へ描き、ガンマを外して的へ重ねる（`F16`）。`Direct`（足す形）: 絵を挟まず、効果の筆（前景色の層）と書体の色のまま的へ直に描く（`U8`）。`Direct` の画素は今の `U8` の `DrawTextLayout`（`ENABLE_COLOR_FONT`）とバイトで同じ（`research.md` §8.10 の Q1）。`Mono`（足す形）: 色つきの字形に分けず、全部を単色の走りとして描く（描画オプションに色つきの字のオプションが立っていないとき。今の道の `DrawTextLayout` がそのオプションなしで描くのと同じ画素）。
- 振り分けの描き（`draw_layout_split`）は、打ち消し線をその場で塗らずに、塗る矩形・変換・区間の効果の筆を集めて返す（呼び手が字形の走りの後に、下線と同じ所で塗る）。今の `draw_layout` は打ち消し線をその場で塗るまま変えない。
- 描き先の振り分け: 字形の走りの受け口に届いた効果が見分けの筆（同一性で比べる）なら、対応する組の字の絵へ的を替えて描く。対応が「描かない」ならその走りを描かない。見分けの筆でなければ残りの絵へ描く。的を替える前に、開いている色つきの字形の続きの絵（`Art`）を今の的へ重ねて閉じる。
- 受け口は効果の境で分かれて届く（1 回の受け口＝1 つの字）。境は DirectWrite のクラスタに寄り、書記素をまたぐ合字は先頭の字の効果で全体が届く（残る点 (a)）。
- 今の `draw_layout`（引数・`F16` の画素）は変えない。振り分けの無い `Art` の描きは今のコードの道をそのまま通る。

**Dependencies**

- Inbound: FadePictures (P0)・今の `bake_tile`（`F16`・変えない） (P0)
- External: DirectWrite（`IDWriteTextLayout::Draw`・`TranslateColorGlyphRun`）・D2D（`DrawGlyphRun`・`DrawPaintGlyphRun`・`DrawSvgGlyphRun`・`DrawColorBitmapGlyphRun`・`SetTarget`）。どれも今の受け手が使っている口 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// 色つきの字形の描き方。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ColorPath {
    /// 的へ直に描く（`U8`）。
    Direct,
    /// sRGB の絵に取り込み、ガンマを外して重ねる（`F16`・今の形）。
    Art,
    /// 色つきの字形に分けず、単色の走りとして描く（色つきの字のオプションが無いとき）。
    Mono,
}

/// 振り分けの描きが集めた打ち消し線 1 本（塗る矩形・そのときの変換・塗る筆・区間の効果）。
pub(super) struct StruckLine {
    pub rect: D2D_RECT_F,
    pub transform: Matrix3x2,
    pub brush: ID2D1Brush,
    /// 受け手に届いたままの区間の効果（効果なしは `None`）。筆の同一性から効果の有無を推し量らない
    /// （ホバーの文字の色が既定の文字の色と同じとき、2 つは同じ筆になる）。
    pub effect: Option<IUnknown>,
}

/// 見分けの筆の走りの描き先。
pub(super) enum GlyphTarget<'a> {
    Picture(&'a ID2D1Bitmap1),
    Skip,
}

/// `rest` を的にして描いている最中の `dc` で行の字形を描き、見分けの筆の走りを `marked` の描き先へ振り分ける。
/// 打ち消し線は塗らずに集めて返す。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_layout_split(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    rest: &ID2D1Bitmap1,
    layout: &IDWriteTextLayout,
    origin: Vector2,
    brush: &ID2D1SolidColorBrush,
    world: Matrix3x2,
    color: ColorPath,
    marked: &[(&ID2D1SolidColorBrush, GlyphTarget<'_>)],
) -> Result<Vec<StruckLine>>;
```

- Preconditions: `rest` と `marked` の絵は同じ寸で、呼ぶ前に透明に消してある。`dc` は `BeginDraw` の中。
- Postconditions: 戻ったとき的は `rest`、変換は `world`。`marked` が空のとき、返った打ち消し線を届いた順に塗れば、`color` が `Art` なら今の `draw_layout` と、`Direct` なら `U8` の `DrawTextLayout`（色つきの字のオプションあり）と、`Mono` なら色つきの字のオプションなしの `DrawTextLayout` と、打ち消し線に別の走りの字形が重なる画素を除いて同じ画素。
- Invariants: 失敗は今の受け手と同じく最初の失敗を覚えて `Err` で返す（記録は起きた所が残す）。

**Implementation Notes**

- Integration: `Painter` に「今の的」と「描き方」を持たせ、今 `row` を直に指している所（`to_row`・走りの描き）を今の的へ向ける。振り分けの表は効果の同一性（`IUnknown` の指す先）で引く。
- Validation: Testing Strategy の 12・13。今の `F16` のテスト（`viewbox_draw_glyphs_tests.rs`）は書き換えずに通す。
- Risks: ファイルは 598 行から 750 行ほどになる見込み。色つきの字形の形式の選び方が今の道とずれると画素が違う（残る点 (c)）。画素の檻が赤になる。

### parsers・runtime・文書

- **BalloonModel の `text_reveal`**（2.1–2.4）: `get_raw(merged, "text_reveal")` を `with_text_reveal_raw` で重ねる。値は kv の読みが `,` でつないだ生文字列（`text_reveal,fade,150` は `fade,150`）。検査も既定も持たない。箱の定義は `split_brace` が同じ `balloon::parse` へ渡すので、普通のバルーンと同じに転記される。
- **文字の相の起こし**（10.2, 10.3）: `run_text_phase` は `present_frame` の後、`runtime.wants_next_frame(world, frame_now)` が真なら `TickWaker::new().wake()`。今の `next_reveal` の予約はそのまま残す（薄れている途中でない間の次の字はそこで起きる）。
- **受け取り手の表**（3.8, 12.2）: `CANONICAL_ROWS` に `(areka_emo_text::reveal_fade::TEXT_COMMAND, Some(REVEAL_ARG), TextLayer)`、`samples` に `vec!["reveal", "fade", "150"]`。担当は runtime の 12 の受け口の外なので、一致の檻は「どの受け口にも届かない」側で通る。表に無い `\![text,ほか]` は担当なしのまま。
- **§8 の登記**（12.1）: 項目「字の現れ方（`text_reveal`・`\![text,reveal,…]`）」に次を書く。
  - 値の綴り: `fade`・`fade,ミリ秒`・`none`。小文字の完全一致。ミリ秒は単位を書かない ASCII の数字だけの整数（`u32` に収まる範囲）。余分な引数・読めない値は、キーなら「いきなり」、台本の指示なら無視（どちらも警告の記録を残す）。
  - 既定: 指定なしは「いきなり」。`fade` だけなら 150ms。長さ 0 は「いきなり」と同じ。
  - 持続: キーはバルーンの定義ごと（`balloon.*`ブレスの箱も別々）で、描く時点の定義に従う。台本の指示はその台本の終わりまでで、全スコープに効き、足された字に固定される。
  - 薄れ方: 線形。字（書記素クラスタ）ごと。絵文字・選択肢・印・下線も同じ。ホバーの帯は薄れない。
  - 正典に無い areka 独自の演出である（SSP は知らない命令・知らないキーとして読み飛ばす）。
  - 限界: 書記素をまたぐ合字（`fi`・`ffi`）は合字全体が先頭の字と一緒に現れる。字間を大きく詰めてインクが重なる所は、薄れ切る瞬間に重なった数画素が変わりうる。ホバーの帯の上で薄れている字は、薄れ切る瞬間に縁の画素が最大 1 階調変わりうる。SVG・絵の形の色つきの字形と、塗りの木（COLRv1）の口の無い Windows での画素の一致は確かめていない。

## Data Models

### Domain Model

- **現れ方**（値）: `RevealMode`。`Instant` か `Fade(長さ)`。
- **字の現れ方の決まり方**: 字に積んだ台本の指示（あれば・足された時点で固定）→ 無ければ、その字を描く場所の既定（`ResolvedBalloonText::reveal`・描く時点で引く）。`\_q` 用の入切が立っている間に足した字は `Instant`。
- **不透明度**（導出）: 不透明の境目より前の字は 1。それ以外は `fade_opacity(frame_now, 現れる時刻, 現れ方)`。
- **行の絵の形**（導出）: 薄れている途中の字が無い行は今の行の絵 1 枚。ある行は、残りの絵 1 枚と、不透明度の同じ字の組ごとの字の絵。どちらになるかも、どの字がどの絵に入るかも、状態と時刻だけで決まる（前のフレームに依らない）。
- 不変条件: 現れ方の列の長さは現れる時刻の列の長さを超えない。不透明の境目は 0 以上、字の数以下。どれも消去で 0・空に戻る。

### Data Contracts & Integration

- バルーンのキー: `text_reveal,fade`／`text_reveal,fade,150`／`text_reveal,none`（`descript.txt` と `balloon.*`ブレスで同じ）。
- 台本: `\![text,reveal,fade]`／`\![text,reveal,fade,150]`／`\![text,reveal,none]`。汎用のキャリア（名前 `text`・引数 `["reveal", …]`）で届く。長さ 0 の合図なので、台本の再生時間を変えない。
- 行の字の受け手への渡し: 「どの UTF-16 の区間がどの組の薄れている途中の字か」は、区間の効果（`SetDrawingEffect`）に差した見分けの筆と、筆から描き先（組の字の絵）を引く表で渡す。受け手の受け口（字形の走り・打ち消し線）と下線を集める受け手の受け口は、効果の境で分かれて届く。

## Error Handling

### Error Strategy

- 読めない値は縮退して続ける（落とさない）。記録は必ず残す。
  - バルーンのキー: 文字の層の `warn!`（値を含む）＋「いきなり」。
  - 台本の指示: `warn!`（引数と理由）＋今の現れ方を保つ。空回しの写しでは出さない（本番の適用が出す）。
- 描画の失敗（絵を作れない・受け手が失敗を返す・命令の列を作れない）は今の行の記録と同じ扱い: 起きた所で `error!` を 1 行残して `Err`、覚えた鍵と絵の覚えを捨て、次のフレームで全部の行を記録し直す。見分けの筆は失敗しても外す（外せなければその行の TextLayout を覚えから捨てる）。`run_text_phase` は今と同じく次の画面の更新を予約する。
- `line_draw` が見分けの筆を差した後で失敗したとき（下線を集め損ねた・印の塗りや筆を作れなかった）は、`line_draw` は見分けを返さずに `Err` で戻るので、呼び手は外せない。このときは `line_draw` の中で、その行の TextLayout を覚えから捨てる（`line_store.forget`。下線を集め損ねたときの今の扱いと同じ）。既定だけの行は次の `line_draw` が効果を解除しないので、捨てないと見分けの筆が残る。
- panic する経路は足さない。

### Monitoring

- `debug!`: 台本の指示の適用（スコープ・現れ方）。
- `DrawStats::line_records`（今ある数）で、薄れている間の行の記録の回数と、既定で回数が変わらないことを観測する。

## Testing Strategy

どのテストも模擬時刻を与える（実時間で待たない）。各テストは、規則を 1 つ外すと赤になることを確かめてから緑にする（外す規則を「較正」に書く）。

### 純粋層（`reveal_fade_tests.rs`・`state_reveal_fade_tests.rs`・`viewbox_fade_tests.rs`・`text_reveal_tests.rs`）

1. `fade_opacity`: 現れる時刻で 0・長さの半分で 0.5・長さが経てば 1・現れる前は `None`・`Instant` は現れた時刻から 1（較正: 経過を 1 フレームぶん引くと、現れる時刻のフレームが `None` になり赤）。4.1, 4.3, 4.4, 4.5, 4.8
2. `parse_reveal` の表: `fade`→150ms・`fade,150`・`fade,0`→`Instant`・`none`・`Fade`・`fade,-1`・`fade,+150`・`fade,abc`・`fade,150ms`・`fade,150,x`・空・`fade,4294967296`（較正: 大小文字を無視する比べにすると `Fade` の行が赤）。2.1, 2.2, 2.3, 2.7, 2.8, 2.9
3. `RevealMode::resolve`: キー無しは記録 0 行で `Instant`、読めない値は `warn!` 1 行で `Instant`（`log-capture-kit`）。parsers 側は `text_reveal,fade,150` が生文字列 `fade,150` で転記され、`balloon.*`ブレスの本体でも同じに読めること。普通のバルーンが `fade`・箱が `none` の定義で、同じ台本の字が場所ごとに別の現れ方になること（較正: 読めない値で `warn!` を出さないと記録が 0 行で赤。既定を場所ごとでなく文字の層に 1 つ持つと箱の字もフェードして赤）。1.1, 2.4, 2.5, 2.6
4. 台本の指示: 指示の後に足した字だけがフェード・足した後で指示を変えても前の字は変わらない・別のスコープと箱の場所の字にも効く・`ClearAll` で既定へ戻る・誤った引数は今の指示を保ち `warn!` 1 行・空回しの写しでは 0 行（較正: `ClearAll` で戻すのをやめると次の台詞の字がフェードして赤）。3.1–3.7
5. 薄れている字の列: 間隔 50ms・長さ 150ms で `fading` が 2〜3 字を違う不透明度で返す・選択肢と印の字も同じ列に乗る・長さ 0 の塊の字が同じ不透明度でまとめて返る・置き直し（`apply_origin_notice`）の後はずれた時刻から決まる・`Clear`／`ClearAll` の後は空・指示の無い字は渡した既定に従い、既定を替えると答えが替わる（較正: 不透明度を `visible` と別の時刻で求めると数が合わず赤）。4.2, 4.6, 5.1, 8.1, 8.4, 8.5
6. 口 2 つ: `finish_fades` の後は薄れている字が 0・その後に置き直しで時刻をずらしても 0 のまま・`finish_fades` の後に届いた字はフェードする／`set_instant_section(true)` の間に足した字は現れる時刻から 1・下ろした後の字はフェードする（較正: 不透明の境目を見ないと、置き直しの後に不透明度が下がって赤）。6.1–6.4, 5.5（`opacity_of` が同じ値を返す）
7. 行の鍵の欄: 薄れている途中の字が無ければ `LineKey::new` の鍵と等しい・不透明度だけが違う鍵は等しくないが `same_pictures` は真・不透明度のビットが同じ字は 1 つの組になり、違う字は別の組になる・組の分け方が違えば `same_pictures` は偽で `same_content` は真・`glyph_text_range` がサロゲートの対と ZWJ の続きを 1 字の区間で返す（較正: 不透明度を鍵に入れないと、不透明度だけが違う鍵が等しくなって赤）。4.4, 4.6, 10.1, 10.4

### 結線層（`actor_fade_tests.rs`）

8. 序数と行の対応: `\_l`・選択肢・印・文節の折り返しを含む台本で、`line_fades` の指す字がその序数の字と同じ文字である（較正: 累計を 1 行ずらすと別の字を指して赤）。4.5, 5.1
9. 門: 薄れている間は `unchanged` が偽、薄れ切ったフレームを 1 回提示した次のフレームは真。隠れた差し込み口の場所と、描き手を持たない場所（描画範囲の潰れた場所）は `gate_time` が `None` で、`wants_next_frame` も偽（較正: `PlaceFrame` の欄を外すと、薄れている間に `unchanged` が真になり赤。描き手の有無を見ないと、潰れた場所で `wants_next_frame` が真になり赤）。8.2, 10.1, 10.3
10. 既定の道: キーも指示も無い台本で、行の記録の回数（`DrawStats::line_records`）と配置の作り直しの回数が、字が足されたフレームの数と同じ。残りの絵と字の絵を焼いた回数が 0（較正: 鍵の欄にいつも値を入れると記録の回数が増えて赤）。1.2, 1.3, 10.4
11. 見えている字の数と当たり: 同じ台本・同じ時刻で、フェードありとなしの `visible_glyphs`・箱の見えている字の数・選択肢の当たりの写しが同じ。薄れている途中の選択肢の行が当たりの写しにある（較正: 見えている字を不透明度 1 の字だけで数えると、薄れている途中の時刻で数が合わず赤）。7.1, 7.2

### COM 層（`viewbox_draw_glyphs_split_tests.rs`・`viewbox_draw_fade_tests.rs`・実 GPU）

12. 受け手の `Direct` と `Mono` の画素: `Direct` は `U8` の `DrawTextLayout`（`ENABLE_COLOR_FONT`）とバイトで一致（和文の単色〔12px の埋め込みの絵の字形を含む〕・カーニングのある欧文・斜体・太字・効果の色＋打ち消し線・絵文字・ZWJ の続き・縦書き、拡大率 1.0 と 1.25・端数の原点）。`Mono` は色つきの字のオプションなしの `DrawTextLayout` とバイトで一致（絵文字が単色で出る）。覆う書体が機械に在れば必ず比べ、在って違えば赤（黙って飛ばさない）（較正: 色つきの字形を層〔COLRv0〕の道へ落とすと、絵文字の見本が赤。描画オプションを見ずにいつも色で描くと、`Mono` の見本が赤）。5.1, 5.2, 9.3
13. 受け手の振り分け: 見分けの筆を差した字の走りだけが字の絵に入り、残りの絵にその字のインクが無い。残りの絵に字の絵を不透明度 1 で重ねると、見分けの筆を差さずに描いた絵とバイトで一致。斜体で隣の箱へはみ出す字で、字の絵がはみ出したインクを持つ。字間を詰めてインクを画素で重ねた行では、違ってよいのはインクが重なった画素だけ（残る点 (b) の範囲の固定）。**線の継ぎ目の見本**: 下線の区間の途中の 1 字と、打ち消し線の区間の途中の 1 字に見分けの筆を差し、拡大率 1.25・端数の原点（継ぎ目が装置の画素の途中に来る書体と大きさ）で、残りの絵に字の絵を不透明度 1 で重ねた画素が、見分けの筆を差さずに描いた絵とバイトで一致。`U8`（`Direct`）と `F16`（`Art`）の両方（較正: 見分けの筆の走りを残りの絵にも描くと、残りの絵にその字のインクが在って赤。線の継ぎ目を画素の境へ丸めないと、継ぎ目の画素が違って赤）。4.7, 9.2, 9.3
14. 焼き分けの段取り（焼く回数・組・見分けの筆の色と後始末）:
    - 焼く回数と覚えの寿命: 字が足されたフレームは残りの絵 1 回＋その行の薄れている途中の字の組の数だけ字の絵・不透明度だけが変わったフレームは 0 回・字が薄れ切ったフレームは残りの絵 1 回（字の絵 0 回）・行に薄れている途中の字が無くなったフレームは今の道 1 回で覚えが空・`request_clear` で覚えが空（較正: 絵の覚えを引かずに毎回焼くと、不透明度だけのフレームの回数が 0 でなくなり赤）。
    - 組: 長さ 0 の塊（同じ時刻にまとめて現れた字）の行は字の絵 1 枚で、見分けの筆も 1 本（較正: 同じ不透明度の字をまとめないと、字の絵の数が字の数になって赤）。
    - 見分けの筆の色: 既定の色・装飾の色・ホバーの文字の色の 3 つの行で、残りの絵に字の絵を不透明度 1 で重ねた絵が、見分けの筆を差さずに焼いた絵とバイトで一致（ホバーの行は帯の上の字の縁を 1 階調以内で比べる）（較正: 見分けの筆をいつも既定の色で作ると、装飾の色の行とホバーの行が赤）。
    - 後始末: 記録から戻った行の TextLayout に見分けの筆が残らない（受け手に届く走りの数が、フェードしなかった行と同じ）。見分けの筆を差した後で下線の集めを失敗させても（今ある失敗の仕掛け）、次の記録の走りの数がフェードしなかった行と同じ（較正: 見分けの筆を外すのをやめると走りの数が増えて赤。失敗の道で行の TextLayout を捨てないと、既定だけの行に見分けの筆が残って走りの数が増えて赤）。
    8.1, 5.4, 11.1

### runtime（`frame_text_fade_wake_tests.rs`・`check_script_judge_tests.rs`）

15. 起こし: 薄れている間は `run_text_phase` が次の画面の更新を予約し、薄れ切ったフレームの後は予約しない。既定では今のテスト（`frame_receiver_wake_tests.rs`）と同じ予約だけ。隠れた差し込み口の場所だけが薄れている間は予約しない。台本の指示の有無でトークの終わりの時刻が同じ（較正: 起こしの分岐を外すと、薄れている間の予約が無く赤）。1.3, 7.3, 7.4, 8.2, 10.2, 10.3
16. 受け取り手の表: `\![text,reveal,fade,150]` を文字の層の担当と答え、runtime の 12 の受け口のどれにも届かない（`samples` に足した見本を今の一致の檻が回す）。`check_script` は知らない命令と答えない（`crates/areka/src/mcp/check_script_judge_tests.rs`。較正: 表の行を外すと知らない命令の診断が出て赤）。3.8, 12.2

### 実 GPU の画素（`tests/reveal_fade_pixels_test.rs`・WARP は使わない）

見本の組: 和文の単色・**斜体の和文（インクが隣の箱へはみ出す書体）**・カーニングのある欧文・絵文字・選択肢の下線・印・装飾付きの字（色・太字）・長さ 0 の塊（同じ時刻にまとめて現れる行）。横書きと縦書き、拡大率 1.0 と 1.25、合成の色空間 `U8` と `F16`、普通のバルーンと箱。ファイルは 1,000 行に近づく前に、見本の組ごとの兄弟のファイルへ分ける。覆う書体が機械に在れば必ず比べる（在って違えば赤。黙って飛ばさない）。

17. 薄れ切った行: フェードありで薄れ切った後の面が、`none` で同じ時刻まで進めた面とバイトで一致（較正: 行の鍵の欄が `None` に戻ったフレームで記録し直さないと、最後の不透明度〔1 未満〕の面が残って赤）。5.2, 5.3, 9.1
18. 薄れている途中の周りの字: 1 字が薄れている途中のフレームで、その字のインクの外の画素が `none` の面とバイトで一致する。斜体の和文で、薄れている字のインクが隣の字の箱へ入っていても、隣の字の画素は変わらない。この見本は、前提（薄れている字のインクが隣の字の箱へ 1 画素以上入っている）を試験の中で確かめ、満たさなければ赤にする（ＭＳ ゴシック 24px の斜体ははみ出さないので、書体が替わると空振りするため）。落ち着いた字のインクが次の字の箱へ入っていても、次の字が現れたフレームで下がらない（較正: 行の絵を字の箱で切り分けて置く（字の絵は字の箱の中・残りの絵は薄れている字の箱の外）と、はみ出したインクが落ちて赤（字の絵だけを切ると、落ちる画素は薄れている字のインクの中なので試験 19 が赤）。落ち着いた字のインクを次の字の不透明度で置くと、はみ出したインクが下がって赤）。6.4, 9.2
19. 薄れている途中の字: 薄れている字だけが覆う画素（落ち着いた字のインクも帯も無い画素）が「`none` の面の画素 × 不透明度」と 1 階調以内（位置と形は同じで不透明度だけが違う）。落ち着いたインクと同じ画素を分け合う所は、重ねの式（落ち着いた側の画素の上に、字の側 × 不透明度）と「1 + 不透明度 × 0.5 階調」以内で比べる（式は 8 ビットで読み戻した値から組み、`U8` の字の絵は置く前に 8 ビットへ丸められるので、丸めが 1 回多い）。絵文字・選択肢の下線・印・装飾付きの字・複数の字が違う不透明度のフレームを含む。送りと範囲だけの描き直しを挟んだ後で、同じ状態を新しく付けた区画の最初の合成と比べてバイトで一致（`visual_tree_answer_test.rs` の型）（較正: 薄れている字を残りの絵から除かないと、その字の画素が不透明度 1 のまま残って赤。絵の覚えを行の中身が変わっても使い回すと、字が足された後の面が答えと違って赤）。4.6, 4.7, 5.1, 5.4, 8.3, 9.2, 9.3, 9.4
20. ホバーの帯: 薄れている途中の選択肢にホバーを当てたフレームで、帯の画素（字のインクの無い所）が `none`＋同じホバーの面とバイトで一致。帯の上の薄れている字の画素は、重ねの式（帯の画素の上に、字の側 × 不透明度）と「1 + 不透明度 × 0.5 階調」以内（試験 19 の分け合う画素と同じ理由）で、ホバーの文字の色で描かれている。薄れ切る直前のフレーム（不透明度 149/150）の帯の上の字の画素が、薄れ切った直後のフレームの画素を答えにした重ねの式と 1 階調以内（不透明度の残りの分を式で除いた、丸めの違いだけの差。残る点 (d) の固定）。薄れ切った後は面の全体がバイトで一致（較正: 帯を字の絵の側へ塗ると、帯が薄れて赤）。4.7, 5.4, 9.1, 9.3
21. 既定: 既存の実 GPU の画素のテストを書き換えずに通す。`text_reveal,none` を明示した面と、キー無しの面が、途中のフレームを含めてバイトで一致（較正: キー無しを `fade` として読むと、途中のフレームの面が違って赤）。1.2, 1.4
22. 受け入れた限界（合字）: `fi` の合字を持つ書体（機械に在れば）で、`i` が足された後のフレームの合字の画素が「`none` の面の画素 × 先頭の字 `f` の不透明度」と 1 階調以内（残る点 (a) の固定）（較正: 合字を後ろの字の不透明度で置くと赤）。9.3

## Performance & Scalability

- 目標: 薄れている途中の 1 フレームの文字の層の時間が 1 コマの予算（約 16ms）に収まる（要件 11.1）。
- 毎フレームの仕事: 配置の覚えに当たり、絵の覚えに当たり、行の節の命令の列を記録し直す（残りの絵 1 つ＋組の数だけの字の絵の `draw_bitmap`。間隔 50ms・長さ 150ms なら字の絵 1〜3 つ）。字形は描かない。あとは wintf の範囲だけの描き直し。行の中身（字の数・色つきの字形の数）に依らず、同時に薄れている字の不透明度の種類の数にだけ依る。
- 持つ量: 「区画と交わる行の、薄れている途中の字の組の数 × 行の範囲の画素 × 1 画素のバイト（`U8` 4・`F16` 8）」に残りの絵を足した量。行の範囲 600×30 画素なら字の絵 1 枚が約 72KB（`U8`）で、間隔 50ms・長さ 150ms なら 3 枚ほど。`fade,5000`・間隔 50ms では約 100 字が同時に薄れ、約 7MB（`U8`）・約 14MB（`F16`）になる。同時に薄れる字の数に上限は置かない（要件 2.8）。長いフェードでは、字が足されるたびにその行の組の字の絵を全部焼き直す（1 行 30 字なら 50ms ごとに 30 枚）。
- 焼くフレーム（行の中身か薄れている途中の字の組が変わったとき）: 行 1 つぶんの字形を受け手で 1 回描く。今の「字が足されたフレーム」と同じ桁で、絵を作る回数が字の絵のぶん増える。字が薄れ切っただけのフレームも残りの絵を 1 回焼く（今は焼かない）。
- 設計の段で測った数（`research.md` §8.10・debug・実 GPU・絵を作って 1 行を描き `EndDraw` するまでの CPU 側・50 回の中央値）: 和文 15 字の行で、今の道も受け手も 0.5〜1.3 ms（揺れの中で同じ桁）・字 1 つだけを描く焼き 約 0.5 ms。色つきの字形はどちらの道でも 1 つにつき約 3 ms（絵文字 2 つの行 約 5.5 ms・6 つの行 約 19 ms）。この重さは今のタイプライターの「字が足されたフレーム」が既に払っている。毎フレーム焼き直す形を採らなかった理由である。
- まだ測っていないもの: release の組み立て、GPU が描き終えるまでの時間。wintf の描画の木を通した 1 フレームの時間と、1 回の受け手の描きで的を振り分ける焼き分けの時間は、実装の段の予算の測りで採る（`research.md` §9.2。設計の段の測りは絵ごとに別の描きで撮った）。受け手の中の色つきの字形の時間の内訳（走りを分ける呼び出しと描く呼び出し）は分けて測っていない。
- 測り方（要件 11.2）: `balloon-text-visual-tree` の「行の絵の手間の測り」と同じ（使い捨ての測り・debug・実 GPU・同じ台詞〔色つきの字を含む。行ごとの色つきの字形の数を数と一緒に記録する〕・拡大率 4 つ・横書きと縦書き・フェードありとなしを交互に）。要件 11.1 の条件そのもの（長さ 150ms・間隔 50ms・色つきの字形を含まない行）の見本と、長いフェードの見本（`fade,5000`・間隔 50ms）も足す。長いフェードの見本は採否に使わず、1 フレームの時間と持つ量を `research.md` に残す（困る数が出たときだけ議題にする）。1 フレームの文字の層の時間（`present_frame` と wintf の `PostLayout`・`PreRenderSurface`・`RenderSurface`）を、不透明度だけのフレーム・字が足されたフレーム・字が薄れ切ったフレームに分けて採る。CPU の時間を採否に使うので、測りのタスクの中だけ排他の机を持つ。機械・測り方・数を `research.md` に残す。測りの道具は本線に残さない。測りであり檻ではないので、較正は持たない。
- 判定（要件 11.1・11.3）:
  - 要件 11.1 の条件の見本（長さ 150ms・間隔 50ms・色つきの字形を含まない行）は、不透明度だけのフレームも焼くフレームも 16ms に収める。ここは緩めない。
  - 色つきの字形を含む行は、今の道の「字が足されたフレーム」自体が debug で 16ms を超えうる（設計の段の測りで絵文字 6 つの行が約 19 ms）。この重さはこの spec では直せないので、フェードありの数は、同じ行の「フェードなしの字が足されたフレーム」と並べて読む。字が足されたフレームと字が薄れ切ったフレームは、同じ行・同じ中身のフェードなしの字が足されたフレームとの差を `research.md` に記録する。この差は採否の線にしない（受け手で色つきの字形を描く分の足しが乗る。残る点 (e)）。不透明度だけのフレームは 16ms に収め、`line_draw` も焼きも走らないこと。
- 超えたとき（要件 11.3）: まず不透明度だけのフレームで `line_draw` と受け手が走っていないこと（絵の覚えに当たっていること）を確かめ、次に焼くフレームの絵の数と wintf の描き直しの範囲を見る。上の判定を超えたまま完了にしない。
- 話している間の CPU: 薄れている間は画面の更新ごとに文字の層が動く（待機の門の外）。最後の字が薄れ切れば今と同じく止まる。
- wintf の昇格: 薄れている間、話している行の節は毎フレーム更新されるので、自分の描画面へ自動で上がりうる（今も 50ms ごとの更新で条件を満たしうる）。上がっても画素は変わらない（wintf の約束）。

## 実装の段で測る点と申し送り

設計の議論で決めは全部確定した。残るのは実装の段の測りと、隣のセッションへの申し送りだけである。

1. **線の継ぎ目の見本を先に撮る**（タスクの順の決まり）。実装の最初の COM のタスク（行の字の受け手の振り分け）は、試験 13 の線の継ぎ目の見本（下線と打ち消し線の区間の途中の 1 字・拡大率 1.25・端数の原点）を、丸めなしの形で最初に撮る。継ぎ目の画素の違いが出たら、FadePictures の「線の継ぎ目」の決まり（丸めと、打ち消し線を集めて後で塗る形）を入れる。出なければ、その決まりは入れず（打ち消し線は今と同じく受け手がその場で塗る）、見本は丸めなしで一致することの檻として残す。どちらになったかを `research.md` に残す。
2. **予算の測り**（要件 11.2・11.3）。上の Performance の節の測り方と判定で、測りのタスクの中だけ排他の机を持って採る。判定を超えたら、その場で描き方を直す。
3. **`idle-talk-growth` への申し送り**。この spec が触る emo-text のファイルは、`lib.rs`・`state.rs`・`actor.rs`・`actor_decoration.rs`・`actor_present.rs`・`actor_frame_whole.rs`・`viewbox.rs`・`viewbox_diff.rs`・`viewbox_draw.rs`・`viewbox_draw_record.rs`・`viewbox_draw_render.rs`・`viewbox_draw_glyphs.rs` と、新しい 5 つのソース（`reveal_fade.rs`・`state_reveal_fade.rs`・`actor_fade.rs`・`viewbox_fade.rs`・`viewbox_draw_fade.rs`。`viewbox_draw_fade.rs` を分けたときは子の `viewbox_draw_fade_bake.rs` も）である。相手の当たりがこれらを指したら、相手の brief の取り決めどおり、その直しをこの spec の着地の後に回してもらう。`actor_box.rs`・`viewbox_draw_nodes.rs` は触らない。
4. **受け入れた限界の確かめ直しの時機**。残る点 (c)（SVG・絵の形の色つきの字形、塗りの木の口の無い Windows）は、その書体か機械が手に入ったときに画素の檻（Testing Strategy の 12・17〜19）を回して確かめる。残る点 (d)（帯の上の字の縁の 1 階調）は試験 20 が実測で固定した（1 階調以内）。どちらもこの spec の完了の条件にはしない（試験 20 が 1 階調を超えたら、その場で直す）。
