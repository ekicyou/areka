# Design Document: emo-text-color-glyph-reuse

## Overview

**Purpose**: 色つきの字形（カラー絵文字）を 1 回描いたら GPU の絵として覚え、2 回目からはその絵を置く。見た目は 1 画素も変えない。あわせて、行や矢印を記録するたびに作っていた絵を使い回し（件 1）、読まれない `author_dpi` を消す（件 2）。

**Users**: 絵文字を含む台詞を読む利用者と、メモリの増えを抑えたい開発者が使う。バルーンの作者とゴーストの作者がすることは無い。

**Impact**: 変わるのは `crates/areka-emo-text` の中だけである。色つきの字形を含む `U8` の行は、`DrawTextLayout` から行の字の受け手（`draw_layout_as`）へ移る。行の絵・残りの絵・字の絵・動いている字の絵・続きの絵は、使い終わると控えへ戻る。

この文書は文書だけのウェーブで書いた。組み立ても測りもしていない。Windows でしか分からない事には「仮の答え」と「外れたら直す所」を書き、測ることを着地の順の先頭に置く（「実機で最初に測ること」）。

この文書で足す語（ほかは `requirements.md` の語を使う）:

- **描き手**: `ViewboxExecutor`。文字の場所（普通のバルーン・箱）ごとに 1 つある。
- **絵の置き場**: 字の絵の覚えと絵の控えを持つ入れ物（`PictureStore`）。World に 1 つある。
- **札**: ある絵が使用中であることを示す `Arc<()>`。絵を使う側が写しを持つ。
- **場所の絵**: 文字の場所 1 つの取っ手（`PlacePictures`）。覚えと控えの取っ手と、矢印の絵を持つ。文字の層の本体（`TextLayerRuntime`）が持ち、描き手が作り直されても残る。
- **単位**: 1 枚の字の絵に焼く字形の並び。字形 1 つか、走り 1 本の全部。
- **インクの矩形**: 字形の色の付く画素を囲む、整数の物理ピクセルの矩形。

### Goals

- 覚えにある色つきの字形を、今の道と受け手の道の両方で描き直さない（1.1・1.3・8.10）。
- 使い回さない描きと 1 バイトも違わない（2.1）。一致しない場面は前の手順で描く（2.5）。
- 覚えと控えの量を、出ているバルーン全部の合計で上限の内に保つ（3.1）。
- 温めの後の同じトークで、色つきの字形と矢印のための絵を 1 枚も作らない（5.3）。

### Non-Goals

- 単色の字・字の配置・フェードと動きの決まり・絵文字の色の扱いの変更。CPU で字を描く道。
- wintf の描画面の入れ物と、GPU ドライバ・D2D の中の直し。
- 場所の間での字の絵の共有（設計の話し合いの議題 5）。

## Boundary Commitments

### This Spec Owns

- 字の絵の覚え: 鍵・単位・インクの矩形・置いてよいかの判定・上限・回収。
- 絵の控え: 寸の決まり・貸し出しと返却の時期・上限・回収。
- `U8` の行を `DrawTextLayout` と受け手のどちらで描くかの振り分け。
- 矢印の絵の覚えと、丸の印の絵の寿命。
- `ScaleContract` の形（拡大率だけを持つ）。
- 画素・寿命・上限・回数の檻と、前後の測りの記録。

### Out of Boundary

- 途中の字の分け方（`LineFade`・`plan_pictures`・`share_pictures`）と薄れの台帳の決まり。絵の入れ物の型だけを替える。
- 描画の木の組み直し（wintf の `update_draw_trees`）。順番に頼るが、変えない。
- 行の中の印の絵（`marker_bitmap_for`）。もう 1 枚を覚えて返している。
- `tools/perf` の道具。使うだけで変えない。

### Allowed Dependencies

- 依存の向き: `region` → `viewbox_draw_pictures`（絵の置き場） → `viewbox_draw_glyphs` と子の `reuse` → `viewbox_draw_{record,fade,pose}` → `viewbox_draw_nodes` → `marker_surface` → `actor_*`。右の物だけが左の物を使う。今ある `viewbox_draw_render` → `marker_bitmap`（`marker_surface.rs`）の呼び出しは例外で、変えない。
- 絵の置き場は D2D の型と `bevy_ecs` だけを使い、行・台詞・トークを知らない。
- クレートは足さない。束縛は、M2 の答えしだいで `ID2D1DeviceContext::GetImageWorldBounds`、M5 が外れたときに `IDWriteFontFace5::Equals` を足す。ほかは足さない。
- wintf に頼るのは次の順番だけである: 1 回の tick の中で、`Update`（`present_frame`）→ `PreRenderSurface`（`update_draw_trees`）→ `RenderSurface` と進む。

### Revalidation Triggers

- `RecordedLine`・`FadeRow`・`GlyphBitmaps` の形、または節の中身を替える所が増えたとき（控えへ戻す時期が変わる）。
- `present_frame` を 1 回の tick に 2 回以上呼ぶ形、または `update_draw_trees` より後で呼ぶ形になったとき。
- 命令の列を描画の木のほかに写して持つ所ができたとき。
- 行の絵へ、字より先に塗る物が増えたとき（置いてよいかの判定の入力が変わる）。
- `ScaleContract::new` を使う spec。引数が 1 つになる。

## Architecture

### Existing Architecture Analysis

- 今の道は `record_line_with` → `bake_tile`。`U8` は `DrawTextLayout`、`F16` は `draw_layout`（`ColorPath::Art`）で描く。
- 受け手の道は `record_fade_line` → `bake_fade_tile` → `draw_layout_split_at`。
- どちらの道も、字形の走りは `Painter::glyph_run` を通る（`U8` の今の道だけが通らない）。使い回しはここに 1 か所だけ挟む。
- 命令の列は絵を参照で持つ（公式の資料で確認）。行の絵へ描き込んだ字の絵は、命令の列に残らない。
- `viewbox_draw_glyphs.rs` は 941 行で、残りは 59 行である。使い回しの本体は子のファイルに置く。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    World[World] --> Store[PictureStore]
    Runtime[TextLayerRuntime] --> Place[PlacePictures per place]
    Place --> Layer[LayerPictures]
    Place --> Arrow[ArrowPictures]
    Executor[ViewboxExecutor] --> Layer
    Layer --> Store
    Record[bake_tile] --> Layer
    Fade[bake_fade_tile] --> Layer
    Record --> Painter[Painter]
    Fade --> Painter
    Painter --> Reuse[glyph reuse]
    Reuse --> Layer
    Record --> Nodes[LineNodes]
    Fade --> Nodes
    Nodes --> Holds[LinePictures on node]
    Holds -. hold .-> Store
    Marker[MarkerSurface] --> Arrow
```

- 形: 今の部品の間に、絵の置き場 1 つと、受け手の子 1 つを足す。口（trait）は足さない。
- 字の絵は「描き込んだら終わり」なので札を要らない。命令の列が参照する絵だけが札を持つ。
- 札は `Arc<()>` で、節の部品には札だけを載せる。D2D の物を載せないので、新しい `unsafe impl` は要らない。

### 設計で決めたこと（`research.md` §11 の 13 項目）

| # | 項目 | 決めたこと | 理由 |
|---|---|---|---|
| 1 | 位置の扱い | 仮の答えは端数のビット（位置 1）。整数の部分は捨てる。M1 が外れたら、整数の部分も鍵に入れる（位置 2） | 場所が違っても当たる。違いは鍵を作る関数と焼く関数の中だけ |
| 2 | 覚える単位 | 字形 1 つを先に試す。走りの中でインクが重なったら、走り 1 本の全部を 1 つの単位にする。それも置けなければ前の手順で描く。見えない字形は飛ばし、使い回せない字形は走りをそこで割って前の手順で描く | 縦書きで隣り合う絵文字はインクを少し共有する。走りの単位があれば、走りが変わらない記録し直しで当たる |
| 3 | 一致しない場面の見分け方 | 矩形の判定（判定 1）。同じ的に先に在るインク（帯・単色の字・前の色つきの字形）の矩形と重なったら置かない。行を丸ごとは外さない | CPU だけで決まり、GPU を待たない。帯の外の絵文字は帯のある行でも使い回せる |
| 4 | `U8` で受け手へ移す行 | 色つきの字形を 1 つでも持つ行だけ。行を記録する前の走査（`draws_bitmap_glyphs`）に、字形ごとの問い合わせ `GetGlyphImageFormats` を足して見分ける | `note_face` は顔だけを見る。絵文字の書体の数字だけの行まで移すと、1.7 に反する |
| 5 | `F16` の置き方 | 8 ビットの sRGB の絵で覚え、続きの絵へ置く。ガンマは今と同じく続きの絵ごとに外す | 今と同じ 8 ビットの値から同じ計算に入るので、帯の上でも一致する見込み |
| 6 | 鍵と顔の同一性 | 下の `GlyphKey`。顔は COM の物の番地で見分け、覚えが顔を持ち続ける。M5 が外れたら `IDWriteFontFace5::Equals` で比べる | 持ち続ける間は番地が使い回されない |
| 7 | 返却の仕組み | 札（`Arc<()>`）。置き場が、自分の札だけが残った絵を「空き」と見る。空きにするのは、その場所の次のフレームの始まりだけ | 節の消え方に依らない。前の tick の木の組み直しが済んでいるので、古い列から参照されない |
| 8 | 控えの寸と上限 | 収まる絵のうち面積が最小の物を貸す。作るときは縦横とも 32 の倍数へ切り上げる。上限は使っていない絵の合計 16 MiB と 32 枚。字の絵の覚えは 8 MiB と 256 件 | 行は字が足されるたびに伸びるので、寸の完全一致では当たらない |
| 9 | 持ち主 | 置き場は World に 1 つ。取っ手は文字の層の本体が場所（`PlaceKey`）ごとに持ち、描き手へ写しを渡す。上限と回収は全部の合計で行い、貸すのは同じ場所の絵だけにする | 3.1 は合計の上限を、3.6 は場所ごとの片付けを求める。描き手に持たせると、シェル内バルーンでは台詞の切れ目に描き手ごと捨てられ（`sync_box_bindings` → `unregister_box`）、1.6 と 5.3 に反する |
| 10 | 失敗した回の取り消し | 仮の登録は作らない。場所のフレームが `Err` なら、その場所の覚えと控えを全部捨てる | 失敗は装置の失敗で、まれである。どの絵が描きかけかを追う仕組みより小さい |
| 11 | 丸の印と矢印 | 丸の印は台詞の切れ目で空にしない。64 枚に達したら、次の 1 枚を足す前に空にする。矢印は場所の絵が上と下で 1 枚ずつ持つ | 丸の鍵は中身だけで決まる。矢印は種類が 2 つしかない。シェル内バルーンでは丸の印の覚えだけが描き手と一緒に消えるが、前と同じ枚数で、増えない |
| 12 | テストの口と数え | `PictureStore` に `#[cfg(test)]` の欄（使い回しの入切・壊し方・作った数と貸した数）を持たせる | 1 つの実行体で前後を入れ替えられる。貸した数が「この spec の前の枚数」に等しい |
| 13 | 着地の順 | 測り → 直す前の見え方の檻 → 字の絵の覚え → 矢印と丸の印 → 控え → 件 2 → 時間の測り → メモリの確かめ | 画素の危険と寿命の危険を分けて確かめる。件 2 は独立だが 33 ファイルに触るので、ほかの差分と混ぜない |

**要件 5.7（記録し直しを省く）**: 省ける場面は見つからなかった。候補は次の 3 つで、どれも条件を満たさない。

- 途中の字が落ち着いて今の道へ戻る回: 残りの絵と今の道の行の絵は、インクの重なる画素で違いうる。
- 台詞の切れ目の後の全部の記録し直し: 装飾の表の番号が振り直され、古い鍵と新しい鍵を比べられない。
- 送りだけのフレーム: もう `LineKey` の比べで省いている。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 描画 | Direct2D・DirectWrite（今の束縛） | 字の絵を焼いて置く | 足しうる束縛は `GetImageWorldBounds`（M2）と `IDWriteFontFace5::Equals`（M5 が外れたとき）だけ |
| 実行の土台 | `bevy_ecs`（今の版） | 置き場を NonSend の資源、札を節の部品にする | 使い方の先例は wintf の `insert_non_send` |
| 測り | `tools/perf/talk-rig.ps1 -WithStack` | メモリの確かめ | 変更なし |

## File Structure Plan

### 新しいファイル（どれも `crates/areka-emo-text/src/`）

| ファイル | 責務 | 行数の見込み |
|---|---|---|
| `viewbox_draw_pictures.rs` | 絵の置き場 `PictureStore`・場所ごとの取っ手 `LayerPictures`・札・上限と回収 | 380 |
| `viewbox_draw_glyph_reuse.rs` | `viewbox_draw_glyphs.rs` の子。鍵を作る・インクを測る・置いてよいかを決める・焼く・置く | 380 |
| `viewbox_draw_pictures_tests.rs` | 置き場の檻（貸し出し・返却・上限・使った順・失敗・片付け） | 450 |
| `viewbox_draw_glyph_reuse_tests.rs` | 鍵・単位・インク・判定の檻（M1〜M3・M5 の測りから残す分） | 600 |
| `viewbox_draw_reuse_pixels_tests.rs` | 使い回しの有り無しの画素の檻（実 GPU） | 650 |
| `viewbox_draw_picture_life_tests.rs` | 寿命の檻（3 つの場面と較正） | 500 |
| `actor_picture_count_tests.rs` | 回数の檻（同じトークのくり返し・矢印・描き直しの回数 0） | 450 |

7 つとも COM を触るか COM の物を持つので、`lib.rs` の `SOURCES_OUTSIDE_THE_PURE_SCAN` に載せる。`PURE_SOURCES` の母数 126 は変えない。

### 変えるファイル

| ファイル（今の行数） | 変えること | 増えの見込み |
|---|---|---|
| `viewbox_draw_glyphs.rs`（941） | `Painter` に使い回しの欄、`glyph_run` に使い回しの呼び出し、`to_art` を控えからの借りへ、`close` に置く範囲。本番の呼び手が無くなる `draw_layout` は `#[cfg(test)]` にする | +35〜45（1,000 以下。越えそうなら子のファイルへ移す） |
| `viewbox_draw_underline.rs`（738） | 走査の答えを `RowFaces` にし、字形ごとに色つきかを見る | +30 |
| `viewbox_draw_record.rs`（496） | `bake_tile` の振り分けと、控えからの借り。丸の印の上限 | +30 |
| `viewbox_draw_fade.rs`（749） | `bake_fade_tile` の借り。`FadeRow` の絵を `Picture` にする | +15 |
| `viewbox_draw_pose.rs`（356） | `GlyphBitmaps` の絵を `Picture` にし、`place` が札を返す | +12 |
| `viewbox_draw_nodes.rs`（310） | `RecordedLine` に札の欄。`draw_content` が部品 2 つを返す | +15 |
| `viewbox_draw_render.rs`（756） | `render_styled_in` でフレームの始まり・終わり・失敗を置き場へ知らせる | +10 |
| `viewbox_draw.rs`（430） | `LayerPictures` の欄、`new_shared` の引数（置き場の型に合わせて `pub(crate)` へ狭める）、`request_clear` で丸の印を空にしない | +15 |
| `actor.rs`（888） | 取っ手の型 `PlacePictures` と、場所の絵の表（`place_pictures`）の欄 | +12 |
| `actor_decoration.rs`（360）・`actor_present.rs`（962） | 描き手と印の面を作るとき、場所の絵を渡す。装置の替わりで表を空にする | +10・+8 |
| `actor_forget.rs`（75）・`actor_box.rs`（582） | actor を忘れるときと、箱の定義を入れ替えるとき（`set_box_layout`）に、当たる場所を表から外す | +1・+1 |
| `marker_surface.rs`（428） | `ArrowPictures`（上と下の矢印の絵の覚え）と、それを受け取る口 | +35 |
| `lib.rs`（716） | 一覧に 7 行 | +7 |
| `region.rs`（468）と `ScaleContract::new` の呼び手（33 ファイル・91 か所） | 件 2 | 減る |
| `crates/tool-bindings/src/areka-emo-text.txt`・`bindings.rs` | M2 の答えが `GetImageWorldBounds` のときだけ | +1・生成 |
| `crates/tool-bindings/src/areka-emo-text.font_face4.txt` と、その生成物 | M5 が外れたときだけ | +1・生成 |

`RecordedLine` を組む既存のテスト（`viewbox_draw_rig_tests.rs`・`viewbox_draw_nodes_tests.rs`・`viewbox_draw_nodes_scroll_fade_tests.rs`・`surface_tests.rs`）は、空の札の列を足すだけで、期待する値は変えない。`bitmap_faces` を読む `viewbox_draw_glyphs_split_tests.rs`・`viewbox_draw_pose_tests.rs` の呼び出しも、新しい型に合わせる。`viewbox_draw_underline_tests.rs`（999 行）は `UnderlineRecorder` を欄ごとに組むので、欄を 1 つ足すと 1,000 行ちょうどになる。ほかは足さない。

## 実機で最初に測ること

実装の最初のタスクで、実のハードウェア GPU（WARP を使わない）で測る。結果が仮の答えどおりなら、同じ比べを檻として残す。

| # | 測ること | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|---|
| M1 | 小さな絵へ整数だけずらして焼いた画素が、行の絵に描いた画素と一致するか。`U8`・`F16`、横・縦、k 4 つのそれぞれで、整数の位置を 0〜2,000 画素の間で 20 か所以上、端数を 1/16 刻みと `x.5` の前後（±1/1024）で振る。**違う画素が 1 つも無いときだけ合格**とする | 一致する | `glyph_key` に整数の位置を足し、`bake_unit` を「行の絵と同じ寸の控えの絵に同じ変形で描き、インクの所を切り出す」へ替える。場所が同じ描き直しだけが当たる。合格しても、見本の台詞で位置 1 と位置 2 の当たる回数を数え、差が 1 割に満たなければ位置 2 を選ぶ | 変わらない |
| M2 | インクの矩形を、足りなくも広すぎもなく測れるか。`GetGlyphRunWorldBounds`・命令の列の `GetImageWorldBounds`・読み戻した画素の 3 つを並べる | `GetImageWorldBounds` で測れる | `measure_ink` の中だけを替える。順番は下の「インクの測り方」 | 変わらない |
| M3 | 走りを字形ごとに分けて描いても、インクが重ならなければ一致するか。見本に ❤️・1️⃣・👨‍👩‍👧・国旗・絵文字の書体の「数字＋絵文字」を入れ、それぞれの走りの字形の並びも記録する | 一致する | 色つきだけの走りで外れたら、字形ごとの試しをやめ、走り 1 本の単位だけにする（`place_run` の最初の試しを外す）。混ざった走りだけで外れたら、その並びだけ走り全体を前の手順で描く | 変わらない |
| M4 | 帯の上・重なりで、直に描くのと置くのとが違うか | `U8` の縁で違う | 違わなければ、その場面の判定を外す。要件は満たすので、外さなくてもよい | 変わらない |
| M5 | 台詞をまたいで同じ顔が同じ COM の物で届くか | 届く | 顔の並びを覚えに持ち、`IDWriteFontFace5::Equals` で番号へ直す。束縛 1 つを `areka-emo-text.font_face4.txt` の側に足す | 変わらない |
| M6 | 大きい絵の一部を使っても画素が同じか。閉じた続きの絵を同じ描きの中で消して使い直しても同じか。傾いて動く字（`LINEAR` で置く）の縁でも同じか | 同じ | 前者: 寸の完全一致だけを貸し、上限を広げる。続きの絵: `EndDraw` まで使い直さない。傾いた字: 動いている字の絵だけ寸の完全一致で貸す | 変わらない |
| M7 | 当たった回の内訳（問い合わせ・的の切り替え・置く手間） | 描き直しより小さい | 色つきかの答えを行の覚えに持つ | 変わらない |
| M8 | COLR の層（塗りの木の口を使わない形）でも M1・M3 が成り立つか。SVG・絵の形は書体が無ければ測らない | COLR は成り立つ | 成り立たない形式を `REUSABLE_FORMATS` から外す | 変わらない |
| M9 | `GetGlyphImageFormats` の答えと、`TranslateColorGlyphRun` が色つきと答える字形が同じか | 同じ | 走査の中で `TranslateColorGlyphRun` を呼んで見分ける | 変わらない |
| M10 | `U8` で、絵文字と打ち消し線・効果の色のある行を `ColorPath::Direct` で描いた画素が `DrawTextLayout` と一致するか | 一致する | 一致しない飾りのある行は、`DrawTextLayout` に残して使い回さない（`bake_tile` の振り分けに条件を 1 つ足す） | 変わらない |
| M11 | 同じ字形の鍵が、今の道と受け手の道で最後の桁まで同じになるか（フェードの途中と、落ち着いた後の描き直し） | 同じ | 装置の座標の原点を、2 つの道で同じ順の計算で求める（走りの始めからの送りの和に、`glyph_origin` の戻しを同じ所で足す）。それでも違えば開発者に数を示す（1.3 に効く） | 変わらない |

**先へ進めずに止める条件（1.9）**: 次のどちらかなら、数を開発者に示して判断を求める。

- M2 の 3 つの測り方がどれもインクを正しく囲めず、M3 も外れたとき（並んだ色つきの字形を使い回す道が残らない）。
- 走り 1 本を行の絵と同じ変形・同じ位置で焼いて透明な所へ置いても、使い回さない描きと一致しないとき（どの単位でも使い回せない）。

どちらも、`text-reveal-fade` の記録（横に並ぶ絵文字を同じ寸・同じ変形の別の絵に焼いて重ね、バイトで一致した）から見て起きにくいと推定する。それ以外の組み合わせでは、上の表の直しで設計が成り立つ。

## System Flows

### 色つきの字形の走り 1 本

```mermaid
flowchart TD
    Start[glyph run] --> On{reuse on}
    On -- no --> Old[draw whole run as before]
    On -- yes --> Each[sort glyphs into reusable and blank and other]
    Each --> Any{any reusable}
    Any -- no --> Old
    Any -- yes --> Clear{ink rects clear}
    Clear -- yes --> Put[in order place reusable and draw other as before]
    Clear -- no --> Whole[look up whole run]
    Whole --> Clear2{ink rect clear}
    Clear2 -- yes --> Put
    Clear2 -- no --> Old
    Put --> Note[note ink on target]
    Old --> Note
```

- 「重ならない」は、単位どうし・同じ走りのほかの字形・今の的に先に在るインクのどれとも交わらないことである。ほかの字形の部分の走りも、描き始める前にインクを測って比べに入れる。測れなければ、走り全体を前の手順で描く。`F16` では単色の字を行の絵へ、色つきの字形を続きの絵へ描くので、単色のほかの字形は比べに入れない。
- 走りが右から左（`bidiLevel` が奇数）のときは、字形ごとの試しを飛ばす。
- 走りの字形を 3 つに分ける。**使い回せる字形**は、色つきで `REUSABLE_FORMATS` に在るもの。**見えない字形**は、インクの無いもの（異体字の指定などで入りうる）で、飛ばす。**ほかの字形**は、単色の字や確かめていない形式で、続くものをまとめて部分の走りにし、前の手順で描く。描く順は走りの順のままにする。
- 分けて描いても画素が変わらないことは M3 で確かめる。画素が変わる種類の並びだけは、走り全体を前の手順で描く（2.5）。
- 走りの単位（全部を 1 枚にする形）は、ほかの字形を含まない走りだけで試す。
- 筆が単色でないときは、走り全体を前の手順で描く。
- 絵が無いのに上限で覚えられない単位があるときも、走り全体を前の手順で描く。

### 控えの絵の一生

```mermaid
stateDiagram-v2
    [*] --> Lent: take
    Lent --> Freed: all holds dropped
    Freed --> Idle: next begin_frame of the place
    Idle --> Lent: take
    Freed --> [*]: end_frame over cap
    Idle --> [*]: end_frame over cap
    Lent --> [*]: failure or scale change or place gone
    Idle --> [*]: scale change
```

- `Freed` の絵は貸さない。この tick の描画の木に、その絵を参照する古い命令の列が残っているためである。
- 続きの絵だけは命令の列に参照されないので、`EndDraw` が通ったら `Idle` へ直に戻す。
- `Lent` から消えるのは、置き場が追うのをやめることを指す。絵そのものは、命令の列が参照する間は生きる。二度と貸されないので、書き換わることは無い。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2 | 覚えた絵を置く・無ければその場で描いて覚える | GlyphReuse, PictureStore | `place_run`, `remember` | 走り 1 本 |
| 1.3 | 2 つの道で共有 | GlyphReuse, RowFaces | `Painter::glyph_run` の 1 か所 | 走り 1 本 |
| 1.4 | 色空間・書字方向・場所 | GlyphReuse, LayerPictures | `GlyphKey` | − |
| 1.5 | 違う見た目は別の字形 | GlyphReuse | `glyph_key` | − |
| 1.6 | 台詞をまたぐ | PictureStore, PlacePictures | `place_pictures`。`request_clear` は覚えに触らない | − |
| 1.7 | 単色の字は同じ画素・色の無い行は同じ手順 | RowFaces, RecordPaths | `row_faces` | − |
| 1.8, 1.9 | 最初に測る・止める条件 | 測りの節 | M1〜M3 | − |
| 2.1〜2.5 | バイトの一致と前の手順への戻り | GlyphReuse | `clear_of`, `REUSABLE_FORMATS` | 走り 1 本 |
| 2.6, 2.8 | 画素の檻・書体が無ければ失敗 | Pixel cage | `require_font` | − |
| 2.7 | 既存の檻が緑 | RecordPaths | 期待値と除く画素を変えない | − |
| 3.1〜3.4 | 合計の上限・使った順・大きすぎる絵 | PictureStore | `remember`, `end_frame` | 控えの一生 |
| 3.5 | 色空間・拡大率の替わり | GlyphReuse, PictureStore | `GlyphKey`, `begin_frame` の拡大率と色空間の比べ | 控えの一生 |
| 3.6 | 装置・場所の片付け | PlacePictures, LayerPictures | 表から外す 3 か所, `Drop` | 控えの一生 |
| 3.7 | 失敗した回 | LayerPictures | `fail` | 控えの一生 |
| 3.8 | 上限の檻 | Store cage | − | − |
| 4.1〜4.5 | 参照中は書かない・返す時期 | PictureStore, NodeHolds | `begin_frame`, `LinePictures` | 控えの一生 |
| 4.6 | 前の中身を残さない | RecordPaths | 借りた後の `Clear` | − |
| 4.7 | 寿命の檻 | Life cage | `Fault::LendHeld` | − |
| 4.8 | 上限で手放しても変わらない | GlyphReuse | 字の絵は描き込むだけ | − |
| 5.1 | 控えを使う | PictureStore | `take` | 控えの一生 |
| 5.2 | 矢印の絵 | ArrowPictures, PlacePictures | `MarkerSurface::draw` | − |
| 5.3, 5.4, 5.5 | 温めの後の回数 | Count cage | `made`, `lent`, `Fault::MakeOne` | − |
| 5.6 | 1 フレームも遅らせない | GlyphReuse | その場で焼いて置く | 走り 1 本 |
| 5.7 | 省ける記録し直し | 設計で決めたこと | 該当なし | − |
| 6.1〜6.8 | メモリの確かめ | Memory check | `talk-rig.ps1 -WithStack` | − |
| 7.1〜7.5 | `author_dpi` を消す | ScaleContract | `ScaleContract::new` | − |
| 8.1〜8.9 | 前後の時間 | Timing check | `set_reuse_for_test` | − |
| 8.10 | 描き直しの回数 0 | Count cage | `glyphs_drawn` | − |
| 9.1, 9.2 | 時刻とフレームの起こしを変えない | PictureStore | 起こしの口を持たない | − |
| 9.3 | GPU で描く | GlyphReuse | D2D の呼び出しだけ | − |
| 9.4 | クレート・行数 | File Structure Plan | − | − |
| 9.5 | 直す前の見え方の檻 | Pixel cage | 着地の順の 2 | − |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| PictureStore・LayerPictures | 置き場 | 覚えと控えを持ち、上限と返却を守る | 1.6, 3.1〜3.7, 4.1〜4.5, 5.1 | D2D（P0） | Service, State |
| PlacePictures | 文字の層の本体 | 描き手が作り直されても、場所の覚え・控え・矢印を残す | 1.4, 1.6, 3.5, 3.6, 5.2, 5.3 | LayerPictures・ArrowPictures（P0） | State |
| GlyphReuse | 受け手の子 | 色つきの走りを、覚えた絵で描けるか決めて描く | 1.1〜1.5, 2.1〜2.5, 4.8, 5.6, 9.3 | LayerPictures（P0） | Service |
| RowFaces | 走査 | 行に色つきの字形が在るかを答える | 1.3, 1.7 | `IDWriteFontFace4`（P0） | Service |
| RecordPaths | 行の記録 | 控えから借り、描き方を振り分ける | 1.7, 2.7, 4.6 | GlyphReuse・LayerPictures（P0） | − |
| NodeHolds | 節 | 命令の列と札を一緒に替える | 4.1〜4.5 | PictureStore（P0） | State |
| ArrowPictures | 印の面 | 矢印の絵を覚える | 5.2, 5.3 | `marker_bitmap`（P0） | State |
| ScaleContract | 純粋層 | 拡大率だけを持つ | 7.1〜7.5 | なし | Service |

### 置き場の層

#### PictureStore・LayerPictures（`viewbox_draw_pictures.rs`）

**Responsibilities & Constraints**

- `PictureStore` は World の NonSend の資源（`Rc<RefCell<PictureStore>>`）で、最初に描き手を作るときに入れる。ゴーストの席は World を分け合うので、合計の上限はプロセスのバルーン全部に掛かる。
- `LayerPictures` は場所ごとに 1 つの取っ手である。`TextLayerRuntime` の `place_pictures: HashMap<PlaceKey, PlacePictures>` が持ち、描き手は `Rc` の写しを持つ。無ければ、描き手を作るときに入れる。
- 取っ手の型は `actor.rs` に置く（絵の置き場は矢印を知らない）: `struct PlacePictures { layer: Rc<LayerPictures>, arrows: Rc<ArrowPictures> }`。
- 場所の絵を表から外すのは次の 3 つだけである: 装置の替わり（`drop_renders_after_device_change` で全部）・actor を忘れるとき（`forget_actor`）・箱の定義の入れ替え（`set_box_layout` で箱の場所の全部）。台詞の切れ目・箱を隠す・サーフェスの切り替え・拡大率の替わりでは外さない。
- 借り・覚え・片付けは、自分の `LayerId` の物だけを相手にする。上限の回収だけが、場所をまたいで古い物から手放す。
- スレッド: 置き場・描き手・節は UI スレッドだけが触る。D2D の工場は `MULTI_THREADED` だが、直列化に頼る使い方は足さない。COM の物を別のアパートメントへ渡さない。
- 同じ `ID2D1Device` の装置の文脈（DC）どうしは絵を分け合えるが、描き先としては 1 つの描き手の DC だけが使う。記録した命令の列を wintf の DC が再生するのは今と同じである。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
pub(crate) type SharedPictures = Rc<RefCell<PictureStore>>;

/// World の置き場（無ければ入れる）。
pub(crate) fn pictures_in(world: &mut World) -> SharedPictures;

/// 札。節の部品に載せるので `Send + Sync`（中身は `Arc<()>` だけ）。
#[derive(Clone)]
pub(crate) struct PictureHold(Arc<()>);

/// 借りた絵。`bitmap` は頼んだ寸以上で、中身は不定。
#[derive(Clone)]
pub(crate) struct Picture {
    pub bitmap: ID2D1Bitmap1,
    pub hold: PictureHold,
}

/// 絵を使う所（数えの種類）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PictureUse { Row, Rest, Group, Moving, Art }

pub(crate) struct LayerPictures { /* store: SharedPictures, layer: LayerId */ }

impl LayerPictures {
    pub fn new(store: &SharedPictures) -> LayerPictures;
    /// この場所の `Freed` の絵を `Idle` にする。拡大率か合成の色空間が前の回と違えば、
    /// 控えを全部捨てる（字の絵の覚えは鍵で分かれるので残し、上限で回収する）。
    pub fn begin_frame(&self, scale: f32, compose: ComposeMode);
    /// 使っていない絵を、上限に収まるまで古い順に手放す。
    pub fn end_frame(&self);
    /// この場所の覚えと控えを全部捨てる。
    pub fn fail(&self);
    pub fn take(
        &self,
        dc: &ID2D1DeviceContext,
        size: (u32, u32),
        format: DXGI_FORMAT,
        of: PictureUse,
    ) -> windows_core::Result<Picture>;
    /// 札の残っていない続きの絵を `Idle` に戻す（`EndDraw` が通った後だけ呼ぶ）。
    pub fn finish_art(&self);
    pub fn glyph(&self, key: &GlyphKey) -> Option<GlyphFound>;
    /// 覚える。1 件で上限を越えるなら絵を捨て、インクだけを覚えて `false`。
    pub fn remember(&self, key: GlyphKey, entry: GlyphEntry) -> bool;
}

impl Drop for LayerPictures { /* 自分の LayerId の物を全部手放す */ }

```

- Preconditions: `take` は `begin_frame` の後に呼ぶ（呼ばなくても正しいが、控えに当たらない）。
- Errors: `take` は記録を残さずに返す。`error!` は呼び手の `device_err` が 1 行だけ残す（3.7）。
- Postconditions: `take` の絵は、ほかの誰の札も付いていない。呼び手は描く前に全面を `Clear` する（4.6）。
- Invariants: 札が置き場のほかに 1 つでも在る絵は貸さない（4.1）。`end_frame` の後、使っていない絵は 16 MiB・32 枚以下、字の絵の覚えは 8 MiB・256 件以下である（3.1）。

##### State Management

```rust
struct RowPicture { bitmap: ID2D1Bitmap1, hold: Arc<()>, layer: LayerId, format: DXGI_FORMAT,
                    size: (u32, u32), bytes: u64, of: PictureUse, idle: bool, used: u64 }

pub(crate) struct GlyphEntry {
    /// 鍵の番地を使い回させないために持つ。
    face: IDWriteFontFace,
    kind: GlyphKind,
    used: u64,
}

pub(crate) enum GlyphKind {
    /// 使い回せる。`ink` は整数の位置からの矩形。`bitmap` が無いのは、大きすぎて覚えなかったもの。
    Color { ink: PxRect, bitmap: Option<ID2D1Bitmap1> },
    /// インクが無い（飛ばす）。
    Blank,
    /// 前の手順で描く。
    Other,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct GlyphKey {
    layer: LayerId,
    face: usize,
    glyphs: Box<[u16]>,
    advances: Box<[u32]>,          // f32 のビット（単位が字形 1 つなら空）
    offsets: Box<[(u32, u32)]>,
    em: u32, sideways: bool, bidi: u32, measuring: i32,
    linear: [u32; 4],              // 変換の回転と拡大（拡大率・縦書きの向き）
    fraction: (u32, u32),          // 装置の座標の原点の端数
    brush: [u32; 4],               // 焼くときの筆の色
    art: bool,                     // F16 か
    paint_tree: bool,
}
```

- `RowPicture` の空きは `Arc::strong_count(&hold) == 1` で見る。数は UI スレッドの上だけで変わる。
- 使った順は、借りと当たりのたびに進む 1 つの `u64` の数で比べる。
- 太字と斜体は、DirectWrite が顔の物に持たせるので `face` に入る。
- 控えを貸す条件は、同じ場所・同じ形式・縦横とも収まること。その中で面積が最小の物を選ぶ。新しく作る寸は、32 の倍数へ切り上げてから装置の上限で切る。
- 見えない字形・使い回せない字形・上限より大きい字形も、種類とインクだけを覚える。次からは測り直さない。

**Implementation Notes**

- Integration: `LayerPictures` の `Drop` は、表と描き手の両方の `Rc` が落ちたときに動く。上の 3 つの所で表から外せば、描き手も同じ所で捨てられるので、覚えと控えは全部手放される（3.6）。
- Integration: 拡大率が変わると描き手だけが作り直され、同じ場所の絵を受け取る。控えは次の `begin_frame` が拡大率の違いを見て捨てる（3.5）。捨てた絵は貸さないだけで、前の描き手の節が参照する間は生きる。
- Integration: 箱の描き手が捨てられた同じ回に新しい描き手が始まると、前の節の札はもう落ちているので、その絵を同じ回に貸しうる。節は消えていて戻らず、絵へ描くのは `Update`、木の組み直しは `PreRenderSurface`、描画は `RenderSurface` なので、古い列が書き換わった絵を描くことは無い。寿命の檻で確かめる。
- Integration: `render_styled_in` が、始めに `begin_frame`（拡大率と合成の色空間を渡す）、`Ok` なら `end_frame`、`Err` なら `fail` を呼ぶ。`fail` は `error!` を足さない（失敗した所が 1 行残している）。
- Validation: `viewbox_draw_pictures_tests.rs`。
- Risks: 上限の数は仮である。温めの後の同じトークで控えがあふれたら、定数だけを直す。

### 受け手の層

#### GlyphReuse（`viewbox_draw_glyph_reuse.rs`・`viewbox_draw_glyphs.rs` の子）

**Responsibilities & Constraints**

- `Painter::glyph_run` が、`TranslateColorGlyphRun` の前に `place_run` を呼ぶ。真なら描き終えている。偽なら、今の手順をそのまま続ける。
- 使い回しの入力は `Option<Reuse>` で渡す。色つきの字形の無い行は `None` で、受け手は今と同じ手順だけを通る（1.7）。

```rust
/// 使い回しの入力。`under` は字より先に塗った所（帯）の、的の物理ピクセルの矩形。
/// 帯があるのは行の絵と残りの絵だけで、字の絵と動いている字の絵では空にする。
pub(super) struct Reuse { pub pictures: Rc<LayerPictures>, pub under: Vec<PxRect> }

/// 一致を確かめた形式だけ（M8）。
const REUSABLE_FORMATS: DWRITE_GLYPH_IMAGE_FORMATS =
    DWRITE_GLYPH_IMAGE_FORMATS_COLR | DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE;

impl Painter {
    /// 走りを覚えた絵で描けたら真。偽のとき、的・変換・開いている続きの絵は呼ぶ前のまま。
    fn place_run(&self, origin: Vector2, mode: DWRITE_MEASURING_MODE, run: &DWRITE_GLYPH_RUN,
                 brush: &ID2D1Brush, turned: &Matrix3x2) -> Result<bool>;
    fn measure_ink(&self, unit: &Unit) -> Result<Option<PxRect>>;
    fn bake_unit(&self, unit: &Unit, ink: PxRect) -> Result<ID2D1Bitmap1>;
    /// 今の的に先に在るインクと交わらないか。
    fn clear_of(&self, ink: PxRect) -> Result<bool>;
    /// 今の的にインクを足す（測れなければ的の全部）。
    fn note_ink(&self, ink: Option<PxRect>) -> Result<()>;
}
```

**単位と位置**

- 字形 1 つの単位は、走りの原点に、前の字形の送りの和を足した所を原点にする。`glyphOffsets` はそのまま渡す。
- 装置の座標の原点を `turned` で求め、床を整数の位置、残りを端数とする。端数は丸めない。
- 焼くときは、`turned` の平行移動から「整数の位置＋インクの矩形の左上」を引いた変換を使い、インクの矩形と同じ寸の透明な `B8G8R8A8` の絵に、今の `color_part` と同じ呼び出しで描く。置くときは、恒等の変換・`NEAREST_NEIGHBOR`・1:1 で置く。

**インクの測り方（M2）**: 次の順で、実機で正しいと分かった最初の 1 つだけを実装する。

1. `GetGlyphRunWorldBounds`（束縛が在る）が、色の層まで囲んでいればこれを使う。
2. 仮の答え: 単位を命令の列に記録し、`GetImageWorldBounds` で測って外向きに丸める。描いている最中に的を命令の列へ替えることは、公式の資料が許している。
3. 初めて描く回は、字の大きさの半分だけ広げた矩形で判定する。重なれば前の手順で描き、絵は別に焼く。`EndDraw` の後に読み戻して正しい矩形を求め、次から使う。GPU を待つのは初めて描く字形だけである。

**インクの覚え方**

- `Canvas` に「的と矩形」の列を持つ。的は、開いている続きの絵、または今の的である。
- `U8`: 帯の矩形で始め、単色の走り（`GetGlyphRunWorldBounds` を外向きに 1 画素広げる）・色つきの走り・その場で塗る打ち消し線を足す。
- `F16`: 色つきの字形は続きの絵へ描くので、続きの絵を開くたびに空から始まる。帯と単色の字は判定に入らない。
- 測れなかったときは的の全部を足し、その後の字形は前の手順へ倒れる。

**続きの絵**

- 受け手には区切りの寸を渡す。`to_art` は、借りた行の絵の寸（区切りより大きいことがある）でなく区切りの寸で、控えから `PictureUse::Art` で借り、閉じた後も `Canvas` に持って、同じ描きの中の次の続きに使い直す。使い直す前に `Clear` する。
- 借りた絵は行より大きいことがある。`close` の `DrawImage` に、行の寸の範囲を渡す。

**Implementation Notes**

- Integration: `Painter` の `unsafe impl Send`・`Sync` の `// SAFETY:` に、`Rc` の置き場も描いたスレッドの外へ出ないことを書き足す。`Rc` の写しは `Draw` の 1 回の間だけ持つ。置き場の借りは 1 回の呼び出しの中で返し、D2D を呼ぶ間は持たない。
- Validation: 画素の檻と `glyphs_drawn` の数え。
- Risks: 初めて描く行は受け手の足し（5〜17%）と焼いて置く手間だけ重くなる。8.7 で量を記録する。

#### RowFaces（`viewbox_draw_underline.rs`）

```rust
/// 行の字形の走りの顔と字形の形。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowFaces {
    /// どれかの顔が絵の形の字形を持つ（か読めない）。今の `draws_bitmap_glyphs` の答え。
    pub bitmap: bool,
    /// どれかの字形が色つき（か読めない）。
    pub color: bool,
}
pub(crate) fn row_faces(layout: &IDWriteTextLayout, scale: f32, origin: (f32, f32))
    -> Result<RowFaces, TextLayerError>;
```

- 顔が色の形式を持つ走りだけ、字形ごとに `GetGlyphImageFormats` を聞く。1 つ見つかれば残りは聞かない。
- `glyph_inks` も同じ `RowFaces` を返す。`PicturePlan::bitmap_faces` は `faces: RowFaces` に替える。`range_independent` の決まりは `faces.bitmap` を使い、今と変えない。

### 行の記録と節の層

#### RecordPaths（`viewbox_draw_record.rs`・`viewbox_draw_fade.rs`）

`bake_tile` の振り分け:

| 合成の色空間 | 色つきの字形 | 描き方 |
|---|---|---|
| `U8` | 無い | `DrawTextLayout`（今と同じ） |
| `U8` | 在る | `draw_layout_as`（`ColorPath::Direct`・使い回しあり） |
| `F16` | 無い | `draw_layout_as`（`ColorPath::Art`・使い回しなし＝今と同じ） |
| `F16` | 在る | `draw_layout_as`（`ColorPath::Art`・使い回しあり） |

- 色つきの字のオプションが無いときは、今と同じ描き方のままにする。
- `bake_fade_tile` は、`plan.faces.color` が真の行だけ `Reuse` を渡す。
- 絵を作っていた 4 か所（行の絵・残りの絵・字の絵・動いている字の絵）は `LayerPictures::take` に替える。絵は区切りより大きいことがあるが、`put_still` と `place` はもう元の矩形を渡しているので、置く所は変えない。
- `EndDraw` が通ったら `finish_art` を呼ぶ。
- 丸の印の絵は命令の列に参照されないので、控えには入れない。`dots` が 64 枚なら、足す前に空にする。

#### NodeHolds（`viewbox_draw_nodes.rs`）

```rust
pub(crate) struct RecordedLine {
    pub list: D2D1CommandList,
    pub content: PxRect,
    pub range_independent: bool,
    /// 命令の列が参照する絵の札。
    pub holds: Vec<PictureHold>,
}

/// 節の命令の列が参照する絵の札。
#[derive(Component)]
pub(crate) struct LinePictures(Vec<PictureHold>);

fn draw_content(recorded: RecordedLine) -> (VisualDrawContent, LinePictures);
```

命令の列と札はいつも同じ `insert` で替わり、節が消えると一緒に落ちる。3 種類の絵の返る時期は次のとおりで、どれも札の数だけで決まる（4.5）。

| 絵 | 札を持つ所 | `Freed` になる時 |
|---|---|---|
| 行の絵 | 節 | 節の中身が替わるか、節が消えた時。押し出された行は、薄れの期限・戻り・全部の放しで節が消えた時（4.3） |
| 残りの絵 | 節と `FadeRow` | 焼き直しで両方が替わった時 |
| 字の絵・動いている字の絵 | 節と `FadeRow` | 分け方が変わって `reuse` が捨て、節も新しい列に替わった時。落ち着くだけの回は `FadeRow` が持ち続ける（4.4） |

`request_clear`・`forget_fade_pictures`・`retire_fade_pictures` が `FadeRow` を先に捨てても、節の札が残るので絵は貸されない。

### 印の面と拡大率

#### ArrowPictures（`marker_surface.rs`）

```rust
/// 場所の矢印の絵（上と下で 1 枚ずつ）。
pub(crate) struct ArrowPictures(RefCell<[Option<(Arc<MarkerImage>, ComposeMode, ID2D1Bitmap1)>; 2]>);
```

`MarkerKind` で引き、`Arc` と合成の色空間が同じなら覚えた絵を使う。違えば作り直して入れ替える。`MarkerSurface` は `Rc<ArrowPictures>` を持ち、場所の絵の物を `pub(crate)` の口で受け取る（`attach` と `draw` の公開の形は変えない）。描き手と印の面が作り直されても、絵は残る。作った後は描き込まないので、いくつの命令の列から参照されてもよい。作れなかった絵は覚えず、今と同じく `Err` を返す。

#### ScaleContract（`region.rs`）

```rust
pub struct ScaleContract { pub scale: f32 }
impl ScaleContract { pub fn new(scale: f32) -> Self; }
```

不正な値の `warn!` と 1.0 への縮退は変えない（7.2）。`author_dpi_defaults_to_96` を消し、`scroll_marker_tests.rs` の `UNIT` から欄を消す。ほかのテストは引数だけを直す。直す前に `git grep` で呼び手と読み手を数え直し、本番の読み手か `crates/areka-emo-text` の外の呼び手が在れば止めて報告する（7.5）。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| 絵を作れない・描く途中の失敗・`EndDraw` の失敗 | フレームは `Err`。`fail` がその場所の覚えと控えを捨てる。`sync_lines` が鍵を忘れ、次のフレームで全部の行を描き直す | 失敗した所の `error!` 1 行（今の `device_err`） |
| インクを測れない（色つきの単位） | 上と同じ | 同上 |
| 単色の走りのインクを測れない | 的の全部をインクと見て、前の手順へ倒す | `debug!` |
| 字形の形を聞けない | 色つきと見て受け手へ回す（画素は同じ） | 記録しない（今の `note_face` と同じ） |
| 置き場をもう借りている（作りの誤り） | その回は使い回さずに描く。`Drop` の中では何もしない | `error!` |

`update_draw_trees` は、もう在る木では前の `unit_rect` を使うので、図形を作れずに古い列が残ることは無い（`crates/wintf/src/ecs/graphics/visual/systems.rs`）。

## Testing Strategy

使い回しの入切は、描き手の `#[cfg(test)]` の口 `set_reuse_for_test(bool)` で行う。切ると、色つきの行も前の手順で描き、`take` はいつも新しい絵を作る。

数えは `PictureStore` の `#[cfg(test)]` の欄で行う: `made` と `lent`（`PictureUse` の種類ごとの、作った数と貸した数）・`glyphs_drawn`（色つきの字形を描いた数）。丸の印は今の `dots_baked`、矢印は `ArrowPictures` に足す `made` で数える（印の面は作り直されるので、面の側では数えない）。

較正は `PictureStore` の `#[cfg(test)]` の欄 `fault: Fault` で行う。値は `None`・`LendHeld`（札の残る絵も貸す）・`IgnoreInk`（重なりの判定をしない）・`DropFraction`（端数を鍵に入れない）・`MakeOne`（控えに在っても 1 回だけ作る）である。壊した走りで比べが食い違うことを、同じテストの中で確かめる。

### Unit Tests

- 置き場（`viewbox_draw_pictures_tests.rs`）: 札の残る絵を貸さない・`Freed` をその回に貸さない・収まる最小の絵を選ぶ・ほかの場所の絵を貸さない・拡大率か色空間が替わったら前の控えを貸さない・使った順に手放す・`fail` と `Drop` で 0 になる・上限より大きい字の絵を覚えない（3.1〜3.3・3.6・3.7・4.1・4.2）。
- 上限の檻: 上限を小さくした置き場で、上限を越える種類の絵文字を順に描き、毎フレームの終わりの量と、手放した字形を描き直した画素を確かめる。2 つの場所の合計でも確かめる（3.8）。
- 鍵と単位（`viewbox_draw_glyph_reuse_tests.rs`）: 端数・拡大率・太字・縦書き・色空間・筆の色が違えば別の鍵になる。`DropFraction` で画素が食い違う（1.5）。
- 2 つの道の共有: フェードの途中で覚えた絵が、落ち着いた後の今の道で当たり、`glyphs_drawn` が 0 になる。逆の順でも同じ（1.3）。
- 走査: 絵文字の書体の数字だけの行は `color` が偽で、`DrawTextLayout` を通る（1.7）。

### Pixel Tests（実 GPU・`viewbox_draw_reuse_pixels_tests.rs`）

- 組み合わせ: `U8`・`F16` × 横書き・縦書き × 拡大率 1.0・1.25・1.5・2.0。「使い回しなし」「初めて」「覚えた後」の 3 つをバイトで比べる（2.1・2.2・2.6）。
- 見本: 端数の位置の違う所に置いた絵文字・単色の字の間の絵文字・並んだ絵文字・つないだ絵文字（`FAMILY`）・字間を詰めて重ねた並び・ホバーの帯の上・帯の縁をまたぐ所・打ち消し線・下線・右から左の走り・途中の字を持つ行（薄れ・動き）（2.3・2.4）。
- 見本に ❤️・1️⃣・👨‍👩‍👧・国旗・「数字＋絵文字」の混ざった走りも入れ、混ざっていても絵文字が覚えを使うことを数で確かめる（1.1）。
- 見本ごとに、覚えを使った数と前の手順へ倒れた数を明示の数で固定する。どれも倒れて緑になる空振りを防ぐ。
- 較正: `IgnoreInk` で、重なりと帯の見本が食い違う。M4 で違いが出なければ、その場面の判定と較正を外す。
- 書体が無ければ、名前を添えて失敗する（2.8）。飛ばす形の `installed` は写さない。
- 直す前に足す檻（9.5）: 絵文字と打ち消し線・効果の色・縦書きの組み合わせで、`U8` の `DrawTextLayout` と `ColorPath::Direct` がバイトで一致すること。既存の見本には、絵文字と打ち消し線の組が無い。
- 既存の檻（`tests/reveal_*`・`tests/scroll_fade_*`・`viewbox_draw_*_tests.rs`）は、期待する値と除く画素を変えずに緑にする（2.7）。

### Life Tests（`viewbox_draw_picture_life_tests.rs`）

- 押し出された行が薄れている間に新しい行を描く。フェードの途中で字が足される。動いている字が落ち着く。どれも、前から見えている行の画素が変わらない。
- 3 つとも `LendHeld` で画素が食い違う（4.7）。
- 箱の描き手が捨てられた同じ回に新しい描き手が控えから借りても、描かれる画素が崩れない（4.1）。
- 上限を 0 にして字の絵を手放しても、表示中の行の画素が変わらない（4.8）。
- 控えから借りた絵と新しい絵で、行の画素がバイトで一致する（4.6）。

### Count Tests（`actor_picture_count_tests.rs`・`marker_surface_tests.rs`）

- 同じトーク（絵文字・印・フェード・動き・矢印を含む）を 4 回流し、2 回目から後の `made` を種類ごとに固定する。仮の数は 7 種類とも 0 である。違えば、2 回目から後が同じ数で `lent` より少ないことを確かめ、実の数で固定する。色つきの字形・続きの絵・矢印が 0 でなければ、要件 5.3 に反するので直す。
- `lent` は、この spec の前に作っていた枚数に等しい。`made` の合計が `lent` の合計より少ないことも確かめる（5.4）。
- 2 回目から後の `glyphs_drawn` は 0（8.10）。
- 台本には、パラレルの流れの `\s` で、まだ現れていない字が別の場所へ移る形（`state_reroute.rs`）を入れない。覚えは場所ごとなので、移った先で初めて描く字形は焼き直しになる。
- シェル内バルーンで、`ClearAll` の後のフレームに文字が届く台詞をくり返しても、2 回目から後の `glyphs_drawn` と矢印の `made` は 0（1.4・1.6・5.3）。同じフレームに届く形だけでは、描き手が残って空振りする。
- 装置の替わり・actor を忘れる・箱の定義の入れ替えの後は、その場所の覚えと控えが 0 になる（3.6）。
- `MakeOne` で数が 1 つ増え、比べが食い違う（5.5）。
- 覚えと控えが在っても、中身の変わらないフレームは今の門（`frame_gate_hits`）で抜ける（9.2）。

## 前後の測り

### Timing check（8.1〜8.9）

- 使い捨ての `#[ignore]` のテストを `src/` に置き、`set_reuse_for_test(false)` と `true` を回ごとに逆の順で入れ替える。`false` は、色つきの行も `DrawTextLayout`、控えも使わない＝この spec の前の手順である。本線には残さない。
- 見本・組・回数は `text-reveal-fade` の `research.md` §9.2 と同じにし、絵文字 6 つの行を足す。`debug`・`U8` で測る。
- 1 フレームの時間と、字形を描く呼び出し（`DrawTextLayout`・`draw_layout_as`・`draw_layout_split_at`）の時間を、「覚えにある字形だけの行」と「初めての字形を含む行」に分けて採る。
- 測る間だけ負荷テストの机（`--desk test,sole`）を取る。M7 も同じ。
- 判定は要件 8.5 の中央値の比べで行う。満たさない組は数を開発者に示す。測った数と測っていないもの（`F16`・release）は `research.md` に残す。

### Memory check（6.1〜6.8）

1. 開発者に、管理者の端末で `tools/perf/heap-trace-broker-install.ps1` を 1 回走らせるよう頼み、済んだことを確かめる。
2. `talk-rig.ps1 -WithStack` を 1 本採る。失った buffer か event が 0 でなければ判定に使わず、採り直すか報告する。
3. 87 B と 224 B の 1 トークあたりの数を、行の記録と矢印に分けて、3 回の記録と並べて `research.md` に書く。
4. 1.8 個・0.46 個を両方とも下回れば「減った」と書く。そうでなければ「減ったとは言えない」と書き、残った経路と作る回数の前後を開発者に示して判断を待つ。実装は取り下げず、上限や画素の決まりも自分の判断では変えない。

## 着地の順

| 段 | 中身 | タスクの数 |
|---|---|---|
| 1 | M1〜M11 の測りと、止める条件の判定 | 4 |
| 2 | ファイルの骨・直す前の見え方の檻（9.5）・`RowFaces` | 3 |
| 3 | 置き場の「覚え」の側・鍵・場所の絵の持ち主 | 3 |
| 4 | インク・判定・焼いて置く。2 つの道への結線。画素の檻と上限の檻 | 6 |
| 5 | 矢印と丸の印 | 2 |
| 6 | 置き場の「控え」の側・札・5 種類の絵の借り。寿命の檻・回数の檻 | 7 |
| 7 | 件 2 | 1 |
| 8 | 時間の測り・メモリの確かめ・締め | 3 |

合計は 29 で、30 の内に収まる。段 3〜4 の間は、行の絵を今までどおり作る。段 6 で初めて寿命の危険が入る。

## Performance & Scalability

- 当たった字形の手間は、鍵の引き当て・矩形の比べ・`DrawBitmap` 1 回である。`TranslateColorGlyphRun` は呼ばない。
- 覚えの量の目安: 1 辺 96 画素の絵は約 37 KB で、8 MiB に約 227 枚が入る。
- 控えの量の目安: 800×80 画素の行の絵は、`U8` で約 250 KB、`F16` で約 500 KB である。待機中も、場所が片付くまで最大 16 MiB を持ち続ける。
- `F16` の 1 行に色つきの続きが何度も現れても、続きの絵は 1 枚で足りる。

## 設計の話し合いで決めたこと

2026-12-23 に開発者が、すべて推奨案で一括承認した。

| # | 論点 | 決めたこと |
|---|---|---|
| 1 | シェル内バルーンの覚えが台詞ごとに消える | 文字の層の本体が、場所ごとに覚え・控え・矢印を持つ |
| 2 | 位置の扱いと、測りの合格の線 | 仮の答えは位置 1。M1 は違う画素 0 だけを合格とし、当たる回数の差が小さければ位置 2 を選ぶ。2 つの道の鍵の一致を M11 で確かめる |
| 3 | 使い回せない字形が混ざった走り | 見えない字形は飛ばし、ほかの字形は前の手順で描き、絵文字だけを使い回す |
| 4 | 上限の数 | 覚え 8 MiB・256 件、使っていない控え 16 MiB・32 枚。根拠は寸の計算だけなので、温めの後の同じトークであふれたら数だけを直す |
| 5 | 場所の間で字の絵を分け合うか | 分け合わない |
| 6 | 重なった並びで走りの単位を試すか | 試す |
| 7 | 失敗した回の扱い | その場所の覚えと控えを全部捨てる |
